/* A transfer owns the reader and writer slots for its entire lifetime, including
 * turns on the ready queue. Only socket input with no pipe at either end needs
 * a private pipe. Drain it before reading again, including on short writes. */
#include <sys/sendfile.h>
#include <sys/sysmacros.h>

enum { NUNI_RANGE, NUNI_SENDFILE, NUNI_SPLICE, NUNI_RELAY };

struct nuni_transfer {
    int in, out, method, pipe[2];
    int socket_input;
    size_t pending;
    int64_t done, limit;
};

static void nuni_transfer_leave(nuni_fiber *f) {
    struct nuni_transfer *t = f->transfer;
    nuni_files[t->in].reader = NULL;
    nuni_files[t->out].writer = NULL;
    if (t->method == NUNI_RELAY) {
        close(t->pipe[0]);
        close(t->pipe[1]);
    }
    free(t);
    f->transfer = NULL;
}

static void nuni_transfer_end(nuni_fiber *f, int64_t code) {
    nuni_transfer_leave(f);
    nuni_answer(f, code, nuni_no_text());
}

static int nuni_unsupported(int error) {
    return error == ENOSYS || error == EXDEV || error == EINVAL || error == EOPNOTSUPP;
}

/* Keep earlier Console output in order without blocking on a full pipe.
 * As with send, a blocking pipe is only asked for PIPE_BUF bytes. */
static ssize_t nuni_transfer_flush(int fd) {
    pthread_mutex_lock(&nuni_out.lock);
    size_t len = nuni_out.len;
    size_t size = nuni_files[fd].blocks && len > 4096 ? 4096 : len;
    ssize_t n = 0;
    if (len) {
        if (nuni_files[fd].blocks && !nuni_can(fd, POLLOUT)) {
            n = -1;
            errno = EAGAIN;
        } else {
            n = write(fd, nuni_out.bytes, size);
        }
        if (n > 0) {
            nuni_out.len = len - (size_t)n;
            memmove(nuni_out.bytes, nuni_out.bytes + n, nuni_out.len);
        } else if (n < 0 && errno != EAGAIN && errno != EINTR) {
            nuni_out.len = 0;
        }
    }
    pthread_mutex_unlock(&nuni_out.lock);
    return n;
}

static void nuni_transfer_run(nuni_fiber *f) {
    struct nuni_transfer *t = f->transfer;
    int in = t->in, out = t->out;
    int64_t budget = 1 << 20;
    for (int calls = 0; calls < 64 && budget > 0; calls++) {
        int64_t left = t->limit - t->done;
        if (!left) return nuni_transfer_end(f, t->done);
        size_t size = (size_t)(left < budget ? left : budget);
        size_t ahead = in == 0 ? nuni_in.len - nuni_in.at : 0;
        int flushing = out == 1 && nuni_out.len;
        int filling = t->method == NUNI_RELAY && !t->pending && !ahead;
        int writing = !filling;
        ssize_t n;
        if (flushing) {
            n = nuni_transfer_flush(out);
            if (n >= 0) continue;
            writing = 1;
        } else if (ahead) {
            if (size > ahead) size = ahead;
            if (nuni_files[out].blocks && size > 4096) size = 4096;
            if (nuni_files[out].blocks && !nuni_can(out, POLLOUT)) {
                n = -1;
                errno = EAGAIN;
            } else {
                n = write(out, nuni_in.bytes + nuni_in.at, size);
            }
        } else if (t->method == NUNI_RANGE) {
            n = copy_file_range(in, NULL, out, NULL, size, 0);
            if (n < 0 && nuni_unsupported(errno)) {
                t->method = NUNI_SENDFILE;
                continue;
            }
        } else if (t->method == NUNI_SENDFILE) {
            n = sendfile(out, in, NULL, size);
        } else if (t->method == NUNI_SPLICE) {
            n = splice(in, NULL, out, NULL, size, SPLICE_F_NONBLOCK);
            if (n < 0 && errno == EAGAIN) {
                /* Either endpoint may have blocked. Both can already be
                 * ready again. In that case an old epoll edge may have
                 * been consumed, so retry within this turn's budget. */
                writing = nuni_can(in, POLLIN);
                if (writing && nuni_can(out, POLLOUT)) continue;
                errno = EAGAIN;
            }
        } else if (filling) {
            n = splice(in, NULL, t->pipe[1], NULL, size, SPLICE_F_NONBLOCK);
        } else {
            n = splice(t->pipe[0], NULL, out, NULL, t->pending, SPLICE_F_NONBLOCK);
        }
        if (n < 0) {
            int error = errno;
            if (error == EINTR) continue;
            if (error == EAGAIN) {
                int fd = writing ? out : in;
                if (nuni_watch(fd, writing ? NUNI_OUT : NUNI_IN)) {
                    f->waits = writing ? NUNI_WRITES : NUNI_READS;
                    return;
                }
            }
            /* Never invite a retry once the source has advanced. */
            if (!t->done && !t->pending && nuni_unsupported(error))
                return nuni_transfer_end(f, -ENOSYS);
            if (error == ENOSYS) error = EIO;
            if (!flushing && !ahead && !t->pending &&
                (error == EISDIR || error == ENXIO || error == EIO ||
                 (t->socket_input && error == ECONNRESET)))
                writing = 0;
            if (in == 0 && !writing) nuni_unread(error);
            return nuni_transfer_end(f, -(writing ? 1000 : 0) - error);
        }
        if (!n) return nuni_transfer_end(f, t->done);
        if (filling) {
            t->pending = (size_t)n;
            continue;
        }
        if (ahead) nuni_in.at += (size_t)n;
        else if (t->pending) t->pending -= (size_t)n;
        t->done += n;
        budget -= n;
    }
    nuni_enqueue(f);
}

