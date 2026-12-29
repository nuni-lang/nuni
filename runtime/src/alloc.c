/* The allocator: every object comes from nuni_obj and goes back through nuni_free, on the thread
 * that made it.
 *
 * An object of at most NUNI_SMALL words is a cell of a page: 64 KiB of cells of one size, with
 * a list of the free ones. Each size has a list of pages with room, and allocates from the
 * first. A page with no room left leaves the list until one of its cells is freed; a page with
 * nothing in it goes to the pool, for any size to take. (Leijen, Zorn and de Moura, "Mimalloc:
 * Free List Sharding in Action", APLAS 2019, for one thread.) Pages come from 4 MiB segments,
 * each starting with its pages' records: a cell's page is found from its address. A larger
 * object is the C library's.
 *
 * Out of memory is measured on the bytes held for live data: the pages in use and the larger
 * objects, never past the live limit (memory.c). Empty pages that keep their memory give it back
 * before it would take the program past that.
 *
 * Under AddressSanitizer every object is the C library's, so that a use after free is caught. */

#define NUNI_SMALL 64
#define NUNI_PAGE ((size_t)1 << 16)
#define NUNI_SEGMENT ((size_t)1 << 22)
#define NUNI_PAGES (NUNI_SEGMENT / NUNI_PAGE)

/* Empty pages keep their memory while the program held as many lately, and 16 MiB of them
 * always: one that fills and empties the same structure again and again would otherwise have the
 * system clear its pages each time. Past that they give it back. "Lately" is this many pages
 * emptied. */
#define NUNI_POOL 256
#define NUNI_LATELY 4096

typedef struct nuni_cell {
    struct nuni_cell *next;
} nuni_cell;

/* A line of the cache each: neighbours may be of different threads. */
typedef struct nuni_page {
    _Alignas(64) nuni_cell *free;
    /* Its cells never used yet: from here to its end. */
    char *fresh, *end;
    /* Its neighbours in its size's list; in the pool, `next` is the next empty page. */
    struct nuni_page *next, *prev;
    /* The words of its cells. */
    uint32_t words;
    /* Its live objects. */
    uint32_t used;
    /* Whether it is out of its size's list, having no room; in the pool, whether it keeps its
     * memory. */
    uint32_t full;
} nuni_page;

/* A segment's records take the place of its first page. */
typedef struct nuni_segment {
    nuni_page pages[NUNI_PAGES];
    struct nuni_segment *next;
    /* Whether it is the computers', whose pages other threads may have (compute.c). */
    int lent;
} nuni_segment;

_Static_assert(sizeof(nuni_segment) <= NUNI_PAGE, "a segment's records fit its first page");

/* The page of a size that has none: it never has room. */
static nuni_page nuni_no_page;

/* The first page with room of each size, none at first (nuni_heap_start). */
NUNI_OWN nuni_page *nuni_sizes[NUNI_SMALL + 1];

NUNI_OWN nuni_segment *nuni_segments;
/* The pages of the newest segment handed out. */
NUNI_OWN size_t nuni_segment_used = NUNI_PAGES;

/* The empty pages, and how many of them keep their memory. */
NUNI_OWN struct {
    nuni_page *first;
    size_t kept;
} nuni_pool;

/* The bytes held for live data, by this thread and by all, and how many objects the C library
 * holds. */
NUNI_OWN size_t nuni_live_bytes;
static atomic_size_t nuni_all_bytes;
/* The empty pages all threads keep, and among how many threads they are shared, 0 for one. */
static atomic_size_t nuni_all_kept;
static int nuni_heaps;
NUNI_OWN size_t nuni_large_objects;

static size_t nuni_all_live(void) { return atomic_load_explicit(&nuni_all_bytes, memory_order_relaxed); }

static void nuni_unhold(size_t bytes) {
    nuni_live_bytes -= bytes;
    atomic_fetch_sub_explicit(&nuni_all_bytes, bytes, memory_order_relaxed);
}

static void nuni_heap_start(void) {
    for (size_t i = 0; i <= NUNI_SMALL; i++) nuni_sizes[i] = &nuni_no_page;
}

static nuni_page *nuni_page_of(void *cell) {
    uintptr_t at = (uintptr_t)cell;
    return &((nuni_segment *)(at & ~(NUNI_SEGMENT - 1)))->pages[at / NUNI_PAGE % NUNI_PAGES];
}

