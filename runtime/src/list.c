/* Lists (docs/list.md): a block of elements and a position in it.
 *
 * A list is two words, a block and the position of its first element. `[]` is NUNI_EMPTY and 0,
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

#define NUNI_NO_LIST ((nuni_list){NUNI_EMPTY, 0})

/* The elements a block has room for at first: for a list built from nothing, and for one put
 * before a list others hold. */
#define NUNI_FIRST_ROOM 4
#define NUNI_AHEAD_ROOM 1

/* The most words of a list others hold that are copied after new elements, rather than gone on
 * with: the new list is then one block, for less than the next hop would cost. Never pointers,
 * which would each be counted. */
#define NUNI_SHORT 8

static inline int nuni_list_empty(nuni_list l) { return l.block & 1; }

/* The words of element `i` of block `v`. */
static inline nuni_w *nuni_list_words(nuni_w v, int64_t i, size_t width) {
    return NUNI_BLOCK(v)->at + (size_t)i * width;
}

/* Word `slot` of element `i` of block `v`. */
static inline nuni_w nuni_list_item(nuni_w v, int64_t i, size_t slot, size_t width) {
    return nuni_list_words(v, i, width)[slot];
}

/* The fields of a static block of `n` elements that goes on with constant list `next`, as words. */
#define NUNI_STATIC_LIST(width, scan, n, next) \
    NUNI_STATIC_HDR(NUNI_LIST, width, scan), (nuni_w)(n) << 32, (nuni_w)(n), next

/* A block with room for `cap` elements, none in use: `used` and `end` are both `at`. */
static nuni_w nuni_list_block(size_t cap, size_t at, uint8_t width, uint8_t scan) {
    if (cap > UINT32_MAX) nuni_out_of_memory();
    nuni_w v = nuni_obj(NUNI_LIST, width, scan, NUNI_BLOCK_FIELDS + cap * width);
    nuni_block *b = NUNI_BLOCK(v);
    b->used = b->end = (uint32_t)at;
    b->cap = (uint32_t)cap;
    b->next = NUNI_EMPTY;
    b->next_at = 0;
    return v;
}

static inline void nuni_list_dup_words(const nuni_w *w, size_t scan) {
    for (size_t i = 0; i < scan; i++) nuni_dup(w[i]);
}

/* Drops the elements of `b`, which has one holder, from `used` to `at`: no list has them. */
static inline void nuni_list_trim(nuni_block *b, int64_t at) {
    for (size_t i = b->used; i < (size_t)at; i++)
        for (size_t k = 0; k < b->h.scan; k++) nuni_drop(b->at[i * b->h.tag + k]);
    b->used = (uint32_t)at;
}

/* The list after element `at` of block `v`, borrowed from it: its block and its position. */
static inline nuni_w nuni_list_next(nuni_w v, int64_t at) {
    const nuni_block *b = NUNI_BLOCK(v);
    return at + 1 < b->end ? v : b->next;
}

static inline int64_t nuni_list_after(nuni_w v, int64_t at) {
    const nuni_block *b = NUNI_BLOCK(v);
    return at + 1 < b->end ? at + 1 : b->next_at;
}

static inline nuni_list nuni_list_rest(nuni_list l) {
    return (nuni_list){nuni_list_next(l.block, l.at), nuni_list_after(l.block, l.at)};
}

/* The one holder of `v` goes past element `at`, whose words were moved out or dropped: its hold
 * is now one on what follows. */
static inline void nuni_list_pass(nuni_w v, int64_t at) {
    nuni_block *b = NUNI_BLOCK(v);
    if (__builtin_expect(b->used != at, 0)) nuni_list_trim(b, at);
    b->used = (uint32_t)at + 1;
    if (b->used == b->end) nuni_free(&b->h);
}

/* Takes `l` apart, consuming it: its first element's words go to `out`, and are the caller's; so
 * is the rest. */
static inline nuni_list nuni_list_take(nuni_list l, nuni_w *out, size_t width, size_t scan) {
    nuni_list rest = nuni_list_rest(l);
    memcpy(out, nuni_list_words(l.block, l.at, width), width * sizeof *out);
    if (__builtin_expect(nuni_unique(l.block), 1)) {
        nuni_list_pass(l.block, l.at);
    } else {
        nuni_list_dup_words(out, scan);
        if (rest.block != l.block) {
            nuni_dup(rest.block);
            nuni_unshare(l.block);
        }
    }
    return rest;
}

