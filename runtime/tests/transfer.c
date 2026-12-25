/* A socket-to-socket splice needs a private pipe. Force backpressure, then
 * cancel with bytes in the pipe, or close the *other* endpoint of the wait. */
static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

/* Fill a nonblocking socket without relying on a particular SO_SNDBUF. */
static size_t fill(int fd) {
    char padding[4096] = {0};
    size_t count = 0;
    ssize_t n;
    while ((n = write(fd, padding, sizeof padding)) > 0) count += (size_t)n;
    expect(errno == EAGAIN, "full socket");
    return count;
}

static void nuni_program(void) {
    int a[2], b[2];
    expect(nuni_loop_make(&nuni_host.epoll, &nuni_host.event), "event loop");
    expect(!socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, a), "source");
    expect(!socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, b), "destination");

    int64_t in = nuni_file_open(a[0], 0), out = nuni_file_open(b[0], 0);
    nuni_fiber f = {0};
    nuni_host.now = &f;
    static char bytes[65536], copy[65536];
    for (size_t i = 0; i < sizeof bytes; i++) bytes[i] = (char)(i * 61 + i / 251);
    int file = memfd_create("transfer", MFD_CLOEXEC);
    expect(file >= 0 && write(file, bytes, 123) == 123 && lseek(file, 0, SEEK_SET) == 0, "file");
    int64_t from = nuni_file_open(file, 1);
    nuni_host_transfer(from, from, -1, NUNI_NO_STEP);
    expect(f.waits == NUNI_READY && f.code == -ENOSYS && !lseek(file, 0, SEEK_CUR), "no progress on fallback");
    nuni_dequeue(&f);
    f.waits = NUNI_RUNS;
    nuni_host_transfer(from, out, -1, NUNI_NO_STEP);
    expect(f.waits == NUNI_READY && f.code == 123, "sendfile");
    expect(read(b[1], copy, 123) == 123 && !memcmp(copy, bytes, 123), "file contents");
    nuni_dequeue(&f);
    nuni_host_close(from);
    f.waits = NUNI_RUNS;
    size_t padding = fill(b[0]);
    nuni_host_transfer(in, out, sizeof bytes, NUNI_NO_STEP);
    expect(f.waits == NUNI_READS, "initial wait");
    expect(write(a[1], bytes, sizeof bytes) == sizeof bytes, "supply");
    nuni_poll(1000);
    expect(f.waits == NUNI_WRITES, "backpressure");
    while (padding) {
        ssize_t n = read(b[1], copy, padding < sizeof copy ? padding : sizeof copy);
        expect(n > 0, "drain padding");
        padding -= (size_t)n;
    }
    nuni_poll(1000);
    size_t got = 0;
    for (int i = 0; i < 128 && got < sizeof bytes; i++) {
        ssize_t n = read(b[1], copy + got, sizeof bytes - got);
        expect(n > 0, "some bytes");
        got += (size_t)n;
        if (f.waits != NUNI_READY) nuni_poll(1000);
    }
    expect(f.waits == NUNI_READY && f.code == sizeof bytes && !memcmp(bytes, copy, sizeof bytes), "delivered");
    nuni_dequeue(&f);
    f.waits = NUNI_RUNS;
    fill(b[0]);
    expect(write(a[1], bytes, sizeof bytes) == sizeof bytes, "more");
    nuni_host_transfer(in, out, -1, NUNI_NO_STEP);
    expect(f.waits == NUNI_WRITES && f.transfer->pending, "pipe full");
    int pipe = f.transfer->pipe[0];
    nuni_cancel(&f);
    expect(f.waits == NUNI_READY && !f.transfer && fcntl(pipe, F_GETFD) == -1, "cancel closes pipe");
    nuni_dequeue(&f);
    f = (nuni_fiber){0};
    expect(write(a[1], bytes, 1) == 1, "another byte");
    nuni_host_transfer(in, out, -1, NUNI_NO_STEP);
    expect(f.waits == NUNI_WRITES, "still blocked");
    nuni_host_close(in);
    expect(f.waits == NUNI_READY && f.code == -EBADF && !nuni_files[b[0]].writer, "source closed");
    nuni_dequeue(&f);
    nuni_host_close(out);
    close(a[1]);
    close(b[1]);
    nuni_loop_end();
    close(nuni_host.event);
    nuni_write(1, "ok\n", 3);
}