/* Where the 64 KiB of `page` start. */
static char *nuni_page_start(nuni_page *page) {
    uintptr_t segment = (uintptr_t)page & ~(NUNI_SEGMENT - 1);
    return (char *)segment + (size_t)(page - ((nuni_segment *)segment)->pages) * NUNI_PAGE;
}

/* How many empty pages of all threads may keep their memory, for the live data to stay within its limit. */
static size_t nuni_pool_room(void) {
    size_t all = nuni_all_live();
    return all < nuni_live_limit ? (nuni_live_limit - all) / NUNI_PAGE : 0;
}

static void nuni_keep(size_t pages) {
    nuni_pool.kept += pages;
    atomic_fetch_add_explicit(&nuni_all_kept, pages, memory_order_relaxed);
}

#ifdef NUNI_COMPUTE
/* Whether this thread is one that calculates for others (compute.c), and how many of its pages are full. */
NUNI_OWN int nuni_computes;
NUNI_OWN size_t nuni_full_pages;

/* The empty pages of such threads that others gave back. */
static struct {
    pthread_mutex_t lock;
    nuni_page *first;
    atomic_size_t kept;
} nuni_spare = {.lock = PTHREAD_MUTEX_INITIALIZER};
#endif

static size_t nuni_kept(void) { return atomic_load_explicit(&nuni_all_kept, memory_order_relaxed); }

/* Gives back the memory of this thread's empty pages but `most`. */
static __attribute__((noinline)) void nuni_pool_drain(size_t most) {
    for (nuni_page *page = nuni_pool.first; nuni_pool.kept > most; page = page->next) {
        if (!page->full) continue;
        madvise(nuni_page_start(page), NUNI_PAGE, MADV_DONTNEED);
        page->full = 0;
        nuni_keep((size_t)-1);
    }
}

/* Before this thread sleeps, when no other can give back what it keeps: an eighth of the limit is
 * for all that do. */
static void nuni_pool_rest(void) {
    if (nuni_heaps) nuni_pool_drain(nuni_live_limit / 8 / NUNI_PAGE / (size_t)nuni_heaps);
}

#ifdef NUNI_TEAM
static void nuni_lent_drain(void);
#endif
#ifdef NUNI_COMPUTE
static void nuni_spare_drain(void);
#endif

/* Counts `bytes` more as held, if they are within the limit. */
static int nuni_hold(size_t bytes) {
    if (bytes > nuni_live_limit) return 0;
    if (atomic_fetch_add_explicit(&nuni_all_bytes, bytes, memory_order_relaxed) > nuni_live_limit - bytes) {
        atomic_fetch_sub_explicit(&nuni_all_bytes, bytes, memory_order_relaxed);
        return 0;
    }
    nuni_live_bytes += bytes;
    if (nuni_pool.kept && nuni_kept() > nuni_pool_room()) nuni_pool_drain(0);
#ifdef NUNI_TEAM
    if (nuni_local && nuni_kept() > nuni_pool_room()) nuni_lent_drain();
#endif
#ifdef NUNI_COMPUTE
    if (nuni_spare.kept && nuni_kept() > nuni_pool_room()) nuni_spare_drain();
#endif
    return 1;
}

/* Whether `bytes` more would be within the limit now. */
static int nuni_fits(size_t bytes) {
    return bytes <= nuni_live_limit && nuni_all_live() <= nuni_live_limit - bytes;
}

/* Has the system back the `bytes` at `at` by small pages: where it uses huge ones by itself, the
 * first byte of the heap and the first of the stack took 2 MiB each. A system without the choice
 * refuses, and may. */
#define NUNI_HUGE ((size_t)1 << 21)

static void nuni_small_pages(char *at, size_t bytes) { madvise(at, bytes, MADV_NOHUGEPAGE); }

/* The pages the first segment hands out from its small ones. A heap that outgrows them goes on
 * past NUNI_HUGE, with huge ones: a fault for each 4 KiB would take longer. */
#define NUNI_FEW 8

