/* Copies of values, for this thread and for all: random webs of objects of every kind, in which many hold the same one.
 * A copy has to say what the original says, to hold twice what that holds twice, to have nothing of it, and to stay as it
 * is when the original goes. */

/* How many objects a web is made of at most. In a large one, the table of those held twice has to grow. */
#define NODES 400
#define SEEN 4096

static uint64_t seed = 11;
static uint32_t rnd(uint32_t n) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return (uint32_t)(seed >> 33) % n;
}

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static nuni_w code(nuni_w self, const nuni_w *args) { return self; }
static const uint8_t pointer[4] = {1, 0, 1, 0};
/* One that captures a pointer and a number, and waits for four arguments. */
static const nuni_info info = {code, 4, 2, pointer};

/* A constructor's tag is how many fields it has, so that a walk knows. */
static nuni_w any(const nuni_w *made, int n) {
    if (n == 0 || rnd(5) == 0) return 2 * rnd(100) + 1;
    nuni_w v = made[rnd((uint32_t)n)];
    nuni_dup(v);
    return v;
}

static nuni_w text(size_t n) {
    char *bytes;
    nuni_w s = nuni_str_new((int64_t)n, &bytes);
    for (size_t i = 0; i < n; i++) bytes[i] = (char)('a' + rnd(26));
    return s;
}

static nuni_w node(const nuni_w *made, int n) {
    switch (rnd(7)) {
    case 0: return text(rnd(40));
    case 1: { /* A piece of a text: short ones become texts, and long ones keep theirs. */
        size_t size = rnd(3) ? 200 : 3 * NUNI_PIECE;
        nuni_w s = text(size), piece = nuni_str_slice(3, (int64_t)size - rnd(90), s);
        if (rnd(2)) return nuni_drop(s), piece;
        nuni_w both = nuni_con(2, 2, 2);
        NUNI_F(both)[0] = s;
        NUNI_F(both)[1] = piece;
        return both;
    }
    case 2: { /* A list of a pointer and a number, perhaps going on with another part of itself. */
        nuni_w to = NUNI_EMPTY;
        for (int i = (int)rnd(12); i >= 0; i--) {
            nuni_w x[2] = {any(made, n), rnd(1000)};
            to = nuni_list_add(to, x, 2, 1);
        }
        nuni_list l = nuni_list_end(to, NUNI_NO_LIST);
        for (int i = (int)rnd(3); i > 0; i--) {
            nuni_w held = l.block;
            nuni_dup(held);
            nuni_w x[2] = {any(made, n), rnd(1000)};
            l = nuni_list_cons(x, l, 2, 1);
            nuni_drop(held);
        }
        nuni_w c = nuni_con(2, 1, 2);
        NUNI_F(c)[0] = l.block;
        NUNI_F(c)[1] = (nuni_w)l.at;
        return c;
    }
    case 3: {
        nuni_w c = nuni_closure(&info, 1, 2);
        NUNI_F(c)[1] = any(made, n);
        NUNI_F(c)[2] = rnd(1000);
        return c;
    }
    case 4: { /* It has some of its arguments, and the second and fourth are numbers that may look like addresses. */
        nuni_w c = nuni_closure(&info, 1, 2);
        NUNI_F(c)[1] = any(made, n);
        NUNI_F(c)[2] = rnd(1000);
        int64_t given = 1 + rnd(3);
        nuni_w args[3] = {any(made, n), 8 * rnd(1000), 0};
        if (given == 3) args[2] = any(made, n);
        return nuni_pap(c, given, args);
    }
    default: {
        uint8_t fields = (uint8_t)(1 + rnd(9)), scan = (uint8_t)rnd(fields + 1u);
        nuni_w c = nuni_con(fields, scan, fields);
        for (int i = 0; i < fields; i++) NUNI_F(c)[i] = i < scan ? any(made, n) : 8 * rnd(1000);
        return c;
    }
    }
}

/* What a value says, as a number: what each object is and holds, and for one met before, which that was. */
typedef struct {
    nuni_w seen[SEEN];
    int n;
    uint64_t said;
} walk;

static void say(walk *w, uint64_t x) { w->said = (w->said ^ x) * UINT64_C(0x9E3779B97F4A7C15), w->said ^= w->said >> 29; }

