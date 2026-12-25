/* The allocator: every object comes from elmx_obj and goes back through elmx_free, on the thread
 * that made it.
 *
 * An object of at most ELMX_SMALL words is a cell of a page: 64 KiB of cells of one size, with
 * a list of the free ones. Each size has a list of pages with room, and allocates from the
 * first. A page with no room left leaves the list until one of its cells is freed; a page with
 * nothing in it goes to the pool, for any size to take. (Leijen, Zorn and de Moura, "Mimalloc:
 * Free List Sharding in Action", APLAS 2019, for one thread.) Pages come from 4 MiB segments,
 * each starting with its pages' records: a cell's page is found from its address. A larger
 * object is the C library's.
 *
 * Out of memory is measured on the bytes held for live data (language.md, What stops a
 * program): the pages in use and the larger objects, never past the live limit (memory.c). Empty
 * pages that keep their memory give it back before it would take the program past that.
 *
 * Under AddressSanitizer every object is the C library's, so that a use after free is caught. */

#define ELMX_SMALL 64
#define ELMX_PAGE ((size_t)1 << 16)
#define ELMX_SEGMENT ((size_t)1 << 22)
#define ELMX_PAGES (ELMX_SEGMENT / ELMX_PAGE)

/* Empty pages keep their memory while the program held as many lately, and 16 MiB of them
 * always: one that fills and empties the same structure again and again would otherwise have the
 * system clear its pages each time. Past that they give it back. "Lately" is this many pages
 * emptied. */
#define ELMX_POOL 256
#define ELMX_LATELY 4096

typedef struct elmx_cell {
    struct elmx_cell *next;
} elmx_cell;

/* A line of the cache each: neighbours may be of different threads. */
typedef struct elmx_page {
    _Alignas(64) elmx_cell *free;
    /* Its cells never used yet: from here to its end. */
    char *fresh, *end;
    /* Its neighbours in its size's list; in the pool, `next` is the next empty page. */
    struct elmx_page *next, *prev;
    /* The words of its cells. */
    uint32_t words;
    /* Its live objects. */
    uint32_t used;
    /* Whether it is out of its size's list, having no room; in the pool, whether it keeps its
     * memory. */
    uint32_t full;
} elmx_page;

/* A segment's records take the place of its first page. */
typedef struct elmx_segment {
    elmx_page pages[ELMX_PAGES];
    struct elmx_segment *next;
} elmx_segment;

_Static_assert(sizeof(elmx_segment) <= ELMX_PAGE, "a segment's records fit its first page");

/* The page of a size that has none: it never has room. */
static elmx_page elmx_no_page;

/* The first page with room of each size, none at first (elmx_heap_start). */
ELMX_OWN elmx_page *elmx_sizes[ELMX_SMALL + 1];

ELMX_OWN elmx_segment *elmx_segments;
/* The pages of the newest segment handed out. */
ELMX_OWN size_t elmx_segment_used = ELMX_PAGES;

/* The empty pages, and how many of them keep their memory. */
ELMX_OWN struct {
    elmx_page *first;
    size_t kept;
} elmx_pool;

/* The bytes held for live data, by this thread and by all, and how many objects the C library
 * holds. */
ELMX_OWN size_t elmx_live_bytes;
static atomic_size_t elmx_all_bytes;
/* The empty pages all threads keep, and among how many threads they are shared, 0 for one. */
static atomic_size_t elmx_all_kept;
static int elmx_heaps;
ELMX_OWN size_t elmx_large_objects;

static size_t elmx_all_live(void) { return atomic_load_explicit(&elmx_all_bytes, memory_order_relaxed); }

static void elmx_unhold(size_t bytes) {
    elmx_live_bytes -= bytes;
    atomic_fetch_sub_explicit(&elmx_all_bytes, bytes, memory_order_relaxed);
}

static void elmx_heap_start(void) {
    for (size_t i = 0; i <= ELMX_SMALL; i++) elmx_sizes[i] = &elmx_no_page;
}

static elmx_page *elmx_page_of(void *cell) {
    uintptr_t at = (uintptr_t)cell;
    return &((elmx_segment *)(at & ~(ELMX_SEGMENT - 1)))->pages[at / ELMX_PAGE % ELMX_PAGES];
}

/* Where the 64 KiB of `page` start. */
static char *elmx_page_start(elmx_page *page) {
    uintptr_t segment = (uintptr_t)page & ~(ELMX_SEGMENT - 1);
    return (char *)segment + (size_t)(page - ((elmx_segment *)segment)->pages) * ELMX_PAGE;
}