/* Maps a segment, aligned to its size: twice as much, less what is outside it. 0 if it cannot. */
static int nuni_map_segment(void) {
    char *at = mmap(NULL, 2 * NUNI_SEGMENT, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    if (at == MAP_FAILED) return 0;
    size_t before = (size_t)(-(uintptr_t)at & (NUNI_SEGMENT - 1));
    if (before != 0) munmap(at, before);
    munmap(at + before + NUNI_SEGMENT, NUNI_SEGMENT - before);
    if (nuni_segments == NULL) nuni_small_pages(at + before, NUNI_HUGE);
    nuni_segment *segment = (nuni_segment *)(at + before);
    segment->next = nuni_segments;
#ifdef NUNI_COMPUTE
    segment->lent = nuni_computes;
#endif
    nuni_segments = segment;
    nuni_segment_used = 1;
    return 1;
}

/* Puts `page` first in its size's list. */
static void nuni_link(nuni_page *page) {
    nuni_page **first = &nuni_sizes[page->words];
    page->prev = NULL;
    page->next = *first == &nuni_no_page ? NULL : *first;
    if (page->next != NULL) page->next->prev = page;
    *first = page;
}

static void nuni_unlink(nuni_page *page) {
    if (page->next != NULL) page->next->prev = page->prev;
    if (page->prev != NULL) page->prev->next = page->next;
    else nuni_sizes[page->words] = page->next == NULL ? &nuni_no_page : page->next;
}

#ifdef NUNI_TEAM
/* What a thread lends to those that help it (parallel.c), itself too: its pages with room, by the words of
 * their cells, and its empty ones. */
static struct {
    pthread_mutex_t lock;
    nuni_page *sizes[NUNI_SMALL + 1];
    nuni_page *empty;
    size_t kept;
    /* The bytes of the pages taken: the taker now counts them. */
    size_t taken;
} nuni_lent = {.lock = PTHREAD_MUTEX_INITIALIZER};

/* Gives back the memory of the empty pages lent. */
static __attribute__((noinline)) void nuni_lent_drain(void) {
    pthread_mutex_lock(&nuni_lent.lock);
    for (nuni_page *page = nuni_lent.empty; nuni_lent.kept > 0; page = page->next) {
        if (!page->full) continue;
        madvise(nuni_page_start(page), NUNI_PAGE, MADV_DONTNEED);
        page->full = 0;
        nuni_lent.kept--;
        atomic_fetch_sub_explicit(&nuni_all_kept, 1, memory_order_relaxed);
    }
    pthread_mutex_unlock(&nuni_lent.lock);
}

/* How many empty pages one takes together. */
#define NUNI_BATCH 16

/* A page lent for cells of `words` words, linked, or NULL. This thread's pool is then not empty, if any were
 * lent. */
static nuni_page *nuni_borrow(uint32_t words) {
    pthread_mutex_lock(&nuni_lent.lock);
    nuni_page *page = nuni_lent.sizes[words];
    if (page != NULL) {
        nuni_lent.sizes[words] = page->next;
        if (page->next != NULL) page->next->prev = NULL;
        nuni_lent.taken += NUNI_PAGE;
        nuni_live_bytes += NUNI_PAGE;
        nuni_link(page);
    } else if (nuni_pool.first == NULL) {
        for (int i = 0; i < NUNI_BATCH && nuni_lent.empty != NULL; i++) {
            nuni_page *empty = nuni_lent.empty;
            nuni_lent.empty = empty->next;
            nuni_lent.kept -= empty->full;
            nuni_pool.kept += empty->full;
            empty->next = nuni_pool.first;
            nuni_pool.first = empty;
        }
    }
    pthread_mutex_unlock(&nuni_lent.lock);
    return page;
}
#endif

#ifdef NUNI_COMPUTE
/* Gives back the memory of the spare pages. */
static __attribute__((noinline)) void nuni_spare_drain(void) {
    pthread_mutex_lock(&nuni_spare.lock);
    for (nuni_page *page = nuni_spare.first; nuni_spare.kept > 0; page = page->next) {
        if (!page->full) continue;
        madvise(nuni_page_start(page), NUNI_PAGE, MADV_DONTNEED);
        page->full = 0;
        nuni_spare.kept--;
        atomic_fetch_sub_explicit(&nuni_all_kept, 1, memory_order_relaxed);
    }
    pthread_mutex_unlock(&nuni_spare.lock);
}

/* Whether `page`, empty and out of its list, is of a computer and this thread is none: it then goes back. */
static int nuni_page_returns(nuni_page *page) {
    if (nuni_computes || !((nuni_segment *)((uintptr_t)page & ~(NUNI_SEGMENT - 1)))->lent) return 0;
    page->full = nuni_spare.kept < NUNI_POOL && nuni_kept() < nuni_pool_room();
    if (!page->full) madvise(nuni_page_start(page), NUNI_PAGE, MADV_DONTNEED);
    pthread_mutex_lock(&nuni_spare.lock);
    if (page->full) {
        nuni_spare.kept++;
        atomic_fetch_add_explicit(&nuni_all_kept, 1, memory_order_relaxed);
    }
    page->next = nuni_spare.first;
    nuni_spare.first = page;
    pthread_mutex_unlock(&nuni_spare.lock);
    return 1;
}

/* Takes some spare pages into this computer's pool. */
static void nuni_take_spare(void) {
    pthread_mutex_lock(&nuni_spare.lock);
    for (int i = 0; i < NUNI_BATCH && nuni_spare.first != NULL; i++) {
        nuni_page *page = nuni_spare.first;
        nuni_spare.first = page->next;
        nuni_spare.kept -= page->full;
        nuni_pool.kept += page->full;
        page->next = nuni_pool.first;
        nuni_pool.first = page;
    }
    pthread_mutex_unlock(&nuni_spare.lock);
}
#else
#define nuni_computes 0
#endif

/* An empty page for cells of `words` words, linked, or one that was lent. */
static nuni_page *nuni_new_page(uint32_t words) {
#ifdef NUNI_TEAM
    if (nuni_local && !nuni_computes) {
        nuni_page *lent = nuni_borrow(words);
        if (lent != NULL) return lent;
    }
#endif
#ifdef NUNI_COMPUTE
    if (nuni_computes && nuni_pool.first == NULL) nuni_take_spare();
#endif
    if (!nuni_hold(NUNI_PAGE)) nuni_out_of_memory();
    nuni_page *page = nuni_pool.first;
    if (page != NULL) {
        nuni_pool.first = page->next;
        if (page->full) nuni_keep((size_t)-1);
    } else {
        if (nuni_segment_used == NUNI_PAGES && !nuni_map_segment()) nuni_out_of_memory();
        if (nuni_segment_used == NUNI_FEW && nuni_segments->next == NULL) nuni_segment_used = NUNI_HUGE / NUNI_PAGE;
        page = &nuni_segments->pages[nuni_segment_used++];
    }
    char *start = nuni_page_start(page);
    /* Pages start their cells at different offsets, so as not to share cache sets. */
    *page = (nuni_page){
        .fresh = start + (uintptr_t)start / NUNI_PAGE % 16 * 64,
        .end = start + NUNI_PAGE,
        .words = words,
    };
    nuni_link(page);
    return page;
}

/* The next cell of `page` never used yet, or none. */
static inline nuni_cell *nuni_fresh_cell(nuni_page *page) {
    size_t size = page->words * sizeof(nuni_w);
    nuni_cell *cell = (nuni_cell *)page->fresh;
    if (page->fresh + size > page->end) return NULL;
    page->fresh += size;
    page->used++;
    return cell;
}

/* A cell of `words` words when the size's first page has none free. */
static __attribute__((noinline)) void *nuni_find_cell(uint32_t words) {
    for (;;) {
        nuni_page *page = nuni_sizes[words];
        if (page == &nuni_no_page) page = nuni_new_page(words);
        nuni_cell *cell = page->free;
        if (cell != NULL) {
            page->free = cell->next;
            page->used++;
            return cell;
        }
        cell = nuni_fresh_cell(page);
        if (cell != NULL) return cell;
        page->full = 1;
#ifdef NUNI_COMPUTE
        nuni_full_pages++;
#endif
        nuni_unlink(page);
    }
}

/* How many empty pages keep their memory now: called once per page emptied. */
static size_t nuni_pool_limit(void) {
    NUNI_OWN size_t emptied, before, now;
    size_t held = nuni_live_bytes / NUNI_PAGE + 1;
    if (held > now) now = held;
    if (++emptied == NUNI_LATELY) {
        emptied = 0;
        before = now;
        now = held;
    }
    size_t most = before > now ? before : now;
    return most > NUNI_POOL ? most : NUNI_POOL;
}

/* Takes `page`, which is empty, out of its size's list. */
static void nuni_page_retire(nuni_page *page) {
    nuni_unlink(page);
    nuni_unhold(NUNI_PAGE);
#ifdef NUNI_COMPUTE
    if (nuni_page_returns(page)) return;
#endif
    page->full = nuni_pool.kept < nuni_pool_limit() && nuni_kept() < nuni_pool_room();
    if (page->full) nuni_keep(1);
    else madvise(nuni_page_start(page), NUNI_PAGE, MADV_DONTNEED);
    page->next = nuni_pool.first;
    nuni_pool.first = page;
}

/* A page that was full, or is now empty, after a cell of it was freed. The last page of a size
 * stays, so that allocating and freeing one object does not take and return a page. */
static __attribute__((noinline)) void nuni_page_freed(nuni_page *page) {
    if (page->full) {
        page->full = 0;
        nuni_link(page);
#ifdef NUNI_COMPUTE
        nuni_full_pages--;
#endif
    }
    if (page->used == 0 && (page->next != NULL || page->prev != NULL)) nuni_page_retire(page);
}

/* The bytes the C library holds for `p`: glibc's chunk, the usable bytes and the size word
 * before them. */
static size_t nuni_held(void *p) { return malloc_usable_size(p) + sizeof(size_t); }

/* Counts the rest of what the C library holds for `p`, asked for `bytes`, which are counted. */
static void nuni_hold_rest(void *p, size_t bytes) {
    size_t more = nuni_held(p) - bytes;
    nuni_live_bytes += more;
    atomic_fetch_add_explicit(&nuni_all_bytes, more, memory_order_relaxed);
}

static __attribute__((noinline)) void *nuni_alloc_large(size_t bytes) {
    void *p = nuni_hold(bytes) ? malloc(bytes) : NULL;
    if (p == NULL) nuni_out_of_memory();
    nuni_hold_rest(p, bytes);
    nuni_large_objects++;
    return p;
}

/* The objects of several threads: each is of the C library, which any thread may give it back to. */
static atomic_size_t nuni_shared_objects;

static nuni_w nuni_shared_obj(uint8_t kind, uint8_t tag, uint8_t scan, size_t fields) {
    size_t bytes = (1 + fields) * sizeof(nuni_w);
    nuni_hdr *h = atomic_fetch_add(&nuni_all_bytes, bytes) <= nuni_live_limit - bytes ? malloc(bytes) : NULL;
    if (h == NULL) nuni_out_of_memory();
    atomic_fetch_add_explicit(&nuni_all_bytes, nuni_held(h) - bytes, memory_order_relaxed);
    atomic_fetch_add_explicit(&nuni_shared_objects, 1, memory_order_relaxed);
    *h = (nuni_hdr){.rc = -1, .tag = tag, .scan = scan, .kind = kind, .large = 2};
    return (nuni_w)h;
}

static void nuni_cell_ends(void *p);

static __attribute__((noinline)) void nuni_free_large(void *p) {
    if (NUNI_LARGE((nuni_hdr *)p) == 2) {
        if (((nuni_hdr *)p)->kind == NUNI_CLOSURE) nuni_cell_ends(p);
        atomic_fetch_sub_explicit(&nuni_all_bytes, nuni_held(p), memory_order_relaxed);
        atomic_fetch_sub_explicit(&nuni_shared_objects, 1, memory_order_relaxed);
        free(p);
        return;
    }
    nuni_unhold(nuni_held(p));
    nuni_large_objects--;
    free(p);
}

/* The C library can extend a large, uniquely owned buffer without copying
 * its prefix. Replace its charge just as for a free and allocation. */
static nuni_w nuni_resize_buffer(nuni_w buffer, size_t bytes) {
    void *old = (void *)buffer;
    nuni_unhold(nuni_held(old));
    if (!nuni_hold(bytes)) nuni_out_of_memory();
    void *next = realloc(old, bytes);
    if (next == NULL) nuni_out_of_memory();
    nuni_hold_rest(next, bytes);
    return (nuni_w)next;
}

/* Whether an object of `words` words is a cell of a page. */
#ifdef __SANITIZE_ADDRESS__
#define NUNI_IS_SMALL(words) ((void)(words), 0)
#else
#define NUNI_IS_SMALL(words) ((words) <= NUNI_SMALL)
#endif

static inline nuni_w nuni_obj(uint8_t kind, uint8_t tag, uint8_t scan, size_t fields) {
    size_t words = 1 + fields;
    int small = NUNI_IS_SMALL(words);
    nuni_hdr *h;
    if (small) {
        nuni_page *page = nuni_sizes[words];
        nuni_cell *cell = page->free;
        if (__builtin_expect(cell != NULL, 1)) {
            page->free = cell->next;
            page->used++;
            h = (nuni_hdr *)cell;
        } else {
            h = nuni_find_cell((uint32_t)words);
        }
    } else {
        h = nuni_alloc_large(words * sizeof(nuni_w));
    }
    /* Its maker's reference. */
    *h = (nuni_hdr){.rc = 1, .tag = tag, .scan = scan, .kind = kind, .large = (uint8_t)(!small | nuni_local)};
    return (nuni_w)h;
}

static inline void nuni_free(nuni_hdr *h) {
    if (__builtin_expect(NUNI_LARGE(h), 0)) {
        nuni_free_large(h);
        return;
    }
    nuni_page *page = nuni_page_of(h);
    nuni_cell *cell = (nuni_cell *)h;
    cell->next = page->free;
    page->free = cell;
    if (__builtin_expect(--page->used == 0 || page->full, 0)) nuni_page_freed(page);
}

/* The objects not yet freed: counted by walking every page, for the checks at exit and the
 * runtime's tests. */
static size_t nuni_live_objects(void) {
    size_t n = nuni_large_objects;
    for (nuni_segment *s = nuni_segments; s != NULL; s = s->next)
        for (size_t i = 1; i < (s == nuni_segments ? nuni_segment_used : NUNI_PAGES); i++) n += s->pages[i].used;
    return n;
}

/* Gives back this thread's heap, in which nothing is live. */
static void nuni_heap_end(void) {
#ifdef NUNI_COMPUTE
    for (size_t i = 0; i <= NUNI_SMALL; i++)
        while (nuni_sizes[i] != &nuni_no_page) nuni_page_retire(nuni_sizes[i]);
#endif
    for (nuni_segment *s = nuni_segments, *next; s != NULL; s = next) {
        next = s->next;
        munmap(s, NUNI_SEGMENT);
    }
    nuni_segments = NULL;
    nuni_keep(-nuni_pool.kept);
    nuni_unhold(nuni_live_bytes);
}

/* A constructor or record of `fields` fields, the first `scan` pointer-like. */
static inline nuni_w nuni_con(uint8_t tag, uint8_t scan, size_t fields) {
    return nuni_obj(NUNI_CON, tag, scan, fields);
}

/* An object taken apart (Low's `take`, `reuse` and `free`): `v` is an object, not an immediate,
 * and a token its memory if no one else held it, or 0. */
static inline int nuni_unique(nuni_w v) { return nuni_rc(v) == 1; }

/* Whether pointer-like `v` is an object with one reference. */
static inline int64_t nuni_sole(nuni_w v) { return !(v & 1) && nuni_unique(v); }

/* Drops a reference to `v` that is not its last, unless another thread has just dropped the rest. */
static inline void nuni_unshare(nuni_w v) {
    if (NUNI_MOSTLY(nuni_rc(v) > 0)) NUNI_H(v)->rc--;
    else if (!NUNI_MOSTLY(nuni_rc(v) == 0)) nuni_drop_shared(v);
}

/* Makes the header of token `v`, a constructor's, that of another. */
static inline void nuni_reuse(nuni_w v, uint8_t tag, uint8_t scan) {
    NUNI_H(v)->tag = tag;
    NUNI_H(v)->scan = scan;
}

static inline void nuni_free_token(nuni_w token) {
    if (token) nuni_free(NUNI_H(token));
}

/* A closure of `info`'s code with room for `captures` captures, the first `scan`
 * pointer-like. */
static inline nuni_w nuni_closure(const nuni_info *info, uint8_t scan, size_t captures) {
    nuni_w c = nuni_obj(NUNI_CLOSURE, 0, scan, 1 + captures);
    NUNI_F(c)[0] = (nuni_w)info;
    return c;
}

/* `items`, an array of `*cap` items of `size` bytes each, full, grown: for the runtime's own
 * stacks, outside the live count, in the runtime's eighth of memory. They hold a word per
 * top-level value and a word per object waiting to be freed, which stays counted until it is;
 * those are a structure's pending branches, for a list, whose head goes first, a few (rc.c). */
static void *nuni_grow(void *items, size_t *cap, size_t size) {
    *cap = *cap ? 2 * *cap : 64;
    items = realloc(items, *cap * size);
    if (items == NULL) nuni_out_of_memory();
    return items;
}
