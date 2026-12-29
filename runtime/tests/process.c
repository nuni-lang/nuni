/* Programs that are started and talked to. The loop that started one hears of its end, whether somebody waits or not. */

static nuni_fiber f;

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static void until_ready(nuni_fiber *one, const char *what) {
    for (int i = 0; i < 500 && one->waits != NUNI_READY; i++) nuni_poll(20);
    expect(one->waits == NUNI_READY, what);
}

static void next(nuni_fiber *one) {
    nuni_dequeue(one);
    nuni_drop(one->text);
    one->text = nuni_no_text();
    one->child = NULL;
    one->waits = NUNI_RUNS;
}

typedef struct { int64_t number, in, out, err; } running;

static void begin(const char *script) {
    char args[200];
    int n = snprintf(args, sizeof args, "-c%c%s", 0, script) + 1;
    nuni_w path = nuni_str_of("sh", 2), all = nuni_str_of(args, n);
    nuni_host_start(path, all, NUNI_NO_STEP);
    until_ready(&f, "a program does not start");
}

static running start(const char *script) {
    begin(script);
    running r = {.number = f.code};
    expect(r.number > 0, "no program");
    char text[100];
    snprintf(text, sizeof text, "%.*s", (int)nuni_str_len(f.text), nuni_str_bytes(f.text));
    long long a, b, c;
    expect(sscanf(text, "%lld %lld %lld", &a, &b, &c) == 3, "its streams");
    r.in = a, r.out = b, r.err = c;
    next(&f);
    return r;
}

static void shows(int64_t from, const char *name) {
    printf("%s: ", name);
    for (;;) {
        nuni_host_receive(from, 100, -1, NUNI_NO_STEP);
        until_ready(&f, "nothing comes");
        int64_t n = f.code;
        if (n > 0) printf("%.*s", (int)nuni_str_len(f.text), nuni_str_bytes(f.text));
        next(&f);
        if (n <= 0) break;
    }
    printf("\n");
}

static void ends(running r, const char *what) {
    nuni_host_exited(r.number, NUNI_NO_STEP);
    until_ready(&f, "it does not end");
    printf("%s: %ld\n", what, (long)f.code);
    next(&f);
}

static void forget(running r) {
    nuni_host_close(r.in), nuni_host_close(r.out), nuni_host_close(r.err);
    nuni_host_forget(r.number);
}

static void nuni_program(void) {
    nuni_host.now = &f;
    f.then = NUNI_NO_STEP;
    f.text = nuni_no_text();
    expect(nuni_loop_make(&nuni_host.epoll, &nuni_host.event), "event loop");

    running r = start("cat; echo problem >&2; exit 7");
    nuni_host_send(r.in, nuni_str_of("hello", 5), NUNI_NO_STEP);
    until_ready(&f, "it takes nothing");
    next(&f);
    nuni_host_close(r.in);
    shows(r.out, "out");
    shows(r.err, "err");
    ends(r, "its code");
    ends(r, "its code again");
    expect(nuni_host_signal(r.number, SIGTERM) == 0, "a signal after the end");
    forget(r);
    ends(r, "forgotten");

    /* Two wait for one that a signal ends, and a third is cancelled. */
    r = start("exec sleep 100");
    nuni_host_forget(r.number); /* Not while it runs. */
    expect(nuni_find_child(r.number) != NULL, "a program that runs is forgotten");
    expect(nuni_host_signal(r.number, 9999) == -EINVAL && nuni_host_signal(r.number, -1) == -EINVAL, "no such signal");
    nuni_fiber g = {.then = NUNI_NO_STEP, .text = nuni_no_text()}, h = g;
    nuni_host_exited(r.number, NUNI_NO_STEP);
    nuni_host.now = &g;
    nuni_host_exited(r.number, NUNI_NO_STEP);
    nuni_host.now = &h;
    nuni_host_exited(r.number, NUNI_NO_STEP);
    nuni_cancel(&g);
    expect(g.waits == NUNI_READY && f.waits == NUNI_EXITS && h.waits == NUNI_EXITS, "one of three is cancelled");
    next(&g);
    expect(!nuni_host_signal(r.number, SIGKILL), "a signal");
    until_ready(&f, "the first does not hear of it");
    until_ready(&h, "the second does not hear of it");
    printf("killed: %ld and %ld\n", (long)f.code, (long)h.code);
    next(&f), next(&h);
    nuni_host.now = &f;
    forget(r);
    expect(nuni_children == NULL, "a program is not forgotten");

    /* It started, but who asked for it is cancelled before it hears so. Nobody could end it any more. */
    begin("exec sleep 100");
    pid_t pid = f.child->pid;
    expect(!kill(pid, 0), "it does not run");
    nuni_cancel(&f);
    expect(kill(pid, 0) == -1 && errno == ESRCH && nuni_children == NULL, "it runs on");
    next(&f);
    f.cancelled = 0;

    nuni_w path = nuni_str_of("no-such-program", 15);
    nuni_host_start(path, nuni_str_of("", 0), NUNI_NO_STEP);
    until_ready(&f, "no answer");
    printf("no such program: %s\n", strerror((int)-f.code));
    next(&f);

    /* What still runs ends with the loop. */
    r = start("exec sleep 100");
    pid = nuni_children->pid;
    nuni_host_close(r.in), nuni_host_close(r.out), nuni_host_close(r.err);
    int event = nuni_host.event;
    nuni_loop_end();
    expect(kill(pid, 0) == -1 && errno == ESRCH, "it outlives the loop");
    close(event);
    printf("%zu left\n", nuni_live_objects());
}