/* `l`, consumed, with room for `n` elements before it: the position is still its own. */
static __attribute__((noinline)) nuni_list nuni_list_room(nuni_list l, size_t n, uint8_t width, uint8_t scan) {
    if (nuni_list_empty(l)) {
        /* A list of several elements is written out: it has as much room as it needs. */
        size_t cap = n > 1 ? n : NUNI_FIRST_ROOM;
        return (nuni_list){nuni_list_block(cap, cap, width, scan), (int64_t)cap};
    }
    nuni_block *b = NUNI_BLOCK(l.block);
    if (!nuni_unique(l.block)) {
        size_t rest = b->end - (size_t)l.at;
        if (scan == 0 && b->next == NUNI_EMPTY && rest * width <= NUNI_SHORT) {
            nuni_w v = nuni_list_block(n + rest, n, width, scan);
            nuni_block *c = NUNI_BLOCK(v);
            const nuni_w *from = nuni_list_words(l.block, l.at, width);
            c->end = c->cap;
            for (size_t i = 0; i < rest * width; i++) c->at[n * width + i] = from[i];
            nuni_drop(l.block);
            return (nuni_list){v, (int64_t)n};
        }
        size_t cap = n > 1 ? n : NUNI_AHEAD_ROOM;
        nuni_w v = nuni_list_block(cap, cap, width, scan);
        NUNI_BLOCK(v)->next = l.block;
        NUNI_BLOCK(v)->next_at = (uint32_t)l.at;
        return (nuni_list){v, (int64_t)cap};
    }
    nuni_list_trim(b, l.at);
    if ((size_t)l.at >= n) return l;
    size_t len = b->end - (size_t)l.at, cap = 2 * len + n;
    if (cap < NUNI_FIRST_ROOM) cap = NUNI_FIRST_ROOM;
    nuni_w v = nuni_list_block(cap, cap, width, scan);
    nuni_block *c = NUNI_BLOCK(v);
    c->used = (uint32_t)(cap - len);
    c->next = b->next;
    c->next_at = b->next_at;
    memcpy(nuni_list_words(v, c->used, width), nuni_list_words(l.block, l.at, width), len * width * sizeof(nuni_w));
    nuni_free(&b->h);
    return (nuni_list){v, (int64_t)(cap - len)};
}

/* `l`, consumed, after `n` elements whose words the caller then writes: from the new position on. */
static inline nuni_list nuni_list_front(nuni_list l, size_t n, uint8_t width, uint8_t scan) {
    /* An uncounted block is a top-level value's, which would keep the elements for good; a negative
     * count is of a block other threads read. */
    if (nuni_list_empty(l) || NUNI_BLOCK(l.block)->used != l.at || (size_t)l.at < n ||
        (scan ? nuni_rc(l.block) != 1 : nuni_rc(l.block) <= 0))
        l = nuni_list_room(l, n, width, scan);
    l.at -= (int64_t)n;
    NUNI_BLOCK(l.block)->used = (uint32_t)l.at;
    return l;
}

/* `x :: l`, both consumed. */
static inline nuni_list nuni_list_cons(const nuni_w *x, nuni_list l, uint8_t width, uint8_t scan) {
    l = nuni_list_front(l, 1, width, scan);
    memcpy(nuni_list_words(l.block, l.at, width), x, width * sizeof *x);
    return l;
}

/* A list being built from its front is its one block, or NUNI_EMPTY before its first element, and
 * has one holder. */

/* Room for one more element at the end of `v`, a list being built: `v`, or what it moved to. */
static __attribute__((noinline)) nuni_w nuni_list_widen(nuni_w v, uint8_t width, uint8_t scan) {
    if (v == NUNI_EMPTY) return nuni_list_block(NUNI_FIRST_ROOM, 0, width, scan);
    nuni_block *b = NUNI_BLOCK(v);
    size_t cap = 2 * (size_t)b->cap;
    if (cap > UINT32_MAX) nuni_out_of_memory();
    if (NUNI_LARGE(&b->h)) {
        v = nuni_resize_buffer(v, sizeof(nuni_block) + cap * width * sizeof(nuni_w));
        NUNI_BLOCK(v)->cap = (uint32_t)cap;
        return v;
    }
    nuni_w w = nuni_list_block(cap, 0, width, scan);
    nuni_block *c = NUNI_BLOCK(w);
    c->used = b->used;
    c->end = b->end;
    memcpy(c->at + b->used * (size_t)width, b->at + b->used * (size_t)width,
           (b->end - b->used) * (size_t)width * sizeof(nuni_w));
    nuni_free(&b->h);
    return w;
}

