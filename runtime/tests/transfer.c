/* A socket-to-socket splice needs a private pipe. Force backpressure, then
 * cancel with bytes in the pipe, or close the *other* endpoint of the wait. */
static void expect(int ok, const char *what) {
    if (!ok) elmx_internal(what);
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

static void elmx_program(void) {
    int a[2], b[2];
    expect(elmx_loop_make(&elmx_host.epoll, &elmx_host.event), "event loop");
    expect(!socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, a), "source");
    expect(!socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, b), "destination");

    int64_t in = elmx_file_open(a[0], 0), out = elmx_file_open(b[0], 0);
    elmx_fiber f = {0};
    elmx_host.now = &f;
    static char bytes[65536], copy[65536];
    for (size_t i = 0; i < sizeof bytes; i++) bytes[i] = (char)(i * 61 + i / 251);
    int file = memfd_create("transfer", MFD_CLOEXEC);
    expect(file >= 0 && write(file, bytes, 123) == 123 && lseek(file, 0, SEEK_SET) == 0, "file");
    int64_t from = elmx_file_open(file, 1);
    elmx_host_transfer(from, from, -1, ELMX_NO_STEP);
    expect(f.waits == ELMX_READY && f.code == -ENOSYS && !lseek(file, 0, SEEK_CUR), "no progress on fallback");
    elmx_dequeue(&f);
    f.waits = ELMX_RUNS;
    elmx_host_transfer(from, out, -1, ELMX_NO_STEP);
    expect(f.waits == ELMX_READY && f.code == 123, "sendfile");
    expect(read(b[1], copy, 123) == 123 && !memcmp(copy, bytes, 123), "file contents");
    elmx_dequeue(&f);
    elmx_host_close(from);
    f.waits = ELMX_RUNS;
    size_t padding = fill(b[0]);
    elmx_host_transfer(in, out, sizeof bytes, ELMX_NO_STEP);
    expect(f.waits == ELMX_READS, "initial wait");
    expect(write(a[1], bytes, sizeof bytes) == sizeof bytes, "supply");
    elmx_poll(1000);
    expect(f.waits == ELMX_WRITES, "backpressure");
    while (padding) {
        ssize_t n = read(b[1], copy, padding < sizeof copy ? padding : sizeof copy);
        expect(n > 0, "drain padding");
        padding -= (size_t)n;
    }
    elmx_poll(1000);
    size_t got = 0;
    for (int i = 0; i < 128 && got < sizeof bytes; i++) {
        ssize_t n = read(b[1], copy + got, sizeof bytes - got);
        expect(n > 0, "some bytes");
        got += (size_t)n;
        if (f.waits != ELMX_READY) elmx_poll(1000);
    }
    expect(f.waits == ELMX_READY && f.code == sizeof bytes && !memcmp(bytes, copy, sizeof bytes), "delivered");
    elmx_dequeue(&f);
    f.waits = ELMX_RUNS;
    fill(b[0]);
    expect(write(a[1], bytes, sizeof bytes) == sizeof bytes, "more");
    elmx_host_transfer(in, out, -1, ELMX_NO_STEP);
    expect(f.waits == ELMX_WRITES && f.transfer->pending, "pipe full");
    int pipe = f.transfer->pipe[0];
    elmx_cancel(&f);
    expect(f.waits == ELMX_READY && !f.transfer && fcntl(pipe, F_GETFD) == -1, "cancel closes pipe");
    elmx_dequeue(&f);
    f = (elmx_fiber){0};
    expect(write(a[1], bytes, 1) == 1, "another byte");
    elmx_host_transfer(in, out, -1, ELMX_NO_STEP);
    expect(f.waits == ELMX_WRITES, "still blocked");
    elmx_host_close(in);
    expect(f.waits == ELMX_READY && f.code == -EBADF && !elmx_files[b[0]].writer, "source closed");
    elmx_dequeue(&f);
    elmx_host_close(out);
    close(a[1]);
    close(b[1]);
    elmx_loop_end();
    close(elmx_host.event);
    elmx_write(1, "ok\n", 3);
}
