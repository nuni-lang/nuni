/* Copies of values, for another thread's heap (cores.c) or for all threads (cells.c). */

/* Pointer-like words still to go through: `n` of them, each `step` after the one before. */
typedef struct {
    elmx_w *at;
    size_t n, step;
} elmx_places;

typedef struct {
    elmx_places *items;
    size_t len, cap;
} elmx_trail;

static void elmx_trail_add(elmx_trail *t, elmx_w *at, size_t n, size_t step) {
    if (n == 0) return;
    if (t->len == t->cap) t->items = elmx_grow(t->items, &t->cap, sizeof *t->items);
    t->items[t->len++] = (elmx_places){at, n, step};
}

/* The next word, or NULL. What has none left goes at once, so that a long chain takes no room. */
static elmx_w *elmx_trail_next(elmx_trail *t) {
    if (t->len == 0) return NULL;
    elmx_places *p = &t->items[t->len - 1];
    elmx_w *at = p->at;
    p->at += p->step;
    if (--p->n == 0) t->len--;
    return at;
}

/* Adds the pointer-like words of object `v`. */
static void elmx_trail_into(elmx_trail *t, elmx_w v) {
    elmx_w *f = ELMX_F(v);
    size_t scan = ELMX_H(v)->scan;
    switch (ELMX_H(v)->kind) {
    case ELMX_CON: elmx_trail_add(t, f, scan, 1); break;
    case ELMX_CLOSURE: elmx_trail_add(t, f + 1, scan, 1); break;
    case ELMX_PAP: {
        const uint8_t *pointer = elmx_info_of(f[0])->pointer;
        elmx_trail_add(t, f, 1, 1);
        for (size_t i = 0; i < f[1]; i++)
            if (pointer[i]) elmx_trail_add(t, &f[2 + i], 1, 1);
        break;
    }
    case ELMX_SLICE: elmx_trail_add(t, f + 1, 1, 1); break;
    case ELMX_LIST: {
        elmx_block *b = ELMX_BLOCK(v);
        size_t width = b->h.tag;
        elmx_trail_add(t, &b->next, 1, 1);
        for (size_t k = 0; k < scan; k++) elmx_trail_add(t, &b->at[b->used * width + k], b->end - b->used, width);
        break;
    }
    default: break;
    }
}

/* Takes the count of every object the top-level values reach: from then on no thread writes to
 * them. They are never freed. */
static void elmx_freeze(void) {
    if (elmx_frozen) return;
    elmx_frozen = 1;
    elmx_trail t = {0};
    for (size_t i = 0; i < elmx_globals.len; i++) {
        elmx_trail_into(&t, elmx_globals.items[i].value);
        for (elmx_w *at; (at = elmx_trail_next(&t));) {
            if (*at & 1 || elmx_rc(*at) <= 0) continue;
            ELMX_H(*at)->rc = 0;
            elmx_trail_into(&t, *at);
        }
    }
    free(t.items);
}

/* The copies made of objects held more than once. */
typedef struct {
    struct {
        elmx_w from, to;
    } *items;
    size_t len, cap;
} elmx_copies;

static size_t elmx_copy_at(const elmx_copies *c, elmx_w from) {
    size_t i = (from >> 3) * UINT64_C(0x9E3779B97F4A7C15) >> 32 & (c->cap - 1);
    while (c->items[i].from && c->items[i].from != from) i = (i + 1) & (c->cap - 1);
    return i;
}

static void elmx_copy_add(elmx_copies *c, elmx_w from, elmx_w to) {
    if (2 * (c->len + 1) > c->cap) {
        elmx_copies more = {.len = c->len, .cap = c->cap ? 2 * c->cap : 64};
        more.items = elmx_need(calloc(more.cap, sizeof *more.items));
        for (size_t i = 0; i < c->cap; i++)
            if (c->items[i].from) more.items[elmx_copy_at(&more, c->items[i].from)] = c->items[i];
        free(c->items);
        *c = more;
    }
    size_t i = elmx_copy_at(c, from);
    c->items[i].from = from;
    c->items[i].to = to;
    c->len++;
}

/* A piece of a string no longer than this becomes a string, and does not keep the rest. */
#define ELMX_PIECE 4096

typedef struct {
    elmx_trail trail;
    elmx_copies copies;
    /* Whether the copy is for all threads. */
    int shared;
} elmx_copying;

static elmx_w elmx_copy_obj(const elmx_copying *c, uint8_t kind, uint8_t tag, uint8_t scan, size_t fields) {
    return c->shared ? elmx_shared_obj(kind, tag, scan, fields) : elmx_obj(kind, tag, scan, fields);
}

/* A reference to the copy of pointer-like `from`, which stays its holder's. `*fresh` says whether the
 * copy is new, its pointer-like words still the original's. What has no count is everyone's, and what
 * several threads have needs no copy. */
static elmx_w elmx_copy_one(elmx_copying *c, elmx_w from, int *fresh) {
    *fresh = 0;
    int32_t rc = from & 1 ? 0 : elmx_rc(from);
    if (rc <= 0) {
        elmx_dup(from);
        return from;
    }
    if (rc > 1 && c->copies.len > 0) {
        elmx_w made = c->copies.items[elmx_copy_at(&c->copies, from)].to;
        if (made) {
            elmx_dup(made);
            return made;
        }
    }
    elmx_hdr *h = ELMX_H(from);
    elmx_w to;
    if (h->kind == ELMX_SLICE && elmx_str_len(from) <= ELMX_PIECE) {
        size_t n = (size_t)elmx_str_len(from);
        to = elmx_copy_obj(c, ELMX_STRING, 0, 0, 1 + (n + 7) / 8);
        ELMX_F(to)[0] = n;
        memcpy(ELMX_F(to) + 1, elmx_str_bytes(from), n);
    } else {
        size_t words = ELMX_LARGE(h) ? malloc_usable_size(h) / sizeof(elmx_w) : elmx_page_of(h)->words;
        to = elmx_copy_obj(c, h->kind, h->tag, h->scan, words - 1);
        memcpy(ELMX_F(to), ELMX_F(from), (words - 1) * sizeof(elmx_w));
        *fresh = 1;
    }
    if (rc > 1) elmx_copy_add(&c->copies, from, to);
    return to;
}

/* A copy of `v`, which stays its holder's: in this thread's heap, though `v` may be of another that
 * waits meanwhile, or for all threads. */
static elmx_w elmx_copy(elmx_w v, int shared) {
    elmx_copying c = {.shared = shared};
    elmx_trail_add(&c.trail, &v, 1, 1);
    for (elmx_w *at; (at = elmx_trail_next(&c.trail));) {
        int fresh;
        *at = elmx_copy_one(&c, *at, &fresh);
        if (!fresh) continue;
        if (ELMX_H(*at)->kind != ELMX_SLICE) {
            elmx_trail_into(&c.trail, *at);
            continue;
        }
        /* A piece of a string has the address of its bytes. */
        elmx_w *f = ELMX_F(*at);
        size_t offset = f[2] - (elmx_w)elmx_str_bytes(f[1]);
        f[1] = elmx_copy_one(&c, f[1], &fresh);
        f[2] = (elmx_w)elmx_str_bytes(f[1]) + offset;
    }
    free(c.trail.items);
    free(c.copies.items);
    return v;
}
