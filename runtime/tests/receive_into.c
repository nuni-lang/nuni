/* The input buffer may be a slice. A partial read must not change its parent,
 * and pending reads own the prefix until success, EOF, cancellation or timeout. */
static void expect(int ok, const char *what) {
    if (!ok) elmx_internal(what);
}

static void elmx_program(void) {
    int fd[2];
    expect(elmx_loop_make(&elmx_host.epoll, &elmx_host.event), "event loop");
    expect(socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, fd) == 0, "socket pair");
    int64_t handle = elmx_file_open(fd[0], 0);
    elmx_fiber f = {0};
    elmx_host.now = &f;
    char original[1024];
    memset(original, 'a', sizeof original);
    elmx_w root = elmx_str_of(original, sizeof original);
    elmx_w prefix = elmx_str_piece(root, 10, 1010);
    expect(write(fd[1], "xyz", 3) == 3, "send");
    elmx_host_receive_into(handle, prefix, 100000, 1000, ELMX_NO_STEP);
    expect(f.waits == ELMX_READY && f.code == 3 && elmx_str_len(f.text) == 1003, "extend slice");
    expect(!memcmp(elmx_str_bytes(f.text), original, 1000) &&
           !memcmp(elmx_str_bytes(f.text) + 1000, "xyz", 3), "prefix then new bytes");
    expect(!memcmp(elmx_str_bytes(root), original, sizeof original), "unchanged root");
    elmx_drop(root);
    elmx_dequeue(&f);
    f.waits = ELMX_RUNS;
    elmx_host_receive_into(handle, f.text, 99997, 1, ELMX_NO_STEP);
    expect(f.waits == ELMX_READS, "waiting for more");
    while (f.waits == ELMX_READS) elmx_wait_more();
    expect(f.code == -ETIMEDOUT && elmx_live_objects() == 0, "timeout releases the prefix");
    elmx_dequeue(&f);

    f.waits = ELMX_RUNS;
    elmx_host_receive_into(handle, elmx_str_of("a", 1), 100000, 1000, ELMX_NO_STEP);
    close(fd[1]);
    elmx_poll(1000);
    expect(f.waits == ELMX_READY && f.code == 0 && !f.timed, "EOF after a prefix");
    elmx_dequeue(&f);
    elmx_host_close(handle);
    elmx_loop_end();
    close(elmx_host.event);
    expect(elmx_live_objects() == 0, "buffers freed");
    elmx_write(1, "ok\n", 3);
}
