/* Reference counting: freeing, closures' captures and the
 * top-level values. */

/* Objects whose count overflowed: they stop counting and are never freed. */
NUNI_OWN size_t nuni_stuck;

static void nuni_stick(nuni_w v) {
    NUNI_H(v)->rc = 0;
    nuni_stuck++;
}

static void nuni_drop_shared(nuni_w v) { nuni_drop(v); }

/* Objects whose last reference is gone, waiting to be freed: a stack the runtime owns, so
 * freeing a long structure takes no C stack. */
NUNI_OWN struct {
    nuni_w *items;
    size_t len, cap;
} nuni_dead;

static void nuni_push_dead(nuni_w v) {
    if (nuni_dead.len == nuni_dead.cap)
        nuni_dead.items = nuni_grow(nuni_dead.items, &nuni_dead.cap, sizeof *nuni_dead.items);
    nuni_dead.items[nuni_dead.len++] = v;
}

/* Drops a reference a freed object held to `v`: the last puts `v` on the dead stack. */
static void nuni_bury(nuni_w v) {
    if (nuni_last(v)) nuni_push_dead(v);
}

/* Buries the `n` words at `w`, the last first, so the first is freed next: a list's heads go
 * before its tail, and the stack stays short. */
static void nuni_bury_words(const nuni_w *w, size_t n) {
    while (n > 0) nuni_bury(w[--n]);
}

/* Frees constructor `v` and buries what only it held but the first of it, which is to be freed next, without going
 * through the stack: 0 if there is none. */
static inline nuni_w nuni_end_con(nuni_w v) {
    nuni_w *f = NUNI_F(v), next = 0;
    for (size_t i = NUNI_H(v)->scan; i > 0; i--) {
        nuni_w w = f[i - 1];
        if (!nuni_last(w)) continue;
        if (next) nuni_push_dead(next);
        next = w;
    }
    nuni_free(NUNI_H(v));
    return next;
}

/* Frees list block `v` the same way. Its elements go one at a time, the block waiting on the stack while what one
 * that died held is freed: a list of a million objects takes one place there. Its count, done with, is how many
 * words of element `used` have been dropped. */
static inline nuni_w nuni_end_list(nuni_w v) {
    nuni_block *b = NUNI_BLOCK(v);
    size_t width = b->h.tag, scan = b->h.scan;
    if (scan) {
        size_t k = (size_t)b->h.rc;
        for (int64_t i = b->used; i < b->end; i++, k = 0) {
            const nuni_w *item = &b->at[(size_t)i * width];
            while (k < scan) {
                nuni_w w = item[k++];
                if (!nuni_last(w)) continue;
                size_t below = nuni_dead.len;
                /* Flat strings hold nothing, and most objects nothing that dies with them. */
                if (NUNI_H(w)->kind == NUNI_STRING) nuni_free(NUNI_H(w));
                else if (NUNI_H(w)->kind != NUNI_CON || (w = nuni_end_con(w))) {
                    b->used = i;
                    b->h.rc = (int32_t)k;
                    /* Beneath what the element left there, which would else stay until the list is done. */
                    nuni_push_dead(v);
                    nuni_dead.items[nuni_dead.len - 1] = nuni_dead.items[below];
                    nuni_dead.items[below] = v;
                    return w;
                }
            }
        }
    }
    nuni_w next = b->next;
    nuni_free(&b->h);
    return nuni_last(next) ? next : 0;
}

/* Frees `v`, whose last reference is gone, and what only it held. */
static void nuni_release(nuni_w v) {
    for (;;) {
        uint8_t kind = NUNI_H(v)->kind;
        if (kind == NUNI_CON) {
            v = nuni_end_con(v);
        } else if (kind == NUNI_LIST) {
            v = nuni_end_list(v);
        } else {
            nuni_w *f = NUNI_F(v);
            if (kind == NUNI_CLOSURE) {
                nuni_bury_words(f + 1, NUNI_H(v)->scan);
            } else if (kind == NUNI_PAP) {
                const uint8_t *pointer = nuni_info_of(f[0])->pointer;
                for (size_t i = f[1]; i > 0; i--)
                    if (pointer[i - 1]) nuni_bury(f[1 + i]);
                nuni_bury(f[0]);
            } else if (kind == NUNI_SLICE) {
                nuni_bury(f[1]);
            }
            nuni_free(NUNI_H(v));
            v = 0;
        }
        if (v) continue;
        if (nuni_dead.len == 0) return;
        v = nuni_dead.items[--nuni_dead.len];
    }
}

/* A closure's code taking its captures out of `self`, which it consumes: each pointer-like
 * capture, already loaded, gets a reference of its own, then `self` is dropped. If no one else holds
 * `self`, they have its references. */
static void nuni_take_captures(nuni_w self) {
    if (nuni_unique(self)) {
        nuni_free(NUNI_H(self));
        return;
    }
    for (size_t i = 0; i < NUNI_H(self)->scan; i++) nuni_dup(NUNI_F(self)[1 + i]);
    nuni_drop(self);
}

/* Top-level values are made immortal once initialized: uncounted (`rc == 0`), so reading one
 * costs no count. Each keeps the count it had, for nuni_release_globals. `rest` is how many more
 * objects of the same value come before it in the list. */
static struct {
    struct {
        nuni_w value;
        int32_t rc;
        uint32_t rest;
    } *items;
    size_t len, cap;
} nuni_globals;

/* The objects of one value of several words. They may be the same, or one may be in another, so
 * the counts of all are kept before any is uncounted. */
static void nuni_immortal_all(const nuni_w *all, size_t n) {
    uint32_t kept = 0;
    for (size_t i = 0; i < n; i++) {
        nuni_w v = all[i];
        if (v & 1 || nuni_rc(v) == 0) continue;
        if (nuni_globals.len == nuni_globals.cap)
            nuni_globals.items = nuni_grow(nuni_globals.items, &nuni_globals.cap, sizeof *nuni_globals.items);
        nuni_globals.items[nuni_globals.len].value = v;
        nuni_globals.items[nuni_globals.len].rc = NUNI_H(v)->rc;
        nuni_globals.items[nuni_globals.len++].rest = kept++;
    }
    for (uint32_t i = 1; i <= kept; i++) NUNI_H(nuni_globals.items[nuni_globals.len - i].value)->rc = 0;
}

static nuni_w nuni_immortal(nuni_w v) {
    nuni_immortal_all(&v, 1);
    return v;
}

/* The top-level values counted again and dropped, the latest first: a later value may hold
 * an earlier one uncounted, never the reverse, and the earlier one is still uncounted when
 * the later one's drop reaches it. The objects of one value may hold each other counted, so all
 * of them are counted again before the first is dropped. Check builds release them at exit, so a
 * finished program leaves an empty heap. */
static void nuni_release_globals(void) {
    while (nuni_globals.len > 0) {
        size_t n = (size_t)nuni_globals.items[nuni_globals.len - 1].rest + 1;
        nuni_globals.len -= n;
        for (size_t i = 0; i < n; i++)
            NUNI_H(nuni_globals.items[nuni_globals.len + i].value)->rc = nuni_globals.items[nuni_globals.len + i].rc;
        for (size_t i = 0; i < n; i++) nuni_drop(nuni_globals.items[nuni_globals.len + i].value);
    }
    free(nuni_globals.items);
    nuni_globals.items = NULL;
    nuni_globals.cap = 0;
}
