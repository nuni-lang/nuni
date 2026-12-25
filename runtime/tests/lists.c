/* Lists against plain arrays: random operations on lists that share their blocks, each list
 * compared with its model after every one, and nothing left at the end. An element with a pointer
 * may hold any of the lists, the one it is put in too. */

#define LISTS 12
/* To try others: the longest list, the words of an element, one in how many elements holds a
 * list, the operations and their seed. */
#ifndef SEED
#define MOST 60
#define WW 2
#define HOLD 6
#define STEPS 100000
#define SEED 7
#endif

static uint64_t seed = SEED;
static uint32_t rnd(uint32_t n) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return (uint32_t)(seed >> 33) % n;
}

/* An element is an object holding its number, then the number: a pointer and a scalar. Or, for
 * elements of no pointer (`P` is 0), the number's complement in its place. */
enum { W = WW };
static int P = 1;
typedef struct { elmx_list l; int64_t v[2 * MOST + 1]; int n; } slot;
static slot s[LISTS];

static void element(elmx_w *x, int64_t v) {
    for (int k = 1; k < W; k++) x[k] = (elmx_w)v;
    if (P == 0) { if (W > 1) x[0] = ~(elmx_w)v; else x[0] = (elmx_w)v; return; }
    /* The object holds one of the lists too, perhaps the one it is put in. */
    slot *h = &s[rnd(LISTS)];
    int hold = rnd(HOLD) == 0;
    x[0] = elmx_con(0, 1, 2);
    ELMX_F(x[0])[0] = hold ? h->l.block : ELMX_EMPTY;
    if (hold) elmx_dup(h->l.block);
    ELMX_F(x[0])[1] = (elmx_w)v;
}
#define VAL(w) (P ? (int64_t)ELMX_F((w)[0])[1] : W > 1 ? (int64_t)(w)[1] : (int64_t)(w)[0])

static void same(const elmx_w *x, int64_t v, const char *what) {
    int ok = P == 0 ? x[0] == (W > 1 ? ~(elmx_w)v : (elmx_w)v) : (int64_t)ELMX_F(x[0])[1] == v && ELMX_H(x[0])->rc > 0;
    for (int k = 1; k < W; k++) ok &= x[k] == (elmx_w)v;
    if (ok) return;
    printf("%s: not %ld\n", what, (long)v);
    exit(1);
}

static void check(const slot *a, const char *what) {
    int n = 0;
    for (elmx_list l = a->l; !elmx_list_empty(l); l = elmx_list_rest(l), n++) {
        if (n == a->n) { printf("%s: too long\n", what); exit(1); }
        same(elmx_list_words(l.block, l.at, W), a->v[n], what);
    }
    if (n != a->n || elmx_list_length(a->l) != n) { printf("%s: %d long, not %d\n", what, n, a->n); exit(1); }
}

static void clear(slot *a) {
    elmx_drop(a->l.block);
    a->l = ELMX_NO_LIST;
    a->n = 0;
}

