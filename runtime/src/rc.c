/* Reference counting (language.md, Low IR and Perceus): freeing, closures' captures and the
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

/* Frees `v`, whose last reference is gone, and what only it held. */
static void nuni_release(nuni_w v) {
    for (;;) {
        nuni_w *f = NUNI_F(v);
        switch (NUNI_H(v)->kind) {
        case NUNI_CON: {
            /* The first field to die is freed next, without going through the stack: a list
             * is freed in a loop. */
            nuni_w next = 0;
            for (size_t i = NUNI_H(v)->scan; i > 0; i--) {
                nuni_w w = f[i - 1];
                if (!nuni_last(w)) continue;
                if (next) nuni_push_dead(next);
                next = w;
            }
            nuni_free(NUNI_H(v));
            if (!next) goto pop;
            v = next;
            continue;
        }
        case NUNI_CLOSURE:
            nuni_bury_words(f + 1, NUNI_H(v)->scan);
            break;
        case NUNI_PAP: {
            const uint8_t *pointer = nuni_info_of(f[0])->pointer;
            for (size_t i = f[1]; i > 0; i--)
                if (pointer[i - 1]) nuni_bury(f[1 + i]);
            nuni_bury(f[0]);
            break;
        }
        case NUNI_SLICE:
            nuni_bury(f[1]);
            break;
        case NUNI_STRING:
            break;
        case NUNI_LIST: {
            /* Its elements go one at a time, the block waiting on the stack while one that died
             * is freed: a list of a million objects takes one place there. Its count, done
             * with, is how many words of element `used` have been dropped. */
            nuni_block *b = NUNI_BLOCK(v);
            nuni_w dead = 0;
            if (b->h.scan) {
                while (!dead && b->used < b->end) {
                    nuni_w w = b->at[(size_t)b->used * b->h.tag + (size_t)b->h.rc];
                    if (++b->h.rc == b->h.scan) b->h.rc = 0, b->used++;
                    if (!nuni_last(w)) continue;
                    /* Flat strings have no children. Free them here without
                     * pushing the list and popping it again for each field. */
                    if (NUNI_H(w)->kind == NUNI_STRING) nuni_free(NUNI_H(w));
                    else dead = w;
                }
            }
            if (dead) {
                nuni_push_dead(v);
                v = dead;
                continue;
            }
            nuni_w next = b->next;
            nuni_free(&b->h);
            if (!nuni_last(next)) goto pop;
            v = next;
            continue;
        }
        }
        nuni_free(NUNI_H(v));
    pop:
        if (nuni_dead.len == 0) return;
        v = nuni_dead.items[--nuni_dead.len];
    }
}

/* A closure's code taking its captures out of `self`, which it consumes: each pointer-like
 * capture, already loaded, gets a reference of its own, then `self` is dropped. */
static void nuni_take_captures(nuni_w self) {
    for (size_t i = 0; i < NUNI_H(self)->scan; i++) nuni_dup(NUNI_F(self)[1 + i]);
    nuni_drop(self);
}

/* Top-level values are made immortal once initialized: uncounted (`rc == 0`), so reading one
 * costs no count. Each keeps the count it had, for nuni_release_globals. */
static struct {
    struct {
        nuni_w value;
        int32_t rc;
    } *items;
    size_t len, cap;
} nuni_globals;

static nuni_w nuni_immortal(nuni_w v) {
    if (v & 1 || nuni_rc(v) == 0) return v;
    if (nuni_globals.len == nuni_globals.cap)
        nuni_globals.items = nuni_grow(nuni_globals.items, &nuni_globals.cap, sizeof *nuni_globals.items);
    nuni_globals.items[nuni_globals.len].value = v;
    nuni_globals.items[nuni_globals.len++].rc = NUNI_H(v)->rc;
    NUNI_H(v)->rc = 0;
    return v;
}

/* The top-level values counted again and dropped, the latest first: a later value may hold
 * an earlier one uncounted, never the reverse, and the earlier one is still uncounted when
 * the later one's drop reaches it. Check builds release them at exit, so a finished program
 * leaves an empty heap. */
static void nuni_release_globals(void) {
    while (nuni_globals.len > 0) {
        nuni_globals.len--;
        nuni_w v = nuni_globals.items[nuni_globals.len].value;
        NUNI_H(v)->rc = nuni_globals.items[nuni_globals.len].rc;
        nuni_drop(v);
    }
    free(nuni_globals.items);
    nuni_globals.items = NULL;
    nuni_globals.cap = 0;
}
