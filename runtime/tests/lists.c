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
typedef struct { nuni_list l; int64_t v[2 * MOST + 1]; int n; } slot;
static slot s[LISTS];

static void element(nuni_w *x, int64_t v) {
    for (int k = 1; k < W; k++) x[k] = (nuni_w)v;
    if (P == 0) { if (W > 1) x[0] = ~(nuni_w)v; else x[0] = (nuni_w)v; return; }
    /* The object holds one of the lists too, perhaps the one it is put in. */
    slot *h = &s[rnd(LISTS)];
    int hold = rnd(HOLD) == 0;
    x[0] = nuni_con(0, 1, 2);
    NUNI_F(x[0])[0] = hold ? h->l.block : NUNI_EMPTY;
    if (hold) nuni_dup(h->l.block);
    NUNI_F(x[0])[1] = (nuni_w)v;
}
#define VAL(w) (P ? (int64_t)NUNI_F((w)[0])[1] : W > 1 ? (int64_t)(w)[1] : (int64_t)(w)[0])

static void same(const nuni_w *x, int64_t v, const char *what) {
    int ok = P == 0 ? x[0] == (W > 1 ? ~(nuni_w)v : (nuni_w)v) : (int64_t)NUNI_F(x[0])[1] == v && NUNI_H(x[0])->rc > 0;
    for (int k = 1; k < W; k++) ok &= x[k] == (nuni_w)v;
    if (ok) return;
    printf("%s: not %ld\n", what, (long)v);
    exit(1);
}

static void check(const slot *a, const char *what) {
    int n = 0;
    for (nuni_list l = a->l; !nuni_list_empty(l); l = nuni_list_rest(l), n++) {
        if (n == a->n) { printf("%s: too long\n", what); exit(1); }
        same(nuni_list_words(l.block, l.at, W), a->v[n], what);
    }
    if (n != a->n || nuni_list_length(a->l) != n) { printf("%s: %d long, not %d\n", what, n, a->n); exit(1); }
}

static void clear(slot *a) {
    nuni_drop(a->l.block);
    a->l = NUNI_NO_LIST;
    a->n = 0;
}