static void step(void) {
    slot *a = &s[rnd(LISTS)], *b = &s[rnd(LISTS)];
    elmx_w x[W];
    int64_t v = rnd(1000);
    const char *what = "";
    /* Most of the time a few hundred operations of one kind on one list: a queue, or one added to
     * at both ends. */
    static int mode, left;
    if (left-- <= 0) mode = (int)rnd(6), left = (int)rnd(400);
    int op = (int)rnd(11);
    if (mode < 5 && rnd(4)) op = (int[5][4]){{0, 0, 6, 6}, {2, 6, 2, 6}, {0, 6, 0, 10}, {2, 2, 2, 6}, {6, 10, 6, 2}}[mode][rnd(4)];
    if (mode < 5 && rnd(3)) a = &s[mode];
    switch (op) {
    case 0: case 1: /* a = v :: a */
        what = "cons";
        if (a->n == MOST) return;
        element(x, v);
        a->l = elmx_list_cons(x, a->l, W, P);
        memmove(a->v + 1, a->v, (size_t)a->n++ * sizeof v);
        a->v[0] = v;
        break;
    case 2: /* its first element out */
        what = "take";
        if (a->n == 0) return;
        a->l = elmx_list_take(a->l, x, W, P);
        same(x, a->v[0], what);
        if (P) elmx_drop(x[0]);
        memmove(a->v, a->v + 1, (size_t)--a->n * sizeof v);
        break;
    case 3: /* b = a, or a tail of it */
        what = "share";
        if (a == b) return;
        clear(b);
        *b = *a;
        for (int k = a->n ? (int)rnd((uint32_t)a->n + 1) : 0; k > 0; k--) {
            b->l = elmx_list_rest(b->l);
            memmove(b->v, b->v + 1, (size_t)--b->n * sizeof v);
        }
        elmx_dup(b->l.block);
        break;
    case 4:
        what = "drop";
        if (rnd(8)) return;
        clear(a);
        break;
    case 5: /* b = the elements of a that pass, then a list held elsewhere */
        what = "build";
        if (a == b) return;
        {
            slot out = {ELMX_NO_LIST, {0}, 0}, *end = &s[rnd(LISTS)];
            elmx_w to = ELMX_EMPTY;
            uint32_t keep = rnd(4) ? 1 + rnd(3) : 40;
            for (elmx_list l = a->l; !elmx_list_empty(l); l = elmx_list_rest(l)) {
                const elmx_w *w = elmx_list_words(l.block, l.at, W);
                if ((uint64_t)VAL(w) % keep) continue;
                memcpy(x, w, sizeof x);
                if (P) elmx_dup(x[0]);
                to = elmx_list_add(to, x, W, P);
                out.v[out.n++] = VAL(w);
            }
            if (out.n + end->n > MOST) end = NULL;
            if (end) {
                elmx_dup(end->l.block);
                memcpy(out.v + out.n, end->v, (size_t)end->n * sizeof v);
                out.n += end->n;
            }
            out.l = elmx_list_end(to, end ? end->l : ELMX_NO_LIST);
            clear(b);
            *b = out;
        }
        break;
    case 6:
        what = "push";
        if (a->n == MOST) return;
        element(x, v);
        a->l = elmx_list_push(a->l, x, W, P);
        a->v[a->n++] = v;
        break;
    case 7: {
        what = "set";
        if (a->n == 0) return;
        int64_t i = rnd((uint32_t)a->n);
        element(x, v);
        a->l = elmx_list_set(a->l, i, x, W, P);
        a->v[i] = v;
        break;
    }
    case 10: { /* a = a ++ b, b still held */
        what = "append";
        if (a->n + b->n > MOST) return;
        elmx_dup(b->l.block);
        int n = b->n;
        int64_t copy[MOST];
        memcpy(copy, b->v, (size_t)n * sizeof *copy);
        a->l = elmx_list_append(a->l, b->l, W, P);
        memcpy(a->v + a->n, copy, (size_t)n * sizeof *copy);
        a->n += n;
        break;
    }
    case 9: { /* a = the elements of a that pass, written over it, then a list held elsewhere */
        what = "in place";
        slot *end = &s[rnd(LISTS)];
        if (a->n == 0 || a == end || !elmx_list_lend(a->l.block, a->l.at)) return;
        elmx_w block = a->l.block;
        int64_t to = a->l.at;
        int kept = 0, n = 0;
        uint32_t keep = rnd(4) ? 1 + rnd(3) : 40;
        for (int64_t i = a->l.at; elmx_list_more(block, i) == ELMX_CONS; i++, n++) {
            memcpy(x, elmx_list_words(block, i, W), sizeof x);
            if ((uint64_t)a->v[n] % keep) {
                if (P) elmx_drop(x[0]);
                continue;
            }
            memcpy(elmx_list_words(block, to++, W), x, sizeof x);
            a->v[kept++] = a->v[n];
        }
        slot none = {ELMX_NO_LIST, {0}, 0};
        if (kept + end->n > MOST) end = &none;
        elmx_dup(end->l.block);
        a->l = elmx_list_cut(block, to, end->l);
        memcpy(a->v + kept, end->v, (size_t)end->n * sizeof v);
        a->n = kept + end->n;
        break;
    }
    case 8: {
        what = "get";
        int64_t i = (int64_t)rnd(MOST) - 1;
        if (i < 0 || i >= a->n) return;
        elmx_list at = elmx_list_seek(a->l, i);
        same(elmx_list_words(at.block, at.at, W), a->v[i], what);
        break;
    }
    }
    for (int i = 0; i < LISTS; i++) if (MOST < 100 || &s[i] == a || rnd(20) == 0) check(&s[i], what);
}

static void elmx_program(void) {
    for (P = 0; P < 2; P++) {
        for (int i = 0; i < LISTS; i++) s[i].l = ELMX_NO_LIST;
        for (int i = 0; i < STEPS; i++) step();
        for (int i = 0; i < LISTS; i++) clear(&s[i]);
        printf("%zu left\n", elmx_live_objects());
    }

    /* A long list from each end, of one word and of nine, and its tail alone. */
    elmx_list l = ELMX_NO_LIST;
    elmx_w to = ELMX_EMPTY;
    for (elmx_w i = 0; i < 1000000; i++) {
        l = elmx_list_cons(&i, l, 1, 0);
        elmx_w wide[9] = {[8] = i};
        to = elmx_list_add(to, wide, 9, 0);
    }
    elmx_list r = elmx_list_end(to, ELMX_NO_LIST);
    printf("%ld %ld %ld\n", (long)elmx_list_length(l), (long)elmx_list_item(l.block, elmx_list_seek(l, 999999).at, 0, 1), (long)elmx_list_item(r.block, elmx_list_seek(r, 999999).at, 8, 9));
    elmx_drop(l.block);
    elmx_drop(r.block);

    /* A list a million lists deep in its chain is freed without the C stack. */
    l = ELMX_NO_LIST;
    for (elmx_w i = 0; i < 1000000; i++) {
        elmx_dup(l.block);
        elmx_w held = l.block;
        l = elmx_list_cons(&i, l, 1, 0);
        elmx_drop(held);
    }
    printf("%ld\n", (long)elmx_list_length(l));
    elmx_drop(l.block);
    printf("%zu left\n", elmx_live_objects());
}
