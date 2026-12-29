/* Cells: a value that several threads change at once, and fibers that wait for a change. */

#define THREADS 4
#define TIMES 20000

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

/* A value with a number in it, and a part that a change keeps. */
static nuni_w value(int64_t n, nuni_w part) {
    nuni_w v = nuni_con(0, 1, 2);
    nuni_dup(part);
    NUNI_F(v)[0] = part;
    NUNI_F(v)[1] = (nuni_w)n;
    return v;
}

static int64_t number(nuni_w v) { return (int64_t)NUNI_F(v)[1]; }

static nuni_w cell;

/* One change as compiled code makes it: read, compute, put, and again if it was too late. After three times alone. */
static void add(int64_t n) {
    for (int tries = 0;; tries++) {
        nuni_w old = nuni_host_cell_get(cell, nuni_bool(tries == 3));
        nuni_w new = value(number(old) + n, NUNI_F(old)[0]);
        int64_t done = nuni_host_cell_put(cell, old, new);
        nuni_drop(new);
        nuni_drop(old);
        expect(tries < 3 || done == NUNI_TRUE, "too late, though alone");
        if (done == NUNI_TRUE) return;
    }
}

/* A thread has a heap of its own. */
static void begins(nuni_fiber *f) {
    nuni_heap_start();
    expect(nuni_map_segment(), "a heap");
    nuni_host.now = f;
}

static void *adder(void *unused) {
    nuni_fiber f = {0};
    begins(&f);
    for (int i = 0; i < TIMES; i++) add(1);
    expect(nuni_live_objects() == 0, "a thread leaves something");
    free(nuni_dead.items);
    nuni_heap_end();
    return NULL;
}

static void *one(void *unused) {
    nuni_fiber f = {0};
    begins(&f);
    add(5);
    free(nuni_dead.items);
    nuni_heap_end();
    return NULL;
}

static void started(pthread_t *t, void *(*what)(void *)) { expect(!pthread_create(t, NULL, what, NULL), "a thread"); }

static int own_cells(void) {
    int n = 0;
    for (nuni_state *s = nuni_cells_own; s; s = s->next) n++;
    return n;
}

/* A new cell with number `n` and `part`. */
static nuni_w cell_of(int64_t n, nuni_w part) {
    nuni_w v = value(n, part), made = nuni_host_cell(v);
    nuni_drop(v);
    return made;
}

/* One thread keeps values as they are, and all are copied before there is another. */
static void alone_and_then_not(void) {
    nuni_w word = nuni_str_of("a text of more than a few bytes, so that it is an object", 56);
    nuni_w a = cell_of(1, word), b = cell_of(2, word), c = cell_of(3, word), d = cell_of(4, word);
    nuni_w in = cell_of(5, d);
    nuni_drop(d);
    expect(own_cells() == 5 && nuni_shared_objects == 5, "a value was copied for one thread");
    nuni_w held = nuni_host_cell_get(a, NUNI_FALSE);
    expect(NUNI_F(held)[0] == word, "what one thread reads is not what it wrote");
    /* From the middle, the start and the end of their list. */
    nuni_drop(b);
    expect(own_cells() == 4, "one that ended is still in the list");
    b = cell_of(6, word);
    nuni_drop(b);
    nuni_drop(a);
    expect(own_cells() == 3 && number(held) == 1, "the first and the last");
    nuni_drop(held);

    /* A change begins, and a fiber waits, before there are more threads. */
    cell = c;
    nuni_w old = nuni_host_cell_get(c, NUNI_FALSE), before = nuni_host_cell_get(in, NUNI_FALSE), new = value(7, word);
    nuni_fiber *f = nuni_host.now;
    nuni_dup(in), nuni_dup(before);
    nuni_host_cell_wait(in, before, NUNI_NO_STEP);
    expect(f->waits == NUNI_CHANGES, "does not wait");
    nuni_cells_share();
    nuni_cells_share();
    expect(own_cells() == 0, "some are still one thread's");
    nuni_w now = nuni_host_cell_get(c, NUNI_FALSE);
    expect(now != old && NUNI_H(now)->rc < 0 && NUNI_H(NUNI_F(now)[0])->rc < 0 && number(now) == 3, "it is not of all threads");
    nuni_drop(now);
    expect(nuni_host_cell_put(c, old, new) == NUNI_FALSE, "a change of what was copied meanwhile");
    nuni_drop(old);
    nuni_drop(new);
    pthread_t t;
    cell = in;
    started(&t, one);
    nuni_poll(10000);
    pthread_join(t, NULL);
    expect(f->waits == NUNI_READY, "does not hear of another thread's change");
    nuni_dequeue(f);
    now = nuni_host_cell_get(in, NUNI_FALSE);
    nuni_w inner = nuni_host_cell_get(NUNI_F(now)[0], NUNI_FALSE);
    expect(number(now) == 10 && number(inner) == 4, "a cell in a cell");
    nuni_drop(inner);
    nuni_drop(now);
    nuni_drop(before);
    nuni_drop(in);
    nuni_drop(c);
    nuni_drop(word);
    expect(nuni_live_objects() == 0 && nuni_shared_objects == 0, "something is left");
    *f = (nuni_fiber){0};
}

