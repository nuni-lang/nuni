/* Lists (docs/list.md): a block of elements and a position in it.
 *
 * A list is two words, a block and the position of its first element. `[]` is ELMX_EMPTY and 0,
 * and a list that is not empty has an element at its position, so the block alone says which it
 * is. Its elements are the block's from the position to `end`, then those of the list the block
 * goes on with.
 *
 * An element is `tag` words, side by side, the first `scan` of them pointer-like. One count
 * covers the block: it owns its elements from `used` to `end`, and those before a list's
 * position may be another's, so only a sole holder drops them. Room before `used` takes a new
 * first element, whoever else holds the block: nothing there is any list's. But not an element
 * with pointers, unless the holder is alone: one that holds the same list, as `Node xs :: xs`
 * does, would be held by its own block, which would then never be freed. Room after `end` is for
 * a sole holder alone, as another list would grow with it. */

#define ELMX_NO_LIST ((elmx_list){ELMX_EMPTY, 0})

/* The elements a block has room for at first: for a list built from nothing, and for one put
 * before a list others hold. */
#define ELMX_FIRST_ROOM 4
#define ELMX_AHEAD_ROOM 1

/* The most words of a list others hold that are copied after new elements, rather than gone on
 * with: the new list is then one block, for less than the next hop would cost. Never pointers,
 * which would each be counted. */
#define ELMX_SHORT 8

static inline int elmx_list_empty(elmx_list l) { return l.block & 1; }

/* The words of element `i` of block `v`. */
static inline elmx_w *elmx_list_words(elmx_w v, int64_t i, size_t width) {
    return ELMX_BLOCK(v)->at + (size_t)i * width;
}

/* Word `slot` of element `i` of block `v`. */
static inline elmx_w elmx_list_item(elmx_w v, int64_t i, size_t slot, size_t width) {
    return elmx_list_words(v, i, width)[slot];
}

/* The fields of a static block of `n` elements that goes on with constant list `next`, as words. */
#define ELMX_STATIC_LIST(width, scan, n, next) \
    ELMX_STATIC_HDR(ELMX_LIST, width, scan), (elmx_w)(n) << 32, (elmx_w)(n), next

/* A block with room for `cap` elements, none in use: `used` and `end` are both `at`. */
static elmx_w elmx_list_block(size_t cap, size_t at, uint8_t width, uint8_t scan) {
    if (cap > UINT32_MAX) elmx_out_of_memory();
    elmx_w v = elmx_obj(ELMX_LIST, width, scan, ELMX_BLOCK_FIELDS + cap * width);
    elmx_block *b = ELMX_BLOCK(v);
    b->used = b->end = (uint32_t)at;
    b->cap = (uint32_t)cap;
    b->next = ELMX_EMPTY;
    b->next_at = 0;
    return v;
}

static inline void elmx_list_dup_words(const elmx_w *w, size_t scan) {
    for (size_t i = 0; i < scan; i++) elmx_dup(w[i]);
}

/* Drops the elements of `b`, which has one holder, from `used` to `at`: no list has them. */
static inline void elmx_list_trim(elmx_block *b, int64_t at) {
    for (size_t i = b->used; i < (size_t)at; i++)
        for (size_t k = 0; k < b->h.scan; k++) elmx_drop(b->at[i * b->h.tag + k]);
    b->used = (uint32_t)at;
}

/* The list after element `at` of block `v`, borrowed from it: its block and its position. */
static inline elmx_w elmx_list_next(elmx_w v, int64_t at) {
    const elmx_block *b = ELMX_BLOCK(v);
    return at + 1 < b->end ? v : b->next;
}

static inline int64_t elmx_list_after(elmx_w v, int64_t at) {
    const elmx_block *b = ELMX_BLOCK(v);
    return at + 1 < b->end ? at + 1 : b->next_at;
}

static inline elmx_list elmx_list_rest(elmx_list l) {
    return (elmx_list){elmx_list_next(l.block, l.at), elmx_list_after(l.block, l.at)};
}

/* The one holder of `v` goes past element `at`, whose words were moved out or dropped: its hold
 * is now one on what follows. */