/* How many empty pages of all threads may keep their memory, for the live data to stay within its limit. */
static size_t elmx_pool_room(void) {
    size_t all = elmx_all_live();
    return all < elmx_live_limit ? (elmx_live_limit - all) / ELMX_PAGE : 0;
}

static void elmx_keep(size_t pages) {
    elmx_pool.kept += pages;
    atomic_fetch_add_explicit(&elmx_all_kept, pages, memory_order_relaxed);
}

static size_t elmx_kept(void) { return atomic_load_explicit(&elmx_all_kept, memory_order_relaxed); }

/* Gives back the memory of this thread's empty pages but `most`. */
static __attribute__((noinline)) void elmx_pool_drain(size_t most) {
    for (elmx_page *page = elmx_pool.first; elmx_pool.kept > most; page = page->next) {
        if (!page->full) continue;
        madvise(elmx_page_start(page), ELMX_PAGE, MADV_DONTNEED);
        page->full = 0;
        elmx_keep((size_t)-1);
    }
}

/* Before this thread sleeps, when no other can give back what it keeps: an eighth of the limit is
 * for all that do. */
static void elmx_pool_rest(void) {
    if (elmx_heaps) elmx_pool_drain(elmx_live_limit / 8 / ELMX_PAGE / (size_t)elmx_heaps);
}

#ifdef ELMX_TEAM
static void elmx_lent_drain(void);
#endif

/* Counts `bytes` more as held, if they are within the limit. */
static int elmx_hold(size_t bytes) {
    if (bytes > elmx_live_limit) return 0;
    if (atomic_fetch_add_explicit(&elmx_all_bytes, bytes, memory_order_relaxed) > elmx_live_limit - bytes) {
        atomic_fetch_sub_explicit(&elmx_all_bytes, bytes, memory_order_relaxed);
        return 0;
    }
    elmx_live_bytes += bytes;
    if (elmx_pool.kept && elmx_kept() > elmx_pool_room()) elmx_pool_drain(0);
#ifdef ELMX_TEAM
    if (elmx_local && elmx_kept() > elmx_pool_room()) elmx_lent_drain();
#endif
    return 1;
}

/* Whether `bytes` more would be within the limit now. */
static int elmx_fits(size_t bytes) {
    return bytes <= elmx_live_limit && elmx_all_live() <= elmx_live_limit - bytes;
}

/* Has the system back the `bytes` at `at` by small pages: where it uses huge ones by itself, the
 * first byte of the heap and the first of the stack took 2 MiB each. A system without the choice
 * refuses, and may. */
#define ELMX_HUGE ((size_t)1 << 21)

static void elmx_small_pages(char *at, size_t bytes) { madvise(at, bytes, MADV_NOHUGEPAGE); }

/* The pages the first segment hands out from its small ones. A heap that outgrows them goes on
 * past ELMX_HUGE, with huge ones: a fault for each 4 KiB would take longer. */
#define ELMX_FEW 8