static void visit(walk *w, nuni_w v) {
    if (v & 1) return say(w, v);
    for (int i = 0; i < w->n; i++)
        if (w->seen[i] == v) return say(w, 1000000 + (uint64_t)i);
    expect(w->n < SEEN, "too many objects for this test");
    w->seen[w->n++] = v;
    nuni_w *f = NUNI_F(v);
    int kind = NUNI_H(v)->kind;
    if (kind == NUNI_STRING || kind == NUNI_SLICE) {
        say(w, (uint64_t)nuni_str_len(v));
        for (int64_t i = 0; i < nuni_str_len(v); i++) say(w, (uint8_t)nuni_str_bytes(v)[i]);
        return;
    }
    say(w, (uint64_t)kind << 16 | (uint64_t)NUNI_H(v)->tag << 8 | NUNI_H(v)->scan);
    if (kind == NUNI_CON)
        for (int i = 0; i < NUNI_H(v)->tag; i++) i < NUNI_H(v)->scan ? visit(w, f[i]) : say(w, f[i]);
    else if (kind == NUNI_CLOSURE) say(w, f[0]), visit(w, f[1]), say(w, f[2]);
    else if (kind == NUNI_PAP) {
        visit(w, f[0]), say(w, f[1]);
        for (size_t i = 0; i < f[1]; i++) pointer[i] ? visit(w, f[2 + i]) : say(w, f[2 + i]);
    } else {
        nuni_block *b = NUNI_BLOCK(v);
        expect(kind == NUNI_LIST, "an object of no known kind");
        say(w, (uint64_t)b->used << 32 | b->end);
        for (int64_t i = b->used; i < b->end; i++) visit(w, nuni_list_item(v, i, 0, 2)), say(w, nuni_list_item(v, i, 1, 2));
        visit(w, b->next), say(w, b->next_at);
    }
}

static walk a, b;
static uint64_t said(walk *w, nuni_w v) {
    w->n = 0;
    w->said = 0;
    visit(w, v);
    return w->said;
}

static nuni_w web(int size) {
    nuni_w made[NODES];
    for (int i = 0; i < size; i++) made[i] = node(made, i);
    nuni_w root = nuni_con(4, 4, 4);
    for (int i = 0; i < 4; i++) NUNI_F(root)[i] = made[size - 1 - i], nuni_dup(made[size - 1 - i]);
    for (int i = 0; i < size; i++) nuni_drop(made[i]);
    return root;
}

/* What four threads read at once, and take and give back. */
static nuni_w ours;
static uint64_t wanted;
static void *reader(void *unused) {
    nuni_heap_start();
    expect(nuni_map_segment(), "a heap");
    walk *w = malloc(sizeof *w);
    for (int i = 0; i < 300; i++) {
        nuni_dup(ours);
        nuni_w part = NUNI_F(ours)[i % 4];
        nuni_dup(part);
        expect(said(w, ours) == wanted, "a thread reads something else");
        nuni_drop(ours);
        nuni_drop(part);
    }
    free(w);
    free(nuni_dead.items);
    nuni_heap_end();
    return NULL;
}

static void nuni_program(void) {
    size_t before = nuni_live_objects();
    for (int round = 0; round < 3000; round++) {
        int shared = round % 2;
        nuni_w from = web(round % 50 < 2 ? NODES : 40);
        uint64_t what = said(&a, from);
        nuni_w to = nuni_copy(from, shared);
        expect(said(&a, from) == what, "the original has changed");
        expect(said(&b, to) == what, "the copy says something else");
        expect(a.n == b.n, "the copy has other objects");
        for (int i = 0; i < b.n; i++) {
            expect(shared ? nuni_rc(b.seen[i]) < 0 : nuni_rc(b.seen[i]) > 0, "a count of the wrong kind");
            for (int k = 0; k < a.n; k++) expect(a.seen[k] != b.seen[i], "the copy has a part of the original");
        }
        nuni_drop(from);
        expect(said(&b, to) == what, "the copy went with the original");
        if (shared) {
            /* What all threads have already is taken as it is, also inside of something new. */
            nuni_w again = nuni_copy(to, 1), around = nuni_con(1, 1, 1);
            expect(again == to, "a second copy for all threads");
            NUNI_F(around)[0] = again;
            nuni_w copied = nuni_copy(around, 1);
            expect(copied != around && NUNI_F(copied)[0] == to, "what all have is copied again");
            nuni_drop(around);
            nuni_drop(copied);
            expect(said(&b, to) == what, "the shared value has changed");
        }
        nuni_drop(to);
        expect(nuni_live_objects() == before && nuni_shared_objects == 0, "something is left");
    }
    printf("webs\n");

    nuni_w mine = web(40);
    ours = nuni_copy(mine, 1);
    nuni_drop(mine);
    wanted = said(&a, ours);
    pthread_t threads[4];
    for (int i = 0; i < 4; i++) expect(!pthread_create(&threads[i], NULL, reader, NULL), "a thread");
    for (int i = 0; i < 4; i++) pthread_join(threads[i], NULL);
    expect(said(&a, ours) == wanted, "changed by reading");
    nuni_drop(ours);
    expect(nuni_shared_objects == 0, "left by the threads");
    printf("threads\n");
}