/* `v`, being built, with one more element, whose words the caller then writes at `*at`. */
static inline nuni_w nuni_list_back(nuni_w v, nuni_w **at, uint8_t width, uint8_t scan) {
    if (__builtin_expect(v == NUNI_EMPTY || NUNI_BLOCK(v)->end == NUNI_BLOCK(v)->cap, 0))
        v = nuni_list_widen(v, width, scan);
    *at = nuni_list_words(v, NUNI_BLOCK(v)->end++, width);
    return v;
}

/* `v`, being built, with `x`, consumed, at its end. */
static inline nuni_w nuni_list_add(nuni_w v, const nuni_w *x, uint8_t width, uint8_t scan) {
    nuni_w *at;
    v = nuni_list_back(v, &at, width, scan);
    memcpy(at, x, width * sizeof *x);
    return v;
}

/* The list `v` was being built into, going on with `l`, consumed. */
static inline nuni_list nuni_list_end(nuni_w v, nuni_list l) {
    if (v == NUNI_EMPTY) return l;
    NUNI_BLOCK(v)->next = l.block;
    NUNI_BLOCK(v)->next_at = (uint32_t)l.at;
    return (nuni_list){v, 0};
}

/* A list written in place (Low's `lend`, `more`, `out`, `put` and `cut`): one block with one
 * holder, whose elements are moved out one by one and others, never more, written from the first
 * on. `lend` says whether list `v` at `at` can be. */
static inline int64_t nuni_list_lend(nuni_w v, int64_t at) {
    if (!nuni_sole(v) || NUNI_BLOCK(v)->next != NUNI_EMPTY) return 0;
    nuni_list_trim(NUNI_BLOCK(v), at);
    return 1;
}

static inline int64_t nuni_list_more(nuni_w v, int64_t at) {
    return __builtin_expect(at < NUNI_BLOCK(v)->end, 1) ? NUNI_CONS : NUNI_NIL;
}

/* `v`, which holds few of the elements it has room for, as a block of their size. */
static __attribute__((noinline)) nuni_w nuni_list_shrink(nuni_w v) {
    nuni_block *b = NUNI_BLOCK(v);
    size_t len = b->end - b->used, width = b->h.tag;
    nuni_w w = nuni_list_block(len, 0, b->h.tag, b->h.scan);
    nuni_block *c = NUNI_BLOCK(w);
    c->end = (uint32_t)len;
    c->next = b->next;
    c->next_at = b->next_at;
    memcpy(c->at, nuni_list_words(v, b->used, width), len * width * sizeof(nuni_w));
    nuni_free(&b->h);
    return w;
}

/* `v`, whose elements from `to` on were moved out, ends there and goes on with `l`, consumed. */
static inline nuni_list nuni_list_cut(nuni_w v, int64_t to, nuni_list l) {
    nuni_block *b = NUNI_BLOCK(v);
    if (b->used == to) {
        nuni_free(&b->h);
        return l;
    }
    b->end = (uint32_t)to;
    b->next = l.block;
    b->next_at = (uint32_t)l.at;
    /* A list filtered to little does not keep the memory of what it was. */
    size_t len = b->end - b->used;
    if (len <= b->cap / 4 && (b->cap - len) * b->h.tag > 2 * NUNI_SHORT) v = nuni_list_shrink(v);
    return (nuni_list){v, NUNI_BLOCK(v)->used};
}

static __attribute__((noinline)) int64_t nuni_list_far_length(nuni_list l) {
    int64_t n = 0;
    while (!nuni_list_empty(l)) {
        const nuni_block *b = NUNI_BLOCK(l.block);
        n += b->end - l.at;
        l = (nuni_list){b->next, b->next_at};
    }
    return n;
}

static inline int64_t nuni_list_length(nuni_list l) {
    if (nuni_list_empty(l)) return 0;
    const nuni_block *b = NUNI_BLOCK(l.block);
    if (__builtin_expect(b->next == NUNI_EMPTY, 1)) return b->end - l.at;
    return nuni_list_far_length(l);
}

/* Where element `i` of `l`, one it has, is: a block, borrowed from `l`, and its position there. */
static __attribute__((noinline)) nuni_list nuni_list_far(nuni_list l, int64_t i) {
    for (;;) {
        const nuni_block *b = NUNI_BLOCK(l.block);
        if (l.at + i < b->end) return (nuni_list){l.block, l.at + i};
        i -= b->end - l.at;
        l = (nuni_list){b->next, b->next_at};
    }
}

