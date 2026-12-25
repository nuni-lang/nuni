/* A transfer owns the reader and writer slots for its entire lifetime, including
 * turns on the ready queue. Only socket input with no pipe at either end needs
 * a private pipe. Drain it before reading again, including on short writes. */
#include <sys/sendfile.h>
#include <sys/sysmacros.h>

enum { ELMX_RANGE, ELMX_SENDFILE, ELMX_SPLICE, ELMX_RELAY };

struct elmx_transfer {
    int in, out, method, pipe[2];
    int socket_input;
    size_t pending;
    int64_t done, limit;
};

static void elmx_transfer_leave(elmx_fiber *f) {
    struct elmx_transfer *t = f->transfer;
    elmx_files[t->in].reader = NULL;
    elmx_files[t->out].writer = NULL;
    if (t->method == ELMX_RELAY) {
        close(t->pipe[0]);
        close(t->pipe[1]);
    }
    free(t);
    f->transfer = NULL;
}

static void elmx_transfer_end(elmx_fiber *f, int64_t code) {
    elmx_transfer_leave(f);
    elmx_answer(f, code, elmx_no_text());
}

static int elmx_unsupported(int error) {
    return error == ENOSYS || error == EXDEV || error == EINVAL || error == EOPNOTSUPP;
}

/* Keep earlier Console output in order without blocking on a full pipe.
 * As with send, a blocking pipe is only asked for PIPE_BUF bytes. */
static ssize_t elmx_transfer_flush(int fd) {
    pthread_mutex_lock(&elmx_out.lock);
    size_t len = elmx_out.len;
    size_t size = elmx_files[fd].blocks && len > 4096 ? 4096 : len;
    ssize_t n = 0;
    if (len) {
        if (elmx_files[fd].blocks && !elmx_can(fd, POLLOUT)) {
            n = -1;
            errno = EAGAIN;
        } else {
            n = write(fd, elmx_out.bytes, size);
        }
        if (n > 0) {
            elmx_out.len = len - (size_t)n;
            memmove(elmx_out.bytes, elmx_out.bytes + n, elmx_out.len);
        } else if (n < 0 && errno != EAGAIN && errno != EINTR) {
            elmx_out.len = 0;
        }
    }
    pthread_mutex_unlock(&elmx_out.lock);
    return n;
}

static void elmx_transfer_run(elmx_fiber *f) {
    struct elmx_transfer *t = f->transfer;
    int in = t->in, out = t->out;
    int64_t budget = 1 << 20;
    for (int calls = 0; calls < 64 && budget > 0; calls++) {
        int64_t left = t->limit - t->done;
        if (!left) return elmx_transfer_end(f, t->done);
        size_t size = (size_t)(left < budget ? left : budget);
        size_t ahead = in == 0 ? elmx_in.len - elmx_in.at : 0;
        int flushing = out == 1 && elmx_out.len;
        int filling = t->method == ELMX_RELAY && !t->pending && !ahead;
        int writing = !filling;
        ssize_t n;
        if (flushing) {
            n = elmx_transfer_flush(out);
            if (n >= 0) continue;
            writing = 1;
        } else if (ahead) {
            if (size > ahead) size = ahead;
            if (elmx_files[out].blocks && size > 4096) size = 4096;
            if (elmx_files[out].blocks && !elmx_can(out, POLLOUT)) {
                n = -1;
                errno = EAGAIN;
            } else {
                n = write(out, elmx_in.bytes + elmx_in.at, size);
            }
        } else if (t->method == ELMX_RANGE) {
            n = copy_file_range(in, NULL, out, NULL, size, 0);
            if (n < 0 && elmx_unsupported(errno)) {
                t->method = ELMX_SENDFILE;
                continue;
            }
        } else if (t->method == ELMX_SENDFILE) {
            n = sendfile(out, in, NULL, size);
        } else if (t->method == ELMX_SPLICE) {
            n = splice(in, NULL, out, NULL, size, SPLICE_F_NONBLOCK);
            if (n < 0 && errno == EAGAIN) {
                /* Either endpoint may have blocked. Both can already be
                 * ready again. In that case an old epoll edge may have
                 * been consumed, so retry within this turn's budget. */
                writing = elmx_can(in, POLLIN);
                if (writing && elmx_can(out, POLLOUT)) continue;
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
                if (elmx_watch(fd)) {
                    f->waits = writing ? ELMX_WRITES : ELMX_READS;
                    return;
                }
            }
            /* Never invite a retry once the source has advanced. */
            if (!t->done && !t->pending && elmx_unsupported(error))
                return elmx_transfer_end(f, -ENOSYS);
            if (error == ENOSYS) error = EIO;
            if (!flushing && !ahead && !t->pending &&
                (error == EISDIR || error == ENXIO || error == EIO ||
                 (t->socket_input && error == ECONNRESET)))
                writing = 0;
            return elmx_transfer_end(f, -(writing ? 1000 : 0) - error);
        }
        if (!n) return elmx_transfer_end(f, t->done);
        if (filling) {
            t->pending = (size_t)n;
            continue;
        }
        if (ahead) elmx_in.at += (size_t)n;
        else if (t->pending) t->pending -= (size_t)n;
        t->done += n;
        budget -= n;
    }
    elmx_enqueue(f);
}

static int elmx_transfer_prepare(struct elmx_transfer *t) {
    int in = t->in, out = t->out;
    struct stat a, b;
    int r = fcntl(in, F_GETFL), w = fcntl(out, F_GETFL);
    if (r < 0 || (r & O_ACCMODE) == O_WRONLY) return -EBADF;
    if (w < 0 || (w & O_ACCMODE) == O_RDONLY) return -1000 - EBADF;
    if (fstat(in, &a)) return -errno;
    if (fstat(out, &b)) return -1000 - errno;
    if (S_ISDIR(a.st_mode)) return -EISDIR;
    if (in == out || (w & O_APPEND) || elmx_files[in].back) return -ENOSYS;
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
        t->method = ELMX_SPLICE;
    } else if (S_ISREG(a.st_mode)) {
        t->method = S_ISREG(b.st_mode) ? ELMX_RANGE : ELMX_SENDFILE;
    } else if (S_ISSOCK(a.st_mode) && (S_ISSOCK(b.st_mode) || S_ISREG(b.st_mode))) {
        if (pipe2(t->pipe, O_NONBLOCK | O_CLOEXEC)) return -errno;
        t->method = ELMX_RELAY;
    } else return -ENOSYS;
    return 0;
}

static int64_t elmx_host_transfer(int64_t source, int64_t dest, int64_t limit, elmx_w then) {
    int in = elmx_fd(source), out = elmx_fd(dest);
    int error = 0;
    struct elmx_transfer t = {.in = in, .out = out, .limit = limit < 0 ? INT64_MAX : limit};
    if (in < 0) error = -EBADF;
    else if (out < 0) error = -1000 - EBADF;
    else if (elmx_file_of(in)->reader) error = -EBUSY;
    else if (elmx_file_of(out)->writer) error = -1000 - EBUSY;
    else if (limit) error = elmx_transfer_prepare(&t);
    if (error || !limit) {
        elmx_answers(then, error, elmx_no_text());
        return 0;
    }
    if (out == 2) elmx_flush();
    elmx_wait(ELMX_READS, then);
    elmx_fiber *f = elmx_host.now;
    f->transfer = elmx_need(malloc(sizeof t));
    *f->transfer = t;
    elmx_files[in].reader = elmx_files[out].writer = f;
    elmx_files[in].readable = 1;
    elmx_transfer_run(f);
    return 0;
}