static inline void elmx_list_pass(elmx_w v, int64_t at) {
    elmx_block *b = ELMX_BLOCK(v);
    if (__builtin_expect(b->used != at, 0)) elmx_list_trim(b, at);
    b->used = (uint32_t)at + 1;
    if (b->used == b->end) elmx_free(&b->h);
}

/* Takes `l` apart, consuming it: its first element's words go to `out`, and are the caller's; so
 * is the rest. */
static inline elmx_list elmx_list_take(elmx_list l, elmx_w *out, size_t width, size_t scan) {
    elmx_list rest = elmx_list_rest(l);
    memcpy(out, elmx_list_words(l.block, l.at, width), width * sizeof *out);
    if (__builtin_expect(elmx_unique(l.block), 1)) {
        elmx_list_pass(l.block, l.at);
    } else {
        elmx_list_dup_words(out, scan);
        elmx_dup(rest.block);
        elmx_unshare(l.block);
    }
    return rest;
}

/* `l`, consumed, with room for `n` elements before it: the position is still its own. */
static __attribute__((noinline)) elmx_list elmx_list_room(elmx_list l, size_t n, uint8_t width, uint8_t scan) {
    if (elmx_list_empty(l)) {
        /* A list of several elements is written out: it has as much room as it needs. */
        size_t cap = n > 1 ? n : ELMX_FIRST_ROOM;
        return (elmx_list){elmx_list_block(cap, cap, width, scan), (int64_t)cap};
    }
    elmx_block *b = ELMX_BLOCK(l.block);
    if (!elmx_unique(l.block)) {
        size_t rest = b->end - (size_t)l.at;
        if (scan == 0 && b->next == ELMX_EMPTY && rest * width <= ELMX_SHORT) {
            elmx_w v = elmx_list_block(n + rest, n, width, scan);
            elmx_block *c = ELMX_BLOCK(v);
            const elmx_w *from = elmx_list_words(l.block, l.at, width);
            c->end = c->cap;
            for (size_t i = 0; i < rest * width; i++) c->at[n * width + i] = from[i];
            elmx_drop(l.block);
            return (elmx_list){v, (int64_t)n};
        }
        size_t cap = n > 1 ? n : ELMX_AHEAD_ROOM;
        elmx_w v = elmx_list_block(cap, cap, width, scan);
        ELMX_BLOCK(v)->next = l.block;
        ELMX_BLOCK(v)->next_at = (uint32_t)l.at;
        return (elmx_list){v, (int64_t)cap};
    }
    elmx_list_trim(b, l.at);
    if ((size_t)l.at >= n) return l;
    size_t len = b->end - (size_t)l.at, cap = 2 * len + n;
    if (cap < ELMX_FIRST_ROOM) cap = ELMX_FIRST_ROOM;
    elmx_w v = elmx_list_block(cap, cap, width, scan);
    elmx_block *c = ELMX_BLOCK(v);
    c->used = (uint32_t)(cap - len);
    c->next = b->next;
    c->next_at = b->next_at;
    memcpy(elmx_list_words(v, c->used, width), elmx_list_words(l.block, l.at, width), len * width * sizeof(elmx_w));
    elmx_free(&b->h);
    return (elmx_list){v, (int64_t)(cap - len)};
}

/* `l`, consumed, after `n` elements whose words the caller then writes: from the new position on. */
static inline elmx_list elmx_list_front(elmx_list l, size_t n, uint8_t width, uint8_t scan) {
    /* An uncounted block is a top-level value's, which would keep the elements for good; a negative
     * count is of a block other threads read. */
    if (elmx_list_empty(l) || ELMX_BLOCK(l.block)->used != l.at || (size_t)l.at < n ||
        (scan ? elmx_rc(l.block) != 1 : elmx_rc(l.block) <= 0))
        l = elmx_list_room(l, n, width, scan);
    l.at -= (int64_t)n;
    ELMX_BLOCK(l.block)->used = (uint32_t)l.at;
    return l;
}

/* `x :: l`, both consumed. */
static inline elmx_list elmx_list_cons(const elmx_w *x, elmx_list l, uint8_t width, uint8_t scan) {
    l = elmx_list_front(l, 1, width, scan);
    memcpy(elmx_list_words(l.block, l.at, width), x, width * sizeof *x);
    return l;
}