static inline nuni_list nuni_list_seek(nuni_list l, int64_t i) {
    if (__builtin_expect(l.at + i < NUNI_BLOCK(l.block)->end, 1)) return (nuni_list){l.block, l.at + i};
    return nuni_list_far(l, i);
}

/* A copy of `l`, consumed and not empty, in one block, with room for `more` elements, and as many
 * again, after it. */
static __attribute__((noinline)) nuni_list nuni_list_copy(nuni_list l, size_t more, uint8_t width, uint8_t scan) {
    size_t n = (size_t)nuni_list_length(l);
    nuni_w v = nuni_list_block(more ? 2 * n + more : n, 0, width, scan);
    nuni_block *c = NUNI_BLOCK(v);
    for (nuni_list at = l; !nuni_list_empty(at);) {
        const nuni_block *from = NUNI_BLOCK(at.block);
        size_t len = from->end - (size_t)at.at;
        const nuni_w *words = from->at + (size_t)at.at * width;
        memcpy(c->at + (size_t)c->end * width, words, len * width * sizeof *words);
        if (scan)
            for (size_t i = 0; i < len; i++) nuni_list_dup_words(words + i * width, scan);
        c->end += (uint32_t)len;
        at = (nuni_list){from->next, from->next_at};
    }
    nuni_drop(l.block);
    return (nuni_list){v, 0};
}

/* `l`, consumed and not empty, as one block with one holder. */
static inline nuni_list nuni_list_own(nuni_list l, size_t more, uint8_t width, uint8_t scan) {
    const nuni_block *b = NUNI_BLOCK(l.block);
    if (__builtin_expect(nuni_unique(l.block) && b->next == NUNI_EMPTY, 1)) return l;
    return nuni_list_copy(l, more, width, scan);
}

/* `l`, one block with one holder, with room for `n` more elements after its last. Room the list
 * left behind at the front, as one taken from there and added to at its end does, is used before
 * more is made: such a queue stays as large as its elements need. Less room than that is kept
 * where it is, for a list added to at both ends. */
static __attribute__((noinline)) nuni_list nuni_list_grow(nuni_list l, size_t n, uint8_t width, uint8_t scan) {
    nuni_block *b = NUNI_BLOCK(l.block);
    nuni_list_trim(b, l.at);
    size_t len = b->end - (size_t)l.at, bytes = len * width * sizeof(nuni_w);
    const nuni_w *from = nuni_list_words(l.block, l.at, width);
    if ((size_t)l.at >= len && b->cap - len >= n) {
        memcpy(b->at, from, bytes);
        b->used = 0;
        b->end = (uint32_t)len;
        return (nuni_list){l.block, 0};
    }
    size_t front = (size_t)l.at < len ? (size_t)l.at : 0, cap = front + len + (len > n ? len : n);
    if (cap < NUNI_FIRST_ROOM) cap = NUNI_FIRST_ROOM;
    if (cap > UINT32_MAX) nuni_out_of_memory();
    if (NUNI_LARGE(&b->h) && front == (size_t)l.at && cap > b->cap) {
        nuni_w v = nuni_resize_buffer(l.block, sizeof(nuni_block) + cap * width * sizeof(nuni_w));
        NUNI_BLOCK(v)->cap = (uint32_t)cap;
        return (nuni_list){v, l.at};
    }
    nuni_w v = nuni_list_block(cap, 0, width, scan);
    nuni_block *c = NUNI_BLOCK(v);
    c->used = (uint32_t)front;
    c->end = (uint32_t)(front + len);
    memcpy(nuni_list_words(v, (int64_t)front, width), from, bytes);
    nuni_free(&b->h);
    return (nuni_list){v, (int64_t)front};
}

/* `l` with `x` in the place of element `i`, both consumed: `i` is one it has. In its caller, where the width
 * is known, it is a few stores. */
static inline __attribute__((always_inline)) nuni_list nuni_list_set(nuni_list l, int64_t i, const nuni_w *x, uint8_t width, uint8_t scan) {
    l = nuni_list_own(l, 0, width, scan);
    nuni_w *to = nuni_list_words(l.block, l.at + i, width), old[UINT8_MAX];
    memcpy(old, to, scan * sizeof *old);
    memcpy(to, x, width * sizeof *x);
    for (size_t k = 0; k < scan; k++) nuni_drop(old[k]);
    return l;
}

