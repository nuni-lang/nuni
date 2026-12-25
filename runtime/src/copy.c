/* Copies of values, for another thread's heap (cores.c) or for all threads (cells.c). */

/* Pointer-like words still to go through: `n` of them, each `step` after the one before. */
typedef struct {
    nuni_w *at;
    size_t n, step;
} nuni_places;

typedef struct {
    nuni_places *items;
    size_t len, cap;
} nuni_trail;

static void nuni_trail_add(nuni_trail *t, nuni_w *at, size_t n, size_t step) {
    if (n == 0) return;
    if (t->len == t->cap) t->items = nuni_grow(t->items, &t->cap, sizeof *t->items);
    t->items[t->len++] = (nuni_places){at, n, step};
}

/* The next word, or NULL. What has none left goes at once, so that a long chain takes no room. */
static nuni_w *nuni_trail_next(nuni_trail *t) {
    if (t->len == 0) return NULL;
    nuni_places *p = &t->items[t->len - 1];
    nuni_w *at = p->at;
    p->at += p->step;
    if (--p->n == 0) t->len--;
    return at;
}

/* Adds the pointer-like words of object `v`. */
static void nuni_trail_into(nuni_trail *t, nuni_w v) {
    nuni_w *f = NUNI_F(v);
    size_t scan = NUNI_H(v)->scan;
    switch (NUNI_H(v)->kind) {
    case NUNI_CON: nuni_trail_add(t, f, scan, 1); break;
    case NUNI_CLOSURE: nuni_trail_add(t, f + 1, scan, 1); break;
    case NUNI_PAP: {
        const uint8_t *pointer = nuni_info_of(f[0])->pointer;
        nuni_trail_add(t, f, 1, 1);
        for (size_t i = 0; i < f[1]; i++)
            if (pointer[i]) nuni_trail_add(t, &f[2 + i], 1, 1);
        break;
    }
    case NUNI_SLICE: nuni_trail_add(t, f + 1, 1, 1); break;
    case NUNI_LIST: {
        nuni_block *b = NUNI_BLOCK(v);
        size_t width = b->h.tag;
        nuni_trail_add(t, &b->next, 1, 1);
        for (size_t k = 0; k < scan; k++) nuni_trail_add(t, &b->at[b->used * width + k], b->end - b->used, width);
        break;
    }
    default: break;
    }
}

/* Takes the count of every object the top-level values reach: from then on no thread writes to
 * them. They are never freed. */
static void nuni_freeze(void) {
    if (nuni_frozen) return;
    nuni_frozen = 1;
    nuni_trail t = {0};
    for (size_t i = 0; i < nuni_globals.len; i++) {
        nuni_trail_into(&t, nuni_globals.items[i].value);
        for (nuni_w *at; (at = nuni_trail_next(&t));) {
            if (*at & 1 || nuni_rc(*at) <= 0) continue;
            NUNI_H(*at)->rc = 0;
            nuni_trail_into(&t, *at);
        }
    }
    free(t.items);
}

/* The copies made of objects held more than once. */
typedef struct {
    struct {
        nuni_w from, to;
    } *items;
    size_t len, cap;
} nuni_copies;

static size_t nuni_copy_at(const nuni_copies *c, nuni_w from) {
    size_t i = (from >> 3) * UINT64_C(0x9E3779B97F4A7C15) >> 32 & (c->cap - 1);
    while (c->items[i].from && c->items[i].from != from) i = (i + 1) & (c->cap - 1);
    return i;
}

static void nuni_copy_add(nuni_copies *c, nuni_w from, nuni_w to) {
    if (2 * (c->len + 1) > c->cap) {
        nuni_copies more = {.len = c->len, .cap = c->cap ? 2 * c->cap : 64};
        more.items = nuni_need(calloc(more.cap, sizeof *more.items));
        for (size_t i = 0; i < c->cap; i++)
            if (c->items[i].from) more.items[nuni_copy_at(&more, c->items[i].from)] = c->items[i];
        free(c->items);
        *c = more;
    }
    size_t i = nuni_copy_at(c, from);
    c->items[i].from = from;
    c->items[i].to = to;
    c->len++;
}

/* A piece of a string no longer than this becomes a string, and does not keep the rest. */
#define NUNI_PIECE 4096

typedef struct {
    nuni_trail trail;
    nuni_copies copies;
    /* Whether the copy is for all threads. */
    int shared;
} nuni_copying;

static nuni_w nuni_copy_obj(const nuni_copying *c, uint8_t kind, uint8_t tag, uint8_t scan, size_t fields) {
    return c->shared ? nuni_shared_obj(kind, tag, scan, fields) : nuni_obj(kind, tag, scan, fields);
}

/* A reference to the copy of pointer-like `from`, which stays its holder's. `*fresh` says whether the
 * copy is new, its pointer-like words still the original's. What has no count is everyone's, and what
 * several threads have needs no copy. */
static nuni_w nuni_copy_one(nuni_copying *c, nuni_w from, int *fresh) {
    *fresh = 0;
    int32_t rc = from & 1 ? 0 : nuni_rc(from);
    if (rc <= 0) {
        nuni_dup(from);
        return from;
    }
    if (rc > 1 && c->copies.len > 0) {
        nuni_w made = c->copies.items[nuni_copy_at(&c->copies, from)].to;
        if (made) {
            nuni_dup(made);
            return made;
        }
    }
    nuni_hdr *h = NUNI_H(from);
    nuni_w to;
    if (h->kind == NUNI_SLICE && nuni_str_len(from) <= NUNI_PIECE) {
        size_t n = (size_t)nuni_str_len(from);
        to = nuni_copy_obj(c, NUNI_STRING, 0, 0, 1 + (n + 7) / 8);
        NUNI_F(to)[0] = n;
        memcpy(NUNI_F(to) + 1, nuni_str_bytes(from), n);
    } else {
        size_t words = NUNI_LARGE(h) ? malloc_usable_size(h) / sizeof(nuni_w) : nuni_page_of(h)->words;
        to = nuni_copy_obj(c, h->kind, h->tag, h->scan, words - 1);
        memcpy(NUNI_F(to), NUNI_F(from), (words - 1) * sizeof(nuni_w));
        *fresh = 1;
    }
    if (rc > 1) nuni_copy_add(&c->copies, from, to);
    return to;
}

/* A copy of `v`, which stays its holder's: in this thread's heap, though `v` may be of another that
 * waits meanwhile, or for all threads. */
static nuni_w nuni_copy(nuni_w v, int shared) {
    nuni_copying c = {.shared = shared};
    nuni_trail_add(&c.trail, &v, 1, 1);
    for (nuni_w *at; (at = nuni_trail_next(&c.trail));) {
        int fresh;
        *at = nuni_copy_one(&c, *at, &fresh);
        if (!fresh) continue;
        if (NUNI_H(*at)->kind != NUNI_SLICE) {
            nuni_trail_into(&c.trail, *at);
            continue;
        }
        /* A piece of a string has the address of its bytes. */
        nuni_w *f = NUNI_F(*at);
        size_t offset = f[2] - (nuni_w)nuni_str_bytes(f[1]);
        f[1] = nuni_copy_one(&c, f[1], &fresh);
        f[2] = (nuni_w)nuni_str_bytes(f[1]) + offset;
    }
    free(c.trail.items);
    free(c.copies.items);
    return v;
}