/* A list being built from its front is its one block, or ELMX_EMPTY before its first element, and
 * has one holder. */

/* Room for one more element at the end of `v`, a list being built: `v`, or what it moved to. */
static __attribute__((noinline)) elmx_w elmx_list_widen(elmx_w v, uint8_t width, uint8_t scan) {
    if (v == ELMX_EMPTY) return elmx_list_block(ELMX_FIRST_ROOM, 0, width, scan);
    elmx_block *b = ELMX_BLOCK(v);
    size_t cap = 2 * (size_t)b->cap;
    if (cap > UINT32_MAX) elmx_out_of_memory();
    if (ELMX_LARGE(&b->h)) {
        v = elmx_resize_buffer(v, sizeof(elmx_block) + cap * width * sizeof(elmx_w));
        ELMX_BLOCK(v)->cap = (uint32_t)cap;
        return v;
    }
    elmx_w w = elmx_list_block(cap, 0, width, scan);
    elmx_block *c = ELMX_BLOCK(w);
    c->used = b->used;
    c->end = b->end;
    memcpy(c->at + b->used * (size_t)width, b->at + b->used * (size_t)width,
           (b->end - b->used) * (size_t)width * sizeof(elmx_w));
    elmx_free(&b->h);
    return w;
}

/* `v`, being built, with one more element, whose words the caller then writes at `*at`. */
static inline elmx_w elmx_list_back(elmx_w v, elmx_w **at, uint8_t width, uint8_t scan) {
    if (__builtin_expect(v == ELMX_EMPTY || ELMX_BLOCK(v)->end == ELMX_BLOCK(v)->cap, 0))
        v = elmx_list_widen(v, width, scan);
    *at = elmx_list_words(v, ELMX_BLOCK(v)->end++, width);
    return v;
}

/* `v`, being built, with `x`, consumed, at its end. */
static inline elmx_w elmx_list_add(elmx_w v, const elmx_w *x, uint8_t width, uint8_t scan) {
    elmx_w *at;
    v = elmx_list_back(v, &at, width, scan);
    memcpy(at, x, width * sizeof *x);
    return v;
}

/* The list `v` was being built into, going on with `l`, consumed. */
static inline elmx_list elmx_list_end(elmx_w v, elmx_list l) {
    if (v == ELMX_EMPTY) return l;
    ELMX_BLOCK(v)->next = l.block;
    ELMX_BLOCK(v)->next_at = (uint32_t)l.at;
    return (elmx_list){v, 0};
}

/* A list written in place (Low's `lend`, `more`, `out`, `put` and `cut`): one block with one
 * holder, whose elements are moved out one by one and others, never more, written from the first
 * on. `lend` says whether list `v` at `at` can be. */
static inline int64_t elmx_list_lend(elmx_w v, int64_t at) {
    if (!elmx_sole(v) || ELMX_BLOCK(v)->next != ELMX_EMPTY) return 0;
    elmx_list_trim(ELMX_BLOCK(v), at);
    return 1;
}

static inline int64_t elmx_list_more(elmx_w v, int64_t at) {
    return __builtin_expect(at < ELMX_BLOCK(v)->end, 1) ? ELMX_CONS : ELMX_NIL;
}

/* `v`, which holds few of the elements it has room for, as a block of their size. */
static __attribute__((noinline)) elmx_w elmx_list_shrink(elmx_w v) {
    elmx_block *b = ELMX_BLOCK(v);
    size_t len = b->end - b->used, width = b->h.tag;
    elmx_w w = elmx_list_block(len, 0, b->h.tag, b->h.scan);
    elmx_block *c = ELMX_BLOCK(w);
    c->end = (uint32_t)len;
    c->next = b->next;
    c->next_at = b->next_at;
    memcpy(c->at, elmx_list_words(v, b->used, width), len * width * sizeof(elmx_w));
    elmx_free(&b->h);
    return w;
}

