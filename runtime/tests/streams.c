/* What streams rest on: scopes that close what was opened in them, latches, bytes given back, and a word about the other
 * side of a connection. */

static nuni_fiber f;

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

/* The running fiber's step ended with this answer, and the next one can begin. */
static void answered(int64_t code, const char *text, const char *what) {
    expect(f.waits == NUNI_READY && f.code == code, what);
    expect(nuni_str_len(f.text) == (int64_t)strlen(text) && !memcmp(nuni_str_bytes(f.text), text, strlen(text)), what);
    nuni_dequeue(&f);
    nuni_drop(f.text);
    f.text = nuni_no_text();
    f.waits = NUNI_RUNS;
}

/* What closes something says which it is, and that it is closed. */
static char said[64];
static nuni_w close_one(nuni_w self, const nuni_w *args) {
    char name[2] = {(char)NUNI_F(self)[1]};
    strcat(said, name);
    expect(f.masked > 0, "it can be interrupted");
    nuni_drop(self);
    nuni_drop(args[1]);
    nuni_host_closed(0);
    return 1;
}
static nuni_w go_on(nuni_w self, const nuni_w *args) {
    strcat(said, "!");
    nuni_drop(self);
    nuni_drop(args[1]);
    return 1;
}
static const uint8_t pointer[2] = {0, 1};
static const nuni_info closes = {close_one, 2, 1, pointer}, goes_on = {go_on, 2, 0, pointer};

static nuni_w closer(char name) {
    nuni_w c = nuni_closure(&closes, 0, 1);
    NUNI_F(c)[1] = (nuni_w)name;
    return c;
}

static void says(const char *want, const char *what) {
    if (strcmp(said, want)) printf("%s: \"%s\", not \"%s\"\n", what, said, want);
    said[0] = 0;
}

static void scopes(void) {
    /* The latest first, a scope in another at its place, and a latch without a word. */
    int64_t all = nuni_host_scope(0);
    nuni_host_own(all, closer('a'));
    int64_t inner = nuni_host_scope(all);
    nuni_host_own(all, closer('d'));
    nuni_host_own(inner, closer('b'));
    nuni_host_latch(all);
    nuni_host_scope(inner);
    nuni_host_own(inner, closer('c'));
    nuni_host_unwind(all, NUNI_NO_STEP);
    says("dcba", "all");
    answered(0, "", "after all");
    expect(f.masked == 0 && f.after == NULL, "a mask is left");

    /* An inner one that was closed by itself is not closed again. */
    all = nuni_host_scope(0);
    nuni_host_own(all, closer('a'));
    inner = nuni_host_scope(all);
    nuni_host_own(inner, closer('b'));
    nuni_host_own(all, closer('c'));
    nuni_host_unwind(inner, NUNI_NO_STEP);
    says("b", "the inner one");
    answered(0, "", "after the inner one");
    nuni_host_unwind(all, NUNI_NO_STEP);
    says("ca", "the others");
    answered(0, "", "after the others");

    /* An empty one goes on at once. */
    nuni_host_unwind(nuni_host_scope(0), nuni_closure(&goes_on, 0, 0));
    says("!", "an empty one");
    expect(f.waits == NUNI_RUNS, "an empty one waits");

    /* One that is cancelled closes all, but does not go on. */
    all = nuni_host_scope(0);
    nuni_host_own(all, closer('a'));
    nuni_host_own(all, closer('b'));
    f.cancelled = 1;
    nuni_host_unwind(all, nuni_closure(&goes_on, 0, 0));
    says("ba", "a cancelled one");
    expect(f.waits == NUNI_RUNS && f.masked == 0, "a cancelled one goes on");
    f.cancelled = 0;
    printf("scopes\n");
}

static void latches(void) {
    int64_t all = nuni_host_scope(0), latch = nuni_host_latch(all);
    /* Told before somebody waits, twice, which is once. */
    nuni_host_tell(latch);
    nuni_host_tell(latch);
    nuni_host_await(latch, NUNI_NO_STEP);
    answered(0, "", "told before");
    nuni_host_await(latch, NUNI_NO_STEP);
    expect(f.waits == NUNI_AWAITS, "it was told once too often");
    nuni_host_tell(latch);
    answered(0, "", "told while it waits");
    /* Who is cancelled waits no more, and the next word is for the next one. */
    nuni_host_await(latch, NUNI_NO_STEP);
    nuni_cancel(&f);
    answered(0, "", "cancelled");
    f.cancelled = 0;
    nuni_host_tell(latch);
    expect(f.waits == NUNI_RUNS, "a cancelled one is told");
    nuni_host_await(latch, NUNI_NO_STEP);
    answered(0, "", "after a cancelled one");
    nuni_host_unwind(all, NUNI_NO_STEP);
    if (f.waits == NUNI_READY) answered(0, "", "after a latch");
    printf("latches\n");
}