/* `l` with `x` after its last element, both consumed. */
static inline nuni_list nuni_list_push(nuni_list l, const nuni_w *x, uint8_t width, uint8_t scan) {
    if (!nuni_list_empty(l)) {
        l = nuni_list_own(l, 1, width, scan);
        if (NUNI_BLOCK(l.block)->end == NUNI_BLOCK(l.block)->cap) l = nuni_list_grow(l, 1, width, scan);
    }
    return (nuni_list){nuni_list_add(l.block, x, width, scan), l.at};
}

/* The same for a list that is one block with one holder, and not empty: what `nuni_list_push` gave, or this. */
static inline nuni_list nuni_list_push_own(nuni_list l, const nuni_w *x, uint8_t width, uint8_t scan) {
#ifdef NUNI_CHECK
    if (nuni_list_empty(l) || !nuni_unique(l.block) || NUNI_BLOCK(l.block)->next != NUNI_EMPTY)
        nuni_internal("a list grows that is not its own");
#endif
    if (__builtin_expect(NUNI_BLOCK(l.block)->end == NUNI_BLOCK(l.block)->cap, 0)) l = nuni_list_grow(l, 1, width, scan);
    memcpy(nuni_list_words(l.block, NUNI_BLOCK(l.block)->end++, width), x, width * sizeof *x);
    return l;
}

/* Whether `l` has more than `n` elements, found in that many steps at most. */
static int nuni_list_longer(nuni_list l, size_t n) {
    for (size_t seen = 0; !nuni_list_empty(l);) {
        const nuni_block *b = NUNI_BLOCK(l.block);
        seen += b->end - (size_t)l.at;
        if (seen > n) return 1;
        l = (nuni_list){b->next, b->next_at};
    }
    return 0;
}

/* `l`, then `end`, both consumed. If `end` is the longer, `l` goes on with it; otherwise its
 * elements are copied after `l`'s, so that adding to the end of a list again and again costs what
 * is added, and the list stays one block. */
static nuni_list nuni_list_append(nuni_list l, nuni_list end, uint8_t width, uint8_t scan) {
    if (nuni_list_empty(l)) return end;
    if (nuni_list_empty(end)) return l;
    size_t most = (size_t)nuni_list_length(l);
    if (scan == 0 && most < NUNI_SHORT / width) most = NUNI_SHORT / width;
    int link = nuni_list_longer(end, most);
    size_t n = link ? 0 : (size_t)nuni_list_length(end);
    l = nuni_list_own(l, n, width, scan);
    nuni_block *b = NUNI_BLOCK(l.block);
    if (link) {
        b->next = end.block;
        b->next_at = (uint32_t)end.at;
        return l;
    }
    if (b->cap - b->end < n) {
        l = nuni_list_grow(l, n, width, scan);
        b = NUNI_BLOCK(l.block);
    }
    for (nuni_list at = end; !nuni_list_empty(at);) {
        const nuni_block *from = NUNI_BLOCK(at.block);
        size_t len = from->end - (size_t)at.at;
        nuni_w *to = nuni_list_words(l.block, b->end, width);
        memcpy(to, nuni_list_words(at.block, at.at, width), len * width * sizeof *to);
        if (scan)
            for (size_t i = 0; i < len; i++) nuni_list_dup_words(to + i * width, scan);
        b->end += (uint32_t)len;
        at = (nuni_list){from->next, from->next_at};
    }
    nuni_drop(end.block);
    return l;
}

/* `l`, consumed, without element `i`, which it has. */
static nuni_list nuni_list_without(nuni_list l, int64_t i) {
    const uint8_t width = NUNI_H(l.block)->tag, scan = NUNI_H(l.block)->scan;
    l = nuni_list_own(l, 0, width, scan);
    nuni_block *b = NUNI_BLOCK(l.block);
    nuni_w *from = nuni_list_words(l.block, l.at + i, width);
    for (size_t k = 0; k < scan; k++) nuni_drop(from[k]);
    b->end--;
    memmove(from, from + width, (size_t)(nuni_list_words(l.block, b->end, width) - from) * sizeof *from);
    if ((size_t)l.at < b->end) return l;
    nuni_drop(l.block);
    return NUNI_NO_LIST;
}

/* An integer that comes where the Int or Float in `w` does. The bits of a Float are in its order but for those
 * below 0, which are the other way round, and what is equal with other bits. */
static inline int64_t nuni_sort_key(nuni_w w, int is_float) {
    if (!is_float) return (int64_t)w;
    double x = nuni_word_float(w);
    int64_t bits = nuni_float_bits(x == x ? x + 0.0 : NAN);
    return bits ^ (int64_t)((uint64_t)(bits >> 63) >> 1);
}