/* `v`, whose elements from `to` on were moved out, ends there and goes on with `l`, consumed. */
static inline elmx_list elmx_list_cut(elmx_w v, int64_t to, elmx_list l) {
    elmx_block *b = ELMX_BLOCK(v);
    if (b->used == to) {
        elmx_free(&b->h);
        return l;
    }
    b->end = (uint32_t)to;
    b->next = l.block;
    b->next_at = (uint32_t)l.at;
    /* A list filtered to little does not keep the memory of what it was. */
    size_t len = b->end - b->used;
    if (len <= b->cap / 4 && (b->cap - len) * b->h.tag > 2 * ELMX_SHORT) v = elmx_list_shrink(v);
    return (elmx_list){v, ELMX_BLOCK(v)->used};
}

static __attribute__((noinline)) int64_t elmx_list_far_length(elmx_list l) {
    int64_t n = 0;
    while (!elmx_list_empty(l)) {
        const elmx_block *b = ELMX_BLOCK(l.block);
        n += b->end - l.at;
        l = (elmx_list){b->next, b->next_at};
    }
    return n;
}

static inline int64_t elmx_list_length(elmx_list l) {
    if (elmx_list_empty(l)) return 0;
    const elmx_block *b = ELMX_BLOCK(l.block);
    if (__builtin_expect(b->next == ELMX_EMPTY, 1)) return b->end - l.at;
    return elmx_list_far_length(l);
}

/* Where element `i` of `l`, one it has, is: a block, borrowed from `l`, and its position there. */
static __attribute__((noinline)) elmx_list elmx_list_far(elmx_list l, int64_t i) {
    for (;;) {
        const elmx_block *b = ELMX_BLOCK(l.block);
        if (l.at + i < b->end) return (elmx_list){l.block, l.at + i};
        i -= b->end - l.at;
        l = (elmx_list){b->next, b->next_at};
    }
}

static inline elmx_list elmx_list_seek(elmx_list l, int64_t i) {
    if (__builtin_expect(l.at + i < ELMX_BLOCK(l.block)->end, 1)) return (elmx_list){l.block, l.at + i};
    return elmx_list_far(l, i);
}

/* A copy of `l`, consumed and not empty, in one block, with room for `more` elements, and as many
 * again, after it. */
static __attribute__((noinline)) elmx_list elmx_list_copy(elmx_list l, size_t more, uint8_t width, uint8_t scan) {
    size_t n = (size_t)elmx_list_length(l);
    elmx_w v = elmx_list_block(more ? 2 * n + more : n, 0, width, scan);
    elmx_block *c = ELMX_BLOCK(v);
    for (elmx_list at = l; !elmx_list_empty(at);) {
        const elmx_block *from = ELMX_BLOCK(at.block);
        size_t len = from->end - (size_t)at.at;
        const elmx_w *words = from->at + (size_t)at.at * width;
        memcpy(c->at + (size_t)c->end * width, words, len * width * sizeof *words);
        if (scan)
            for (size_t i = 0; i < len; i++) elmx_list_dup_words(words + i * width, scan);
        c->end += (uint32_t)len;
        at = (elmx_list){from->next, from->next_at};
    }
    elmx_drop(l.block);
    return (elmx_list){v, 0};
}

/* `l`, consumed and not empty, as one block with one holder. */
static inline elmx_list elmx_list_own(elmx_list l, size_t more, uint8_t width, uint8_t scan) {
    const elmx_block *b = ELMX_BLOCK(l.block);
    if (__builtin_expect(elmx_unique(l.block) && b->next == ELMX_EMPTY, 1)) return l;
    return elmx_list_copy(l, more, width, scan);
}

/* `l`, one block with one holder, with room for `n` more elements after its last. Room the list
 * left behind at the front, as one taken from there and added to at its end does, is used before
 * more is made: such a queue stays as large as its elements need. Less room than that is kept
 * where it is, for a list added to at both ends. */
