/* The input buffer may be a slice. A partial read must not change its parent,
 * and pending reads own the prefix until success, EOF, cancellation or timeout. */
static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static void nuni_program(void) {
    int fd[2];
    expect(nuni_loop_make(&nuni_host.epoll, &nuni_host.event), "event loop");
    expect(socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, fd) == 0, "socket pair");
    int64_t handle = nuni_file_open(fd[0], 0);
    nuni_fiber f = {0};
    nuni_host.now = &f;
    /* Keep a thousand one-byte reads. Their charge must reflect what
     * arrived, even when the caller offered a full chunk every time. */
    nuni_w requests[1000];
    for (size_t i = 0; i < 1000; i++) {
        expect(write(fd[1], "r", 1) == 1, "request");
        nuni_host_receive(handle, 65536, 0, NUNI_NO_STEP);
        expect(f.waits == NUNI_READY && f.code == 1, "short read");
        requests[i] = f.text;
        nuni_dequeue(&f);
        f.waits = NUNI_RUNS;
    }
    expect(nuni_live_bytes < 1024 * 1024, "short requests hold little memory");
    for (size_t i = 0; i < 1000; i++) {
        expect(nuni_str_len(requests[i]) == 1 && *nuni_str_bytes(requests[i]) == 'r', "retained bytes");
        nuni_drop(requests[i]);
    }

    char original[1024];
    memset(original, 'a', sizeof original);
    nuni_w root = nuni_str_of(original, sizeof original);
    nuni_w prefix = nuni_str_piece(root, 10, 1010);
    expect(write(fd[1], "xyz", 3) == 3, "send");
    nuni_host_receive_into(handle, prefix, 100000, 1000, NUNI_NO_STEP);
    expect(f.waits == NUNI_READY && f.code == 3 && nuni_str_len(f.text) == 1003, "extend slice");
    expect(!memcmp(nuni_str_bytes(f.text), original, 1000) &&
           !memcmp(nuni_str_bytes(f.text) + 1000, "xyz", 3), "prefix then new bytes");
    expect(!memcmp(nuni_str_bytes(root), original, sizeof original), "unchanged root");
    nuni_drop(root);
    nuni_dequeue(&f);
    f.waits = NUNI_RUNS;
    nuni_host_receive_into(handle, f.text, 99997, 1, NUNI_NO_STEP);
    expect(f.waits == NUNI_READS, "waiting for more");
    while (f.waits == NUNI_READS) nuni_wait_more();
    expect(f.code == -ETIMEDOUT && nuni_live_objects() == 0, "timeout releases the prefix");
    nuni_dequeue(&f);

    f.waits = NUNI_RUNS;
    nuni_host_receive_into(handle, nuni_str_of("a", 1), 100000, 1000, NUNI_NO_STEP);
    close(fd[1]);
    nuni_poll(1000);
    expect(f.waits == NUNI_READY && f.code == 0 && !f.timed, "EOF after a prefix");
    nuni_dequeue(&f);
    nuni_host_close(handle);
    nuni_loop_end();
    close(nuni_host.event);
    expect(nuni_live_objects() == 0, "buffers freed");
    nuni_write(1, "ok\n", 3);
}