/* Stable sort on an Int or a Float, or an inline field of one. The compiler supplies its word
 * position here and its field rank for Core, whose records still have names.
 * The list is consumed. A sorted list can stay shared, even across blocks. */
static inline __attribute__((always_inline)) nuni_list nuni_list_sort_number(nuni_list l, int64_t slot, int is_float) {
    if (nuni_list_empty(l)) return l;
    const uint8_t width = NUNI_H(l.block)->tag, scan = NUNI_H(l.block)->scan;
    if (slot < scan || slot >= width) nuni_internal("invalid sort key");
    int ascending = 1, descending = 1;
    int64_t prev = nuni_sort_key(nuni_list_item(l.block, l.at, slot, width), is_float);
    uint64_t varying = 0;
    for (nuni_list it = nuni_list_rest(l); !nuni_list_empty(it);) {
        const nuni_block *b = NUNI_BLOCK(it.block);
        for (size_t i = (size_t)it.at; i < b->end; i++) {
            int64_t key = nuni_sort_key(b->at[i * width + slot], is_float);
            ascending &= prev <= key;
            descending &= prev > key;
            varying |= (uint64_t)prev ^ (uint64_t)key;
            prev = key;
        }
        it = (nuni_list){b->next, b->next_at};
    }
    if (ascending) return l;

    l = nuni_list_own(l, 0, width, scan);
    nuni_block *b = NUNI_BLOCK(l.block);
    nuni_list_trim(b, l.at);
    nuni_w *data = b->at + (size_t)l.at * width;
    size_t n = b->end - (size_t)l.at, bytes = width * sizeof(nuni_w);
    if (descending) {
        /* Strictly decreasing, so reversing cannot reorder equal keys. */
        for (size_t i = 0; i < n / 2; i++) {
            nuni_w *a = data + i * width, *z = data + (n - i - 1) * width;
            for (size_t k = 0; k < width; k++) {
                nuni_w tmp = a[k];
                a[k] = z[k];
                z[k] = tmp;
            }
        }
        return l;
    }
    if (n <= 32) {
        /* Insertion sort avoids the bucket table and scratch block on short lists. */
        for (size_t i = 1; i < n; i++) {
            nuni_w *x = data + i * width, *to = x;
            const int64_t key = nuni_sort_key(x[slot], is_float);
            while (to > data && nuni_sort_key((to - width)[slot], is_float) > key) to -= width;
            if (to != x) {
                nuni_w item[UINT8_MAX];
                memcpy(item, x, bytes);
                memmove(to + width, to, (size_t)(x - to) * sizeof(nuni_w));
                memcpy(to, item, bytes);
            }
        }
        return l;
    }

    /* Move whole elements in encounter order, least significant byte first.
     * Flipping the sign bit puts negative keys first. The scratch block never
     * owns the pointers, so only the final permutation is counted. */
    nuni_w scratch = nuni_list_block(n, 0, width, scan);
    nuni_w *src = data, *dst = NUNI_BLOCK(scratch)->at;
    for (unsigned shift = 0; shift < 64; shift += 8) {
        if ((uint8_t)(varying >> shift) == 0) continue;
        size_t pos[256] = {0};
        unsigned flip = shift == 56 ? 128 : 0;
        for (size_t i = 0; i < n; i++)
            pos[(uint8_t)(nuni_sort_key(src[i * width + slot], is_float) >> shift) ^ flip]++;
        size_t start = 0;
        for (size_t i = 0; i < 256; i++) {
            size_t count = pos[i];
            pos[i] = start;
            start += count;
        }
        for (size_t i = 0; i < n; i++) {
            const nuni_w *x = src + i * width;
            size_t j = pos[(uint8_t)(nuni_sort_key(x[slot], is_float) >> shift) ^ flip]++;
            memcpy(dst + j * width, x, bytes);
        }
        nuni_w *tmp = src;
        src = dst;
        dst = tmp;
    }
    if (src != data) memcpy(data, src, n * bytes);
    nuni_free(NUNI_H(scratch));
    return l;
}

static nuni_list nuni_list_sort_int(nuni_list l, int64_t slot, int64_t rank) {
    (void)rank;
    return nuni_list_sort_number(l, slot, 0);
}

static nuni_list nuni_list_sort_float(nuni_list l, int64_t slot, int64_t rank) {
    (void)rank;
    return nuni_list_sort_number(l, slot, 1);
}