static void nuni_program(void) {
    nuni_fiber f = {0};
    nuni_host.now = &f;
    expect(nuni_loop_make(&nuni_host.epoll, &nuni_host.event), "event loop");

    alone_and_then_not();
    nuni_w word = nuni_str_of("kept", 4), first = value(1, word);
    cell = nuni_host_cell(first);
    nuni_w other = nuni_host_cell(first);
    expect(nuni_host_cell_id(cell) != nuni_host_cell_id(other), "two cells of one number");
    nuni_drop(other);
    nuni_drop(first);
    nuni_drop(word);

    /* What was read stays as it is, and is too old after a change. */
    nuni_w old = nuni_host_cell_get(cell, NUNI_FALSE);
    expect(number(old) == 1 && nuni_str_len(NUNI_F(old)[0]) == 4, "what it holds");
    nuni_w part = NUNI_F(old)[0];
    f.untaken = 1;
    expect(nuni_host_cell_put(cell, old, old) == NUNI_TRUE && !f.untaken, "the same value");
    add(1);
    expect(number(old) == 1, "a reader's value has changed");
    nuni_w late = value(9, part);
    f.untaken = 1;
    expect(nuni_host_cell_put(cell, old, late) == NUNI_FALSE && f.untaken, "a change that is too late");
    nuni_drop(late);
    nuni_w now = nuni_host_cell_get(cell, NUNI_FALSE);
    expect(number(now) == 2 && NUNI_F(now)[0] == part, "a part that was kept is another one");
    nuni_drop(now);
    printf("one thread\n");

    pthread_t threads[THREADS];
    for (int i = 0; i < THREADS; i++) started(&threads[i], adder);
    for (int i = 0; i < THREADS; i++) pthread_join(threads[i], NULL);
    now = nuni_host_cell_get(cell, NUNI_FALSE);
    printf("%ld\n", (long)number(now));

    /* It holds something else by now, so there is nothing to wait for. */
    nuni_dup(cell);
    nuni_host_cell_wait(cell, old, NUNI_NO_STEP);
    expect(f.waits == NUNI_READY, "waits though it has changed");
    nuni_dequeue(&f);

    /* Two wait, one of them is cancelled, and another thread makes the change. */
    f = (nuni_fiber){0};
    nuni_fiber g = {0};
    nuni_dup(cell), nuni_dup(now);
    nuni_host_cell_wait(cell, now, NUNI_NO_STEP);
    expect(f.waits == NUNI_CHANGES, "does not wait");
    nuni_host.now = &g;
    nuni_dup(cell), nuni_dup(now);
    nuni_host_cell_wait(cell, now, NUNI_NO_STEP);
    expect(g.waits == NUNI_CHANGES, "the second does not wait");
    nuni_poll(0);
    expect(f.waits == NUNI_CHANGES && g.waits == NUNI_CHANGES, "goes on without a change");
    /* The same value is no change. */
    expect(nuni_host_cell_put(cell, now, now) == NUNI_TRUE, "the same value again");
    nuni_poll(0);
    expect(f.waits == NUNI_CHANGES, "goes on with the same value");
    nuni_cancel(&g);
    expect(g.waits == NUNI_READY, "a cancelled one still waits");
    nuni_dequeue(&g);
    pthread_t t;
    started(&t, one);
    nuni_poll(10000);
    pthread_join(t, NULL);
    expect(f.waits == NUNI_READY && f.code == 0, "does not hear of the change");
    nuni_dequeue(&f);
    nuni_drop(now);
    now = nuni_host_cell_get(cell, NUNI_FALSE);
    printf("%ld\n", (long)number(now));
    nuni_drop(now);
    nuni_drop(cell);
    printf("%zu and %zu left\n", nuni_live_objects(), (size_t)nuni_shared_objects);
    nuni_loop_end();
    close(nuni_host.event);
}