/* Maps a segment, aligned to its size: twice as much, less what is outside it. 0 if it cannot. */
static int elmx_map_segment(void) {
    char *at = mmap(NULL, 2 * ELMX_SEGMENT, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    if (at == MAP_FAILED) return 0;
    size_t before = (size_t)(-(uintptr_t)at & (ELMX_SEGMENT - 1));
    if (before != 0) munmap(at, before);
    munmap(at + before + ELMX_SEGMENT, ELMX_SEGMENT - before);
    if (elmx_segments == NULL) elmx_small_pages(at + before, ELMX_HUGE);
    elmx_segment *segment = (elmx_segment *)(at + before);
    segment->next = elmx_segments;
    elmx_segments = segment;
    elmx_segment_used = 1;
    return 1;
}

/* Puts `page` first in its size's list. */
static void elmx_link(elmx_page *page) {
    elmx_page **first = &elmx_sizes[page->words];
    page->prev = NULL;
    page->next = *first == &elmx_no_page ? NULL : *first;
    if (page->next != NULL) page->next->prev = page;
    *first = page;
}

static void elmx_unlink(elmx_page *page) {
    if (page->next != NULL) page->next->prev = page->prev;
    if (page->prev != NULL) page->prev->next = page->next;
    else elmx_sizes[page->words] = page->next == NULL ? &elmx_no_page : page->next;
}

#ifdef ELMX_TEAM
/* What a thread lends to those that help it (parallel.c), itself too: its pages with room, by the words of
 * their cells, and its empty ones. */
static struct {
    pthread_mutex_t lock;
    elmx_page *sizes[ELMX_SMALL + 1];
    elmx_page *empty;
    size_t kept;
    /* The bytes of the pages taken: the taker now counts them. */
    size_t taken;
} elmx_lent = {.lock = PTHREAD_MUTEX_INITIALIZER};

/* Gives back the memory of the empty pages lent. */
static __attribute__((noinline)) void elmx_lent_drain(void) {
    pthread_mutex_lock(&elmx_lent.lock);
    for (elmx_page *page = elmx_lent.empty; elmx_lent.kept > 0; page = page->next) {
        if (!page->full) continue;
        madvise(elmx_page_start(page), ELMX_PAGE, MADV_DONTNEED);
        page->full = 0;
        elmx_lent.kept--;
        atomic_fetch_sub_explicit(&elmx_all_kept, 1, memory_order_relaxed);
    }
    pthread_mutex_unlock(&elmx_lent.lock);
}

/* How many empty pages one takes together. */
#define ELMX_BATCH 16

/* A page lent for cells of `words` words, linked, or NULL. This thread's pool is then not empty, if any were
 * lent. */
static elmx_page *elmx_borrow(uint32_t words) {
    pthread_mutex_lock(&elmx_lent.lock);
    elmx_page *page = elmx_lent.sizes[words];
    if (page != NULL) {
        elmx_lent.sizes[words] = page->next;
        if (page->next != NULL) page->next->prev = NULL;
        elmx_lent.taken += ELMX_PAGE;
        elmx_live_bytes += ELMX_PAGE;
        elmx_link(page);
    } else if (elmx_pool.first == NULL) {
        for (int i = 0; i < ELMX_BATCH && elmx_lent.empty != NULL; i++) {
            elmx_page *empty = elmx_lent.empty;
            elmx_lent.empty = empty->next;
            elmx_lent.kept -= empty->full;
            elmx_pool.kept += empty->full;
            empty->next = elmx_pool.first;
            elmx_pool.first = empty;
        }
    }
    pthread_mutex_unlock(&elmx_lent.lock);
    return page;
}
#endif

/* An empty page for cells of `words` words, linked, or one that was lent. */
static elmx_page *elmx_new_page(uint32_t words) {
#ifdef ELMX_TEAM
    if (elmx_local) {
        elmx_page *lent = elmx_borrow(words);
        if (lent != NULL) return lent;
    }
#endif
    if (!elmx_hold(ELMX_PAGE)) elmx_out_of_memory();
    elmx_page *page = elmx_pool.first;
    if (page != NULL) {
        elmx_pool.first = page->next;
        if (page->full) elmx_keep((size_t)-1);
    } else {
        if (elmx_segment_used == ELMX_PAGES && !elmx_map_segment()) elmx_out_of_memory();
        if (elmx_segment_used == ELMX_FEW && elmx_segments->next == NULL) elmx_segment_used = ELMX_HUGE / ELMX_PAGE;
        page = &elmx_segments->pages[elmx_segment_used++];
    }
    char *start = elmx_page_start(page);
    /* Pages start their cells at different offsets, so as not to share cache sets. */
    *page = (elmx_page){
        .fresh = start + (uintptr_t)start / ELMX_PAGE % 16 * 64,
        .end = start + ELMX_PAGE,
        .words = words,
    };
    elmx_link(page);
    return page;
}

/* The next cell of `page` never used yet, or none. */
static inline elmx_cell *elmx_fresh_cell(elmx_page *page) {
    size_t size = page->words * sizeof(elmx_w);
    elmx_cell *cell = (elmx_cell *)page->fresh;
    if (page->fresh + size > page->end) return NULL;
    page->fresh += size;
    page->used++;
    return cell;
}

/* A cell of `words` words when the size's first page has none free. */
static __attribute__((noinline)) void *elmx_find_cell(uint32_t words) {
    for (;;) {
        elmx_page *page = elmx_sizes[words];
        if (page == &elmx_no_page) page = elmx_new_page(words);
        elmx_cell *cell = page->free;
        if (cell != NULL) {
            page->free = cell->next;
            page->used++;
            return cell;
        }
        cell = elmx_fresh_cell(page);
        if (cell != NULL) return cell;
        page->full = 1;
        elmx_unlink(page);
    }
}

/* How many empty pages keep their memory now: called once per page emptied. */
static size_t elmx_pool_limit(void) {
    ELMX_OWN size_t emptied, before, now;
    size_t held = elmx_live_bytes / ELMX_PAGE + 1;
    if (held > now) now = held;
    if (++emptied == ELMX_LATELY) {
        emptied = 0;
        before = now;
        now = held;
    }
    size_t most = before > now ? before : now;
    return most > ELMX_POOL ? most : ELMX_POOL;
}

/* A page that was full, or is now empty, after a cell of it was freed. The last page of a size
 * stays, so that allocating and freeing one object does not take and return a page. */
static __attribute__((noinline)) void elmx_page_freed(elmx_page *page) {
    if (page->full) {
        page->full = 0;
        elmx_link(page);
    }
    if (page->used != 0 || (page->next == NULL && page->prev == NULL)) return;
    elmx_unlink(page);
    elmx_unhold(ELMX_PAGE);
    page->full = elmx_pool.kept < elmx_pool_limit() && elmx_kept() < elmx_pool_room();
    if (page->full) elmx_keep(1);
    else madvise(elmx_page_start(page), ELMX_PAGE, MADV_DONTNEED);
    page->next = elmx_pool.first;
    elmx_pool.first = page;
}

/* The bytes the C library holds for `p`: glibc's chunk, the usable bytes and the size word
 * before them. */
static size_t elmx_held(void *p) { return malloc_usable_size(p) + sizeof(size_t); }

/* Counts the rest of what the C library holds for `p`, asked for `bytes`, which are counted. */
static void elmx_hold_rest(void *p, size_t bytes) {
    size_t more = elmx_held(p) - bytes;
    elmx_live_bytes += more;
    atomic_fetch_add_explicit(&elmx_all_bytes, more, memory_order_relaxed);
}

static __attribute__((noinline)) void *elmx_alloc_large(size_t bytes) {
    void *p = elmx_hold(bytes) ? malloc(bytes) : NULL;
    if (p == NULL) elmx_out_of_memory();
    elmx_hold_rest(p, bytes);
    elmx_large_objects++;
    return p;
}

/* The objects of several threads: each is of the C library, which any thread may give it back to. */
static atomic_size_t elmx_shared_objects;

static elmx_w elmx_shared_obj(uint8_t kind, uint8_t tag, uint8_t scan, size_t fields) {
    size_t bytes = (1 + fields) * sizeof(elmx_w);
    elmx_hdr *h = atomic_fetch_add(&elmx_all_bytes, bytes) <= elmx_live_limit - bytes ? malloc(bytes) : NULL;
    if (h == NULL) elmx_out_of_memory();
    atomic_fetch_add_explicit(&elmx_all_bytes, elmx_held(h) - bytes, memory_order_relaxed);
    atomic_fetch_add_explicit(&elmx_shared_objects, 1, memory_order_relaxed);
    *h = (elmx_hdr){.rc = -1, .tag = tag, .scan = scan, .kind = kind, .large = 2};
    return (elmx_w)h;
}

static __attribute__((noinline)) void elmx_free_large(void *p) {
    if (ELMX_LARGE((elmx_hdr *)p) == 2) {
        atomic_fetch_sub_explicit(&elmx_all_bytes, elmx_held(p), memory_order_relaxed);
        atomic_fetch_sub_explicit(&elmx_shared_objects, 1, memory_order_relaxed);
        free(p);
        return;
    }
    elmx_unhold(elmx_held(p));
    elmx_large_objects--;
    free(p);
}

/* The C library can extend a large, uniquely owned buffer without copying
 * its prefix. Replace its charge just as for a free and allocation. */
static elmx_w elmx_resize_buffer(elmx_w buffer, size_t bytes) {
    void *old = (void *)buffer;
    elmx_unhold(elmx_held(old));
    if (!elmx_hold(bytes)) elmx_out_of_memory();
    void *next = realloc(old, bytes);
    if (next == NULL) elmx_out_of_memory();
    elmx_hold_rest(next, bytes);
    return (elmx_w)next;
}

/* Whether an object of `words` words is a cell of a page. */
#ifdef __SANITIZE_ADDRESS__
#define ELMX_IS_SMALL(words) ((void)(words), 0)
#else
#define ELMX_IS_SMALL(words) ((words) <= ELMX_SMALL)
#endif

static inline elmx_w elmx_obj(uint8_t kind, uint8_t tag, uint8_t scan, size_t fields) {
    size_t words = 1 + fields;
    int small = ELMX_IS_SMALL(words);
    elmx_hdr *h;
    if (small) {
        elmx_page *page = elmx_sizes[words];
        elmx_cell *cell = page->free;
        if (__builtin_expect(cell != NULL, 1)) {
            page->free = cell->next;
            page->used++;
            h = (elmx_hdr *)cell;
        } else {
            h = elmx_find_cell((uint32_t)words);
        }
    } else {
        h = elmx_alloc_large(words * sizeof(elmx_w));
    }
    /* Its maker's reference. */
    *h = (elmx_hdr){.rc = 1, .tag = tag, .scan = scan, .kind = kind, .large = (uint8_t)(!small | elmx_local)};
    return (elmx_w)h;
}

static inline void elmx_free(elmx_hdr *h) {
    if (__builtin_expect(ELMX_LARGE(h), 0)) {
        elmx_free_large(h);
        return;
    }
    elmx_page *page = elmx_page_of(h);
    elmx_cell *cell = (elmx_cell *)h;
    cell->next = page->free;
    page->free = cell;
    if (__builtin_expect(--page->used == 0 || page->full, 0)) elmx_page_freed(page);
}

/* The objects not yet freed: counted by walking every page, for the checks at exit and the
 * runtime's tests. */
static size_t elmx_live_objects(void) {
    size_t n = elmx_large_objects;
    for (elmx_segment *s = elmx_segments; s != NULL; s = s->next)
        for (size_t i = 1; i < (s == elmx_segments ? elmx_segment_used : ELMX_PAGES); i++) n += s->pages[i].used;
    return n;
}

/* Gives back this thread's heap, in which nothing is live. */
static void elmx_heap_end(void) {
    for (elmx_segment *s = elmx_segments, *next; s != NULL; s = next) {
        next = s->next;
        munmap(s, ELMX_SEGMENT);
    }
    elmx_segments = NULL;
    elmx_keep(-elmx_pool.kept);
    elmx_unhold(elmx_live_bytes);
}

/* A constructor or record of `fields` fields, the first `scan` pointer-like. */
static inline elmx_w elmx_con(uint8_t tag, uint8_t scan, size_t fields) {
    return elmx_obj(ELMX_CON, tag, scan, fields);
}

/* An object taken apart (Low's `take`, `reuse` and `free`): `v` is an object, not an immediate,
 * and a token its memory if no one else held it, or 0. */
static inline int elmx_unique(elmx_w v) { return elmx_rc(v) == 1; }

/* Whether pointer-like `v` is an object with one reference. */
static inline int64_t elmx_sole(elmx_w v) { return !(v & 1) && elmx_unique(v); }

/* Drops a reference to `v` that is not its last, unless another thread has just dropped the rest. */
static inline void elmx_unshare(elmx_w v) {
    if (ELMX_MOSTLY(elmx_rc(v) > 0)) ELMX_H(v)->rc--;
    else if (!ELMX_MOSTLY(elmx_rc(v) == 0)) elmx_drop_shared(v);
}

/* Makes the header of token `v`, a constructor's, that of another. */
static inline void elmx_reuse(elmx_w v, uint8_t tag, uint8_t scan) {
    ELMX_H(v)->tag = tag;
    ELMX_H(v)->scan = scan;
}

static inline void elmx_free_token(elmx_w token) {
    if (token) elmx_free(ELMX_H(token));
}

/* A closure of `info`'s code with room for `captures` captures, the first `scan`
 * pointer-like. */
static inline elmx_w elmx_closure(const elmx_info *info, uint8_t scan, size_t captures) {
    elmx_w c = elmx_obj(ELMX_CLOSURE, 0, scan, 1 + captures);
    ELMX_F(c)[0] = (elmx_w)info;
    return c;
}

/* `items`, an array of `*cap` items of `size` bytes each, full, grown: for the runtime's own
 * stacks, outside the live count, in the runtime's eighth of memory. They hold a word per
 * top-level value and a word per object waiting to be freed, which stays counted until it is;
 * those are a structure's pending branches, for a list, whose head goes first, a few (rc.c). */
static void *elmx_grow(void *items, size_t *cap, size_t size) {
    *cap = *cap ? 2 * *cap : 64;
    items = realloc(items, *cap * size);
    if (items == NULL) elmx_out_of_memory();
    return items;
}