static __attribute__((noinline)) elmx_list elmx_list_grow(elmx_list l, size_t n, uint8_t width, uint8_t scan) {
    elmx_block *b = ELMX_BLOCK(l.block);
    elmx_list_trim(b, l.at);
    size_t len = b->end - (size_t)l.at, bytes = len * width * sizeof(elmx_w);
    const elmx_w *from = elmx_list_words(l.block, l.at, width);
    if ((size_t)l.at >= len && b->cap - len >= n) {
        memcpy(b->at, from, bytes);
        b->used = 0;
        b->end = (uint32_t)len;
        return (elmx_list){l.block, 0};
    }
    size_t front = (size_t)l.at < len ? (size_t)l.at : 0, cap = front + len + (len > n ? len : n);
    if (cap < ELMX_FIRST_ROOM) cap = ELMX_FIRST_ROOM;
    if (cap > UINT32_MAX) elmx_out_of_memory();
    if (ELMX_LARGE(&b->h) && front == (size_t)l.at && cap > b->cap) {
        elmx_w v = elmx_resize_buffer(l.block, sizeof(elmx_block) + cap * width * sizeof(elmx_w));
        ELMX_BLOCK(v)->cap = (uint32_t)cap;
        return (elmx_list){v, l.at};
    }
    elmx_w v = elmx_list_block(cap, 0, width, scan);
    elmx_block *c = ELMX_BLOCK(v);
    c->used = (uint32_t)front;
    c->end = (uint32_t)(front + len);
    memcpy(elmx_list_words(v, (int64_t)front, width), from, bytes);
    elmx_free(&b->h);
    return (elmx_list){v, (int64_t)front};
}

/* `l` with `x` in the place of element `i`, both consumed: `i` is one it has. */
static inline elmx_list elmx_list_set(elmx_list l, int64_t i, const elmx_w *x, uint8_t width, uint8_t scan) {
    l = elmx_list_own(l, 0, width, scan);
    elmx_w *to = elmx_list_words(l.block, l.at + i, width), old[UINT8_MAX];
    memcpy(old, to, scan * sizeof *old);
    memcpy(to, x, width * sizeof *x);
    for (size_t k = 0; k < scan; k++) elmx_drop(old[k]);
    return l;
}

/* `l` with `x` after its last element, both consumed. */
static inline elmx_list elmx_list_push(elmx_list l, const elmx_w *x, uint8_t width, uint8_t scan) {
    if (!elmx_list_empty(l)) {
        l = elmx_list_own(l, 1, width, scan);
        if (ELMX_BLOCK(l.block)->end == ELMX_BLOCK(l.block)->cap) l = elmx_list_grow(l, 1, width, scan);
    }
    return (elmx_list){elmx_list_add(l.block, x, width, scan), l.at};
}

/* Whether `l` has more than `n` elements, found in that many steps at most. */
static int elmx_list_longer(elmx_list l, size_t n) {
    for (size_t seen = 0; !elmx_list_empty(l);) {
        const elmx_block *b = ELMX_BLOCK(l.block);
        seen += b->end - (size_t)l.at;
        if (seen > n) return 1;
        l = (elmx_list){b->next, b->next_at};
    }
    return 0;
}

/* `l`, then `end`, both consumed. If `end` is the longer, `l` goes on with it; otherwise its
 * elements are copied after `l`'s, so that adding to the end of a list again and again costs what
 * is added, and the list stays one block. */
static elmx_list elmx_list_append(elmx_list l, elmx_list end, uint8_t width, uint8_t scan) {
    if (elmx_list_empty(l)) return end;
    if (elmx_list_empty(end)) return l;
    size_t most = (size_t)elmx_list_length(l);
    if (scan == 0 && most < ELMX_SHORT / width) most = ELMX_SHORT / width;
    int link = elmx_list_longer(end, most);
    size_t n = link ? 0 : (size_t)elmx_list_length(end);
    l = elmx_list_own(l, n, width, scan);
    elmx_block *b = ELMX_BLOCK(l.block);
    if (link) {
        b->next = end.block;
        b->next_at = (uint32_t)end.at;
        return l;
    }
    if (b->cap - b->end < n) {
        l = elmx_list_grow(l, n, width, scan);
        b = ELMX_BLOCK(l.block);
    }
    for (elmx_list at = end; !elmx_list_empty(at);) {
        const elmx_block *from = ELMX_BLOCK(at.block);
        size_t len = from->end - (size_t)at.at;
        elmx_w *to = elmx_list_words(l.block, b->end, width);
        memcpy(to, elmx_list_words(at.block, at.at, width), len * width * sizeof *to);
        if (scan)
            for (size_t i = 0; i < len; i++) elmx_list_dup_words(to + i * width, scan);
        b->end += (uint32_t)len;
        at = (elmx_list){from->next, from->next_at};
    }
    elmx_drop(end.block);
    return l;
}