static int nuni_transfer_prepare(struct nuni_transfer *t) {
    int in = t->in, out = t->out;
    struct stat a, b;
    int r = fcntl(in, F_GETFL), w = fcntl(out, F_GETFL);
    if (r < 0 || (r & O_ACCMODE) == O_WRONLY) return -EBADF;
    if (w < 0 || (w & O_ACCMODE) == O_RDONLY) return -1000 - EBADF;
    if (fstat(in, &a)) return -errno;
    if (fstat(out, &b)) return -1000 - errno;
    if (S_ISDIR(a.st_mode)) return -EISDIR;
    /* The system knows nothing of what is in TLS. */
    if (NUNI_HAS_TLS(in) || NUNI_HAS_TLS(out)) return -ENOSYS;
    if (in == out || (w & O_APPEND) || nuni_files[in].back) return -ENOSYS;
    /* SPLICE_F_NONBLOCK only guarantees this for pipes. Never change
     * O_NONBLOCK on a file description inherited from the shell. */
    if ((S_ISSOCK(a.st_mode) && !(r & O_NONBLOCK)) ||
        (S_ISSOCK(b.st_mode) && !(w & O_NONBLOCK))) return -ENOSYS;
    /* Do not attempt a potentially blocking device operation. */
    if (!S_ISREG(a.st_mode) && !S_ISSOCK(a.st_mode) && !S_ISFIFO(a.st_mode)) return -ENOSYS;
    if (!S_ISREG(b.st_mode) && !S_ISSOCK(b.st_mode) && !S_ISFIFO(b.st_mode) &&
        !(S_ISCHR(b.st_mode) && b.st_rdev == makedev(1, 3))) return -ENOSYS;
    t->socket_input = S_ISSOCK(a.st_mode);
    if (S_ISFIFO(a.st_mode) || S_ISFIFO(b.st_mode)) {
        t->method = NUNI_SPLICE;
    } else if (S_ISREG(a.st_mode)) {
        t->method = S_ISREG(b.st_mode) ? NUNI_RANGE : NUNI_SENDFILE;
    } else if (S_ISSOCK(a.st_mode) && (S_ISSOCK(b.st_mode) || S_ISREG(b.st_mode))) {
        if (pipe2(t->pipe, O_NONBLOCK | O_CLOEXEC)) return -errno;
        t->method = NUNI_RELAY;
    } else return -ENOSYS;
    return 0;
}

static int64_t nuni_host_transfer(int64_t source, int64_t dest, int64_t limit, nuni_w then) {
    int in = nuni_fd(source), out = nuni_fd(dest);
    int error = 0;
    struct nuni_transfer t = {.in = in, .out = out, .limit = limit < 0 ? INT64_MAX : limit};
    if (in < 0) error = -EBADF;
    else if (out < 0) error = -1000 - EBADF;
    else if (out < 3 && nuni_status.owner) error = -ENOSYS; /* Piece by piece, as the status has to be out of the way. */
    else if (nuni_file_of(in)->reader) error = -EBUSY;
    else if (nuni_file_of(out)->writer) error = -1000 - EBUSY;
    else if (limit) error = nuni_transfer_prepare(&t);
    if (in == 0 && error < 0 && error > -1000 && error != -ENOSYS && error != -EBUSY) nuni_unread(-error);
    if (error || !limit) {
        nuni_answers(then, error, nuni_no_text());
        return 0;
    }
    if (out == 2) nuni_flush();
    nuni_wait(NUNI_READS, then);
    nuni_fiber *f = nuni_host.now;
    f->transfer = nuni_need(malloc(sizeof t));
    *f->transfer = t;
    nuni_files[in].reader = nuni_files[out].writer = f;
    nuni_files[in].readable = 1;
    nuni_transfer_run(f);
    return 0;
}
