/* A socket with less room than either buffer forces partial writes on both sides
 * of the boundary. Drive the actual epoll continuation until it completes. */
static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static void nuni_program(void) {
    int fd[2], room = 4096;
    expect(nuni_loop_make(&nuni_host.epoll, &nuni_host.event), "event loop");
    expect(socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, fd) == 0, "socket pair");
    /* Some sandboxes allow a socket pair but deny changing SO_SNDBUF.
     * Keep the same partial-write assertions with larger payloads there. */
    int sized = setsockopt(fd[0], SOL_SOCKET, SO_SNDBUF, &room, sizeof room) == 0;
    expect(sized || errno == EPERM, "send buffer");
    int64_t handle = nuni_file_open(fd[0], 0);
    nuni_fiber f = {0};
    nuni_host.now = &f;
    size_t head = sized ? 65537 : 1048577, body = 4 * head + 1;
    size_t total = head + body;
    char *source = nuni_need(malloc(total)), *received = nuni_need(malloc(total));
    for (size_t i = 0; i < total; i++) source[i] = (char)(i * 31 + i / 257);
    nuni_host_send_pair(handle, nuni_str_of(source, (int64_t)head), nuni_str_of(source + head, (int64_t)body), NUNI_NO_STEP);
    size_t got = 0;
    int in_head = 0, in_body = 0;
    for (int step = 0; step < 256; step++) {
        ssize_t n = read(fd[1], received + got, total - got);
        expect(n > 0, "each write made progress");
        got += (size_t)n;
        if (f.waits == NUNI_READY) break;
        expect(f.waits == NUNI_WRITES && f.code == (int64_t)got, "one cursor for both buffers");
        in_head |= got < head;
        in_body |= got > head;
        nuni_poll(1000);
    }
    expect(in_head && in_body && f.waits == NUNI_READY && f.code == 0, "resumed twice");
    expect(got == total && !memcmp(received, source, got), "both buffers in order");
    nuni_dequeue(&f);

    /* Closing with a partial send drops both references. */
    f.waits = NUNI_RUNS;
    nuni_host_send_pair(handle, nuni_str_of(source, (int64_t)head), nuni_str_of(source + head, (int64_t)body), NUNI_NO_STEP);
    expect(f.waits == NUNI_WRITES && nuni_host_close(handle) == 0, "close while writing");
    expect(f.waits == NUNI_READY && f.code == -EBADF, "close answered the write");
    nuni_dequeue(&f);
    free(source);
    free(received);
    close(fd[1]);
    nuni_loop_end();
    close(nuni_host.event);
    expect(nuni_live_objects() == 0, "buffers freed");
    nuni_write(1, "ok\n", 3);
}