/* Stable sort on an Int or an inline Int field. The compiler supplies its word
 * position here and its field rank for Core, whose records still have names.
 * The list is consumed. A sorted list can stay shared, even across blocks. */
static elmx_list elmx_list_sort_int(elmx_list l, int64_t slot, int64_t rank) {
    (void)rank;
    if (elmx_list_empty(l)) return l;
    const uint8_t width = ELMX_H(l.block)->tag, scan = ELMX_H(l.block)->scan;
    if (slot < scan || slot >= width) elmx_internal("invalid integer sort key");
    int ascending = 1, descending = 1;
    int64_t prev = (int64_t)elmx_list_item(l.block, l.at, slot, width);
    uint64_t varying = 0;
    for (elmx_list it = elmx_list_rest(l); !elmx_list_empty(it);) {
        const elmx_block *b = ELMX_BLOCK(it.block);
        for (size_t i = (size_t)it.at; i < b->end; i++) {
            int64_t key = (int64_t)b->at[i * width + slot];
            ascending &= prev <= key;
            descending &= prev > key;
            varying |= (uint64_t)prev ^ (uint64_t)key;
            prev = key;
        }
        it = (elmx_list){b->next, b->next_at};
    }
    if (ascending) return l;

    l = elmx_list_own(l, 0, width, scan);
    elmx_block *b = ELMX_BLOCK(l.block);
    elmx_list_trim(b, l.at);
    elmx_w *data = b->at + (size_t)l.at * width;
    size_t n = b->end - (size_t)l.at, bytes = width * sizeof(elmx_w);
    if (descending) {
        /* Strictly decreasing, so reversing cannot reorder equal keys. */
        for (size_t i = 0; i < n / 2; i++) {
            elmx_w *a = data + i * width, *z = data + (n - i - 1) * width;
            for (size_t k = 0; k < width; k++) {
                elmx_w tmp = a[k];
                a[k] = z[k];
                z[k] = tmp;
            }
        }
        return l;
    }
    if (n <= 32) {
        /* Insertion sort avoids the bucket table and scratch block on short lists. */
        for (size_t i = 1; i < n; i++) {
            elmx_w *x = data + i * width, *to = x;
            while (to > data && (int64_t)(to - width)[slot] > (int64_t)x[slot]) to -= width;
            if (to != x) {
                elmx_w item[UINT8_MAX];
                memcpy(item, x, bytes);
                memmove(to + width, to, (size_t)(x - to) * sizeof(elmx_w));
                memcpy(to, item, bytes);
            }
        }
        return l;
    }

    /* Move whole elements in encounter order, least significant byte first.
     * Flipping the sign bit puts negative keys first. The scratch block never
     * owns the pointers, so only the final permutation is counted. */
    elmx_w scratch = elmx_list_block(n, 0, width, scan);
    elmx_w *src = data, *dst = ELMX_BLOCK(scratch)->at;
    for (unsigned shift = 0; shift < 64; shift += 8) {
        if ((uint8_t)(varying >> shift) == 0) continue;
        size_t pos[256] = {0};
        unsigned flip = shift == 56 ? 128 : 0;
        for (size_t i = 0; i < n; i++)
            pos[(uint8_t)(src[i * width + slot] >> shift) ^ flip]++;
        size_t start = 0;
        for (size_t i = 0; i < 256; i++) {
            size_t count = pos[i];
            pos[i] = start;
            start += count;
        }
        for (size_t i = 0; i < n; i++) {
            const elmx_w *x = src + i * width;
            size_t j = pos[(uint8_t)(x[slot] >> shift) ^ flip]++;
            memcpy(dst + j * width, x, bytes);
        }
        elmx_w *tmp = src;
        src = dst;
        dst = tmp;
    }
    if (src != data) memcpy(data, src, n * bytes);
    elmx_free(ELMX_H(scratch));
    return l;
}