static void connections(void) {
    int s[2];
    expect(!socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, s), "a pair");
    int64_t in = nuni_file_open(s[0], 0);
    /* What is given back last comes first, and all of it before what comes from the other side. */
    expect(write(s[1], "end", 3) == 3, "write");
    expect(!nuni_host_put_back(in, nuni_str_of("cd", 2)) && !nuni_host_put_back(in, nuni_str_of("ab", 2)), "give back");
    expect(!nuni_host_put_back(in, nuni_str_of("", 0)), "give nothing back");
    nuni_host_receive(in, 3, -1, NUNI_NO_STEP);
    answered(3, "abc", "a part of what was given back");
    nuni_host_receive(in, 100, -1, NUNI_NO_STEP);
    answered(1, "d", "the rest of it");
    nuni_host_receive(in, 100, -1, NUNI_NO_STEP);
    if (f.waits != NUNI_READY) nuni_poll(1000);
    answered(3, "end", "what came");

    expect(!nuni_host_note(in, 77) && nuni_host_noted(in) == 77, "a note");
    nuni_w none = nuni_host_peer(in);
    expect(nuni_str_len(none) == 0, "an address of none");
    nuni_drop(none);

    /* It hears when the other side goes, also if that has happened before. */
    nuni_host_hangup(in, NUNI_NO_STEP);
    nuni_poll(0);
    expect(f.waits == NUNI_HANGUP, "gone already");
    close(s[1]);
    nuni_poll(1000);
    answered(0, "", "gone");
    nuni_host_hangup(in, NUNI_NO_STEP);
    answered(0, "", "gone before");

    /* Given back and never read, it goes with the descriptor. A closed one is known as that. */
    expect(!nuni_host_put_back(in, nuni_str_of("left", 4)), "give back at the end");
    nuni_host_close(in);
    expect(nuni_host_put_back(in, nuni_str_of("x", 1)) == -EBADF, "given back to a closed one");
    expect(nuni_host_note(in, 1) == -EBADF && nuni_host_noted(in) == -EBADF && nuni_host_finish(in) == -EBADF, "a closed one");
    nuni_host_hangup(in, NUNI_NO_STEP);
    answered(0, "", "a closed one is gone");

    /* Nothing more comes, but the other side can still answer. */
    expect(!socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, s), "another pair");
    in = nuni_file_open(s[0], 0);
    expect(!nuni_host_finish(in), "finish");
    char byte;
    expect(read(s[1], &byte, 1) == 0 && write(s[1], "y", 1) == 1, "the end is not there");
    nuni_host_receive(in, 9, -1, NUNI_NO_STEP);
    if (f.waits != NUNI_READY) nuni_poll(1000);
    answered(1, "y", "an answer after the end");
    nuni_host_close(in);
    close(s[1]);

    /* The address of the other side. */
    int door = socket(AF_INET, SOCK_STREAM, 0), us = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    socklen_t size = sizeof at;
    expect(!bind(door, (void *)&at, size) && !listen(door, 1) && !getsockname(door, (void *)&at, &size), "listen");
    expect(!connect(us, (void *)&at, size), "connect");
    in = nuni_file_open(us, 0);
    nuni_w peer = nuni_host_peer(in);
    printf("%.*s\n", (int)nuni_str_len(peer), nuni_str_bytes(peer));
    nuni_drop(peer);
    nuni_host_close(in);
    close(door);
    printf("connections\n");
}

static void nuni_program(void) {
    char base;
    nuni_host.base = &base;
    nuni_host.now = &f;
    f.then = NUNI_NO_STEP;
    f.text = nuni_no_text();
    expect(nuni_loop_make(&nuni_host.epoll, &nuni_host.event), "event loop");
    scopes();
    latches();
    connections();
    printf("%zu left\n", nuni_live_objects());
    nuni_loop_end();
    close(nuni_host.event);
}