static void step(void) {
    slot *a = &s[rnd(LISTS)], *b = &s[rnd(LISTS)];
    nuni_w x[W];
    int64_t v = rnd(1000);
    const char *what = "";
    /* Most of the time a few hundred operations of one kind on one list: a queue, or one added to
     * at both ends. */
    static int mode, left;
    if (left-- <= 0) mode = (int)rnd(6), left = (int)rnd(400);
    int op = (int)rnd(12);
    if (mode < 5 && rnd(4)) op = (int[5][4]){{0, 0, 6, 6}, {2, 6, 2, 6}, {0, 6, 0, 10}, {2, 2, 2, 6}, {6, 10, 6, 2}}[mode][rnd(4)];
    if (mode < 5 && rnd(3)) a = &s[mode];
    switch (op) {
    case 0: case 1: /* a = v :: a */
        what = "cons";
        if (a->n == MOST) return;
        element(x, v);
        a->l = nuni_list_cons(x, a->l, W, P);
        memmove(a->v + 1, a->v, (size_t)a->n++ * sizeof v);
        a->v[0] = v;
        break;
    case 2: /* its first element out */
        what = "take";
        if (a->n == 0) return;
        a->l = nuni_list_take(a->l, x, W, P);
        same(x, a->v[0], what);
        if (P) nuni_drop(x[0]);
        memmove(a->v, a->v + 1, (size_t)--a->n * sizeof v);
        break;
    case 3: /* b = a, or a tail of it */
        what = "share";
        if (a == b) return;
        clear(b);
        *b = *a;
        for (int k = a->n ? (int)rnd((uint32_t)a->n + 1) : 0; k > 0; k--) {
            b->l = nuni_list_rest(b->l);
            memmove(b->v, b->v + 1, (size_t)--b->n * sizeof v);
        }
        nuni_dup(b->l.block);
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
            slot out = {NUNI_NO_LIST, {0}, 0}, *end = &s[rnd(LISTS)];
            nuni_w to = NUNI_EMPTY;
            uint32_t keep = rnd(4) ? 1 + rnd(3) : 40;
            for (nuni_list l = a->l; !nuni_list_empty(l); l = nuni_list_rest(l)) {
                const nuni_w *w = nuni_list_words(l.block, l.at, W);
                if ((uint64_t)VAL(w) % keep) continue;
                memcpy(x, w, sizeof x);
                if (P) nuni_dup(x[0]);
                to = nuni_list_add(to, x, W, P);
                out.v[out.n++] = VAL(w);
            }
            if (out.n + end->n > MOST) end = NULL;
            if (end) {
                nuni_dup(end->l.block);
                memcpy(out.v + out.n, end->v, (size_t)end->n * sizeof v);
                out.n += end->n;
            }
            out.l = nuni_list_end(to, end ? end->l : NUNI_NO_LIST);
            clear(b);
            *b = out;
        }
        break;
    case 6:
        what = "push";
        if (a->n == MOST) return;
        element(x, v);
        a->l = nuni_list_push(a->l, x, W, P);
        a->v[a->n++] = v;
        /* From then on it is one block that nobody else has, so more can follow without a question. */
        for (int k = (int)rnd(8); k > 0 && a->n < MOST; k--) {
            nuni_w held = a->l.block;
            nuni_block *b = NUNI_BLOCK(held);
            if (!nuni_unique(held) || b->next != NUNI_EMPTY) { printf("a list that was added to is not its own\n"); exit(1); }
            element(x, ++v);
            /* An element that holds this very list makes it another's too. */
            if (!nuni_unique(a->l.block)) { a->l = nuni_list_push(a->l, x, W, P); a->v[a->n++] = v; break; }
            a->l = nuni_list_push_own(a->l, x, W, P);
            a->v[a->n++] = v;
        }
        break;
    case 7: {
        what = "set";
        if (a->n == 0) return;
        int64_t i = rnd((uint32_t)a->n);
        element(x, v);
        a->l = nuni_list_set(a->l, i, x, W, P);
        a->v[i] = v;
        break;
    }
    case 10: { /* a = a ++ b, b still held */
        what = "append";
        if (a->n + b->n > MOST) return;
        nuni_dup(b->l.block);
        int n = b->n;
        int64_t copy[MOST];
        memcpy(copy, b->v, (size_t)n * sizeof *copy);
        a->l = nuni_list_append(a->l, b->l, W, P);
        memcpy(a->v + a->n, copy, (size_t)n * sizeof *copy);
        a->n += n;
        break;
    }
    case 9: { /* a = the elements of a that pass, written over it, then a list held elsewhere */
        what = "in place";
        slot *end = &s[rnd(LISTS)];
        if (a->n == 0 || a == end || !nuni_list_lend(a->l.block, a->l.at)) return;
        nuni_w block = a->l.block;
        int64_t to = a->l.at;
        int kept = 0, n = 0;
        uint32_t keep = rnd(4) ? 1 + rnd(3) : 40;
        for (int64_t i = a->l.at; nuni_list_more(block, i) == NUNI_CONS; i++, n++) {
            memcpy(x, nuni_list_words(block, i, W), sizeof x);
            if ((uint64_t)a->v[n] % keep) {
                if (P) nuni_drop(x[0]);
                continue;
            }
            memcpy(nuni_list_words(block, to++, W), x, sizeof x);
            a->v[kept++] = a->v[n];
        }
        slot none = {NUNI_NO_LIST, {0}, 0};
        if (kept + end->n > MOST) end = &none;
        nuni_dup(end->l.block);
        a->l = nuni_list_cut(block, to, end->l);
        memcpy(a->v + kept, end->v, (size_t)end->n * sizeof v);
        a->n = kept + end->n;
        break;
    }
    case 11: { /* a = a without one of its elements */
        what = "without";
        if (a->n == 0) return;
        int64_t i = rnd((uint32_t)a->n);
        a->l = nuni_list_without(a->l, i);
        memmove(a->v + i, a->v + i + 1, (size_t)(--a->n - i) * sizeof v);
        break;
    }
    case 8: {
        what = "get";
        int64_t i = (int64_t)rnd(MOST) - 1;
        if (i < 0 || i >= a->n) return;
        nuni_list at = nuni_list_seek(a->l, i);
        same(nuni_list_words(at.block, at.at, W), a->v[i], what);
        break;
    }
    }
    for (int i = 0; i < LISTS; i++) if (MOST < 100 || &s[i] == a || rnd(20) == 0) check(&s[i], what);
}

static void nuni_program(void) {
    for (P = 0; P < 2; P++) {
        for (int i = 0; i < LISTS; i++) s[i].l = NUNI_NO_LIST;
        for (int i = 0; i < STEPS; i++) step();
        for (int i = 0; i < LISTS; i++) clear(&s[i]);
        printf("%zu left\n", nuni_live_objects());
    }

    /* A long list from each end, of one word and of nine, and its tail alone. */
    nuni_list l = NUNI_NO_LIST;
    nuni_w to = NUNI_EMPTY;
    for (nuni_w i = 0; i < 1000000; i++) {
        l = nuni_list_cons(&i, l, 1, 0);
        nuni_w wide[9] = {[8] = i};
        to = nuni_list_add(to, wide, 9, 0);
    }
    nuni_list r = nuni_list_end(to, NUNI_NO_LIST);
    printf("%ld %ld %ld\n", (long)nuni_list_length(l), (long)nuni_list_item(l.block, nuni_list_seek(l, 999999).at, 0, 1), (long)nuni_list_item(r.block, nuni_list_seek(r, 999999).at, 8, 9));
    nuni_drop(l.block);
    nuni_drop(r.block);

    /* A list a million lists deep in its chain is freed without the C stack. */
    l = NUNI_NO_LIST;
    for (nuni_w i = 0; i < 1000000; i++) {
        nuni_dup(l.block);
        nuni_w held = l.block;
        l = nuni_list_cons(&i, l, 1, 0);
        nuni_drop(held);
    }
    printf("%ld\n", (long)nuni_list_length(l));
    nuni_drop(l.block);
    printf("%zu left\n", nuni_live_objects());
}
