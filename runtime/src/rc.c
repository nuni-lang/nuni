/* Reference counting (language.md, Low IR and Perceus): freeing, closures' captures and the
 * top-level values. */

/* Objects whose count overflowed: they stop counting and are never freed. */
ELMX_OWN size_t elmx_stuck;

static void elmx_stick(elmx_w v) {
    ELMX_H(v)->rc = 0;
    elmx_stuck++;
}

static void elmx_drop_shared(elmx_w v) { elmx_drop(v); }

/* Objects whose last reference is gone, waiting to be freed: a stack the runtime owns, so
 * freeing a long structure takes no C stack. */
ELMX_OWN struct {
    elmx_w *items;
    size_t len, cap;
} elmx_dead;

static void elmx_push_dead(elmx_w v) {
    if (elmx_dead.len == elmx_dead.cap)
        elmx_dead.items = elmx_grow(elmx_dead.items, &elmx_dead.cap, sizeof *elmx_dead.items);
    elmx_dead.items[elmx_dead.len++] = v;
}

/* Drops a reference a freed object held to `v`: the last puts `v` on the dead stack. */
static void elmx_bury(elmx_w v) {
    if (elmx_last(v)) elmx_push_dead(v);
}

/* Buries the `n` words at `w`, the last first, so the first is freed next: a list's heads go
 * before its tail, and the stack stays short. */
static void elmx_bury_words(const elmx_w *w, size_t n) {
    while (n > 0) elmx_bury(w[--n]);
}

/* Frees `v`, whose last reference is gone, and what only it held. */
static void elmx_release(elmx_w v) {
    for (;;) {
        elmx_w *f = ELMX_F(v);
        switch (ELMX_H(v)->kind) {
        case ELMX_CON: {
            /* The first field to die is freed next, without going through the stack: a list
             * is freed in a loop. */
            elmx_w next = 0;
            for (size_t i = ELMX_H(v)->scan; i > 0; i--) {
                elmx_w w = f[i - 1];
                if (!elmx_last(w)) continue;
                if (next) elmx_push_dead(next);
                next = w;
            }
            elmx_free(ELMX_H(v));
            if (!next) goto pop;
            v = next;
            continue;
        }
        case ELMX_CLOSURE:
            elmx_bury_words(f + 1, ELMX_H(v)->scan);
            break;
        case ELMX_PAP: {
            const uint8_t *pointer = elmx_info_of(f[0])->pointer;
            for (size_t i = f[1]; i > 0; i--)
                if (pointer[i - 1]) elmx_bury(f[1 + i]);
            elmx_bury(f[0]);
            break;
        }
        case ELMX_SLICE:
            elmx_bury(f[1]);
            break;
        case ELMX_STRING:
            break;
        case ELMX_LIST: {
            /* Its elements go one at a time, the block waiting on the stack while one that died
             * is freed: a list of a million objects takes one place there. Its count, done
             * with, is how many words of element `used` have been dropped. */
            elmx_block *b = ELMX_BLOCK(v);
            elmx_w dead = 0;
            if (b->h.scan) {
                while (!dead && b->used < b->end) {
                    elmx_w w = b->at[(size_t)b->used * b->h.tag + (size_t)b->h.rc];
                    if (++b->h.rc == b->h.scan) b->h.rc = 0, b->used++;
                    if (!elmx_last(w)) continue;
                    /* Flat strings have no children. Free them here without
                     * pushing the list and popping it again for each field. */
                    if (ELMX_H(w)->kind == ELMX_STRING) elmx_free(ELMX_H(w));
                    else dead = w;
                }
            }
            if (dead) {
                elmx_push_dead(v);
                v = dead;
                continue;
            }
            elmx_w next = b->next;
            elmx_free(&b->h);
            if (!elmx_last(next)) goto pop;
            v = next;
            continue;
        }
        }
        elmx_free(ELMX_H(v));
    pop:
        if (elmx_dead.len == 0) return;
        v = elmx_dead.items[--elmx_dead.len];
    }
}

/* A closure's code taking its captures out of `self`, which it consumes: each pointer-like
 * capture, already loaded, gets a reference of its own, then `self` is dropped. */
static void elmx_take_captures(elmx_w self) {
    for (size_t i = 0; i < ELMX_H(self)->scan; i++) elmx_dup(ELMX_F(self)[1 + i]);
    elmx_drop(self);
}

/* Top-level values are made immortal once initialized: uncounted (`rc == 0`), so reading one
 * costs no count. Each keeps the count it had, for elmx_release_globals. */
static struct {
    struct {
        elmx_w value;
        int32_t rc;
    } *items;
    size_t len, cap;
} elmx_globals;

static elmx_w elmx_immortal(elmx_w v) {
    if (v & 1 || elmx_rc(v) == 0) return v;
    if (elmx_globals.len == elmx_globals.cap)
        elmx_globals.items = elmx_grow(elmx_globals.items, &elmx_globals.cap, sizeof *elmx_globals.items);
    elmx_globals.items[elmx_globals.len].value = v;
    elmx_globals.items[elmx_globals.len++].rc = ELMX_H(v)->rc;
    ELMX_H(v)->rc = 0;
    return v;
}

/* The top-level values counted again and dropped, the latest first: a later value may hold
 * an earlier one uncounted, never the reverse, and the earlier one is still uncounted when
 * the later one's drop reaches it. Check builds release them at exit, so a finished program
 * leaves an empty heap. */
static void elmx_release_globals(void) {
    while (elmx_globals.len > 0) {
        elmx_globals.len--;
        elmx_w v = elmx_globals.items[elmx_globals.len].value;
        ELMX_H(v)->rc = elmx_globals.items[elmx_globals.len].rc;
        elmx_drop(v);
    }
    free(elmx_globals.items);
    elmx_globals.items = NULL;
    elmx_globals.cap = 0;
}
