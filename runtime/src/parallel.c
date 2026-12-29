/* A list mapped by all cores (List.parallelMap; docs/parallel.md). A part of programs that use it.
 *
 * The thread that asks for it, the owner, cuts the list into parts, and it and its helpers each take
 * the next part until none is left. It waits for all, so what it holds stays:
 *
 * - Meanwhile each thread counts only the objects it makes, which are marked (NUNI_LOCAL). All others
 *   have a count of 0 for it (nuni_rc), as constants do: nobody changes or frees them.
 * - A helper has a heap of its own, with pages the owner lends. When it is done only its results are
 *   there, and the owner takes the pages.
 * - Results may refer to what was there before, which nobody counted. Each thread goes through those it
 *   made, takes the marks away and lists such references, and the owner counts them.
 *
 * Whatever others can see of a part waits until those before it are done (nuni_turn), so it comes in
 * the order one thread would have it. Parts are taken in order: those before it have begun. */

/* A mark for a moment only, of an object held more than once: gone through already. */
#define NUNI_SEEN 8

/* Parts of a list for each thread: more share uneven work better, and cost more to put together. */
#define NUNI_PARTS 8

/* A heap on its way to another thread. */
typedef struct {
    struct {
        nuni_page *first, *last;
    } sizes[NUNI_SMALL + 1];
    nuni_segment *segments, *last;
    nuni_page *empty, *last_empty;
    size_t kept, live_bytes, large_objects, stuck;
} nuni_estate;

/* Leaves this thread's heap in `e`, and the thread with an empty one. */
static void nuni_heap_leave(nuni_estate *e) {
    *e = (nuni_estate){.segments = nuni_segments, .live_bytes = nuni_live_bytes, .large_objects = nuni_large_objects,
                       .stuck = nuni_stuck};
    /* Those of its pages never handed out are empty ones without memory. */
    for (nuni_segment *s = nuni_segments; s != NULL; s = s->next) {
        for (size_t i = 1; i < NUNI_PAGES; i++) {
            if (s->pages[i].words != 0) continue;
            s->pages[i].next = nuni_pool.first;
            nuni_pool.first = &s->pages[i];
        }
        e->last = s;
    }
    e->empty = nuni_pool.first;
    e->kept = nuni_pool.kept;
    for (nuni_page *page = e->empty; page != NULL; page = page->next) e->last_empty = page;
    for (size_t i = 0; i <= NUNI_SMALL; i++) {
        if (nuni_sizes[i] == &nuni_no_page) continue;
        e->sizes[i].first = nuni_sizes[i];
        for (nuni_page *page = nuni_sizes[i]; page != NULL; page = page->next) e->sizes[i].last = page;
    }
    nuni_heap_start();
    nuni_segments = NULL;
    nuni_segment_used = NUNI_PAGES;
    nuni_pool.first = NULL;
    nuni_pool.kept = nuni_live_bytes = nuni_large_objects = nuni_stuck = 0;
}

/* Puts the pages from `first` to `last`, of cells of `words` words, before this thread's. */
static void nuni_link_all(size_t words, nuni_page *first, nuni_page *last) {
    nuni_page *before = nuni_sizes[words] == &nuni_no_page ? NULL : nuni_sizes[words];
    last->next = before;
    if (before != NULL) before->prev = last;
    nuni_sizes[words] = first;
}

/* Makes the heap `e` a part of this thread's. */
static void nuni_heap_take(nuni_estate *e) {
    for (size_t i = 0; i <= NUNI_SMALL; i++)
        if (e->sizes[i].first != NULL) nuni_link_all(i, e->sizes[i].first, e->sizes[i].last);
    if (e->segments != NULL) {
        /* The first segment stays the one pages are handed out from. */
        nuni_segment **at = nuni_segments == NULL ? &nuni_segments : &nuni_segments->next;
        e->last->next = *at;
        *at = e->segments;
    }
    if (e->empty != NULL) {
        e->last_empty->next = nuni_pool.first;
        nuni_pool.first = e->empty;
    }
    nuni_pool.kept += e->kept;
    nuni_live_bytes += e->live_bytes;
    nuni_large_objects += e->large_objects;
    nuni_stuck += e->stuck;
}

/* Lends this thread's pages with room and its empty ones. */
static void nuni_lend(void) {
    for (size_t i = 0; i <= NUNI_SMALL; i++) {
        nuni_lent.sizes[i] = nuni_sizes[i] == &nuni_no_page ? NULL : nuni_sizes[i];
        nuni_sizes[i] = &nuni_no_page;
    }
    nuni_lent.empty = nuni_pool.first;
    nuni_lent.kept = nuni_pool.kept;
    nuni_lent.taken = 0;
    nuni_pool.first = NULL;
    nuni_pool.kept = 0;
}

/* Takes back what nobody borrowed. */
static void nuni_lend_end(void) {
    for (size_t i = 0; i <= NUNI_SMALL; i++) {
        nuni_page *rest = nuni_lent.sizes[i], *own = nuni_sizes[i];
        if (rest == NULL) continue;
        if (own == &nuni_no_page) {
            nuni_sizes[i] = rest;
            continue;
        }
        /* Its own are few. */
        while (own->next != NULL) own = own->next;
        own->next = rest;
        rest->prev = own;
    }
    nuni_page **end = &nuni_pool.first;
    while (*end != NULL) end = &(*end)->next;
    *end = nuni_lent.empty;
    nuni_pool.kept += nuni_lent.kept;
    nuni_live_bytes -= nuni_lent.taken;
}

/* How often the owner looks whether the last has left before it sleeps, some 10 µs. */
#define NUNI_LOOKS 400

/* How many references one thread counts at a time. */
#define NUNI_RANGE 4096

typedef struct {
    nuni_w *items;
    size_t len, cap;
} nuni_words;

/* What a thread of the team leaves: its heap, if it is a helper that has been there, and the references
 * to what was there before in its results. */
typedef struct {
    nuni_estate heap;
    int left;
    nuni_words held;
} nuni_member;

static void nuni_words_add(nuni_words *w, nuni_w v) {
    if (w->len == w->cap) w->items = nuni_grow(w->items, &w->cap, sizeof *w->items);
    w->items[w->len++] = v;
}

static struct {
    pthread_mutex_t lock;
    /* There is a step; the last helper has left; the parts before one are done. */
    pthread_cond_t wake, left, turn;
    /* The threads there are besides the owner, and whether the system refused more. */
    int helpers, refused;
    /* What the owner is 0 of. */
    nuni_member *members;
    /* Whether to join in, how many have, and the number of the step. */
    atomic_int open, inside;
    atomic_ullong round;
    /* The step, how many parts it has, and the next to be taken. */
    void (*step)(int me);
    int64_t parts;
    atomic_llong next;
    /* Of the mapping: what is called, for how many elements, what each part gave, and whether it is
     * done; all before `first` are. */
    nuni_w work;
    int64_t size, last;
    nuni_w *made;
    uint8_t *done;
    int64_t first;
    int waiting;
} nuni_team = {PTHREAD_MUTEX_INITIALIZER, PTHREAD_COND_INITIALIZER, PTHREAD_COND_INITIALIZER, PTHREAD_COND_INITIALIZER};

/* The part of the list this thread makes, counted from 1. */
NUNI_OWN int64_t nuni_part;

static void nuni_turn(void) {
    if (nuni_part <= 1) return;
    pthread_mutex_lock(&nuni_team.lock);
    nuni_team.waiting++;
    while (nuni_team.first < nuni_part - 1) pthread_cond_wait(&nuni_team.turn, &nuni_team.lock);
    nuni_team.waiting--;
    pthread_mutex_unlock(&nuni_team.lock);
}

/* The next part of the step, or -1. */
static int64_t nuni_team_next(void) {
    if (atomic_load_explicit(&nuni_team.next, memory_order_relaxed) >= nuni_team.parts) return -1;
    int64_t part = atomic_fetch_add(&nuni_team.next, 1);
    return part < nuni_team.parts ? part : -1;
}

/* Wakes two helpers if there are parts for them. Each wakes two more: so all are there soon, and few are
 * woken for what is done before they come. */
static void nuni_team_wake(void) {
    for (int64_t i = 0; i < 2 && atomic_load(&nuni_team.next) + i + 1 < nuni_team.parts; i++)
        pthread_cond_signal(&nuni_team.wake);
}

static void nuni_look_again(void) {
#if defined(__x86_64__) || defined(__i386__)
    __builtin_ia32_pause();
#endif
}

/* Runs `step` on all threads that come in time, this one among them, until its `parts` are done. */
static void nuni_team_run(void (*step)(int me), int64_t parts) {
    pthread_mutex_lock(&nuni_team.lock);
    nuni_team.step = step;
    nuni_team.parts = parts;
    nuni_team.next = 0;
    nuni_team.round++;
    nuni_team.open = 1;
    pthread_mutex_unlock(&nuni_team.lock);
    nuni_team_wake();
    step(0);
    pthread_mutex_lock(&nuni_team.lock);
    nuni_team.open = 0;
    pthread_mutex_unlock(&nuni_team.lock);
    for (int i = 0; i < NUNI_LOOKS && nuni_team.inside; i++) nuni_look_again();
    pthread_mutex_lock(&nuni_team.lock);
    while (nuni_team.inside) pthread_cond_wait(&nuni_team.left, &nuni_team.lock);
    pthread_mutex_unlock(&nuni_team.lock);
}

/* Making the list. */

/* Takes the marks from what `made` reaches, and adds to `held` each reference to what was there before. */
static void nuni_find_held(nuni_words *made, nuni_words *held) {
    nuni_trail t = {0};
    nuni_words seen = {0};
    for (size_t i = 0; i < made->len; i++) {
        nuni_trail_add(&t, &made->items[i], 1, 1);
        for (nuni_w *at; (at = nuni_trail_next(&t));) {
            if (*at & 1) continue;
            nuni_hdr *h = NUNI_H(*at);
            if (h->large & NUNI_SEEN) continue;
            if (!(h->large & NUNI_LOCAL)) {
#ifdef __SANITIZE_THREAD__
                /* The one that asked counts it meanwhile (compute.c). Whether it is 0 never changes. */
                if (!nuni_computes)
#endif
                    if (__atomic_load_n(&h->rc, __ATOMIC_RELAXED) == 0) continue;
                nuni_words_add(held, *at);
                continue;
            }
            h->large &= (uint8_t)~NUNI_LOCAL;
            if (h->rc != 1) {
                h->large |= NUNI_SEEN;
                nuni_words_add(&seen, *at);
            }
            nuni_trail_into(&t, *at);
        }
    }
    for (size_t i = 0; i < seen.len; i++) NUNI_H(seen.items[i])->large &= (uint8_t)~NUNI_SEEN;
    free(seen.items);
    free(t.items);
}

static void nuni_make_step(int me) {
    nuni_member *m = &nuni_team.members[me];
    nuni_words made = {0};
    nuni_local = NUNI_LOCAL;
    for (int64_t part; (part = nuni_team_next()) >= 0;) {
        int64_t start = part * nuni_team.size / nuni_team.parts;
        const nuni_w args[2] = {(nuni_w)start, (nuni_w)((part + 1) * nuni_team.size / nuni_team.parts - start)};
        nuni_part = part + 1;
        nuni_team.made[part] = nuni_apply(nuni_team.work, 2, args);
        nuni_part = 0;
        nuni_words_add(&made, nuni_team.made[part]);
        pthread_mutex_lock(&nuni_team.lock);
        nuni_team.done[part] = 1;
        while (nuni_team.first < nuni_team.parts && nuni_team.done[nuni_team.first]) nuni_team.first++;
        if (nuni_team.waiting) pthread_cond_broadcast(&nuni_team.turn);
        pthread_mutex_unlock(&nuni_team.lock);
    }
    nuni_local = 0;
    nuni_find_held(&made, &m->held);
    free(made.items);
    if (me == 0) return;
    nuni_heap_leave(&m->heap);
    m->left = 1;
}

/* Counting what results hold. */

/* The room of the ranges what `m` holds takes. */
static size_t nuni_whole_ranges(const nuni_member *m) {
    return (m->held.len + NUNI_RANGE - 1) / NUNI_RANGE * NUNI_RANGE;
}

static void nuni_held_step(int me) {
    (void)me;
    for (int64_t part; (part = nuni_team_next()) >= 0;) {
        nuni_member *m = nuni_team.members;
        size_t from = (size_t)part * NUNI_RANGE;
        while (from >= nuni_whole_ranges(m)) from -= nuni_whole_ranges(m++);
        for (size_t i = from; i < m->held.len && i < from + NUNI_RANGE; i++) {
            int32_t *rc = &NUNI_H(m->held.items[i])->rc, now = __atomic_load_n(rc, __ATOMIC_RELAXED);
            /* One of several threads, or near the last count, is for the owner. */
            if (now < 0 || now > INT32_MAX / 2) continue;
            __atomic_fetch_add(rc, 1, __ATOMIC_RELAXED);
            m->held.items[i] = NUNI_EMPTY;
        }
    }
}

/* Counts the references in all results to what was there before. */
static void nuni_count_held(void) {
    size_t all = 0;
    for (int i = 0; i <= nuni_team.helpers; i++) all += nuni_whole_ranges(&nuni_team.members[i]);
    if (all > 2 * NUNI_RANGE) nuni_team_run(nuni_held_step, (int64_t)(all / NUNI_RANGE));
    for (int i = 0; i <= nuni_team.helpers; i++) {
        nuni_words *held = &nuni_team.members[i].held;
        for (size_t k = 0; k < held->len; k++) nuni_dup(held->items[k]);
        free(held->items);
        *held = (nuni_words){0};
    }
}

/* Threads that run the program's functions. */

typedef struct {
    char *guard;
    void *signal_stack;
    void (*run)(int me);
    int me;
} nuni_deep;

static void *nuni_deep_thread(void *arg) {
    nuni_cells_expect_shared();
    nuni_deep with = *(nuni_deep *)arg;
    free(arg);
    nuni_guard = with.guard;
    nuni_heap_start();
    nuni_use_signal_stack(with.signal_stack);
    with.run(with.me);
    return NULL;
}

/* Starts a thread that runs `run`, which never ends, with as large a stack as the first: 0 if the system refuses. */
static int nuni_start_deep(void (*run)(int me), int me) {
    sigset_t outside, before;
    /* Signals from outside are the first thread's. */
    sigfillset(&outside);
    sigdelset(&outside, SIGSEGV);
    sigdelset(&outside, SIGBUS);
    sigdelset(&outside, SIGFPE);
    sigdelset(&outside, SIGILL);
    sigdelset(&outside, SIGABRT);
    size_t stack = NUNI_STACK_BYTES;
    nuni_deep *with = nuni_need(malloc(sizeof *with));
    *with = (nuni_deep){nuni_map_stack(&stack), nuni_map_signal_stack(), run, me};
    pthread_attr_t attr;
    pthread_t thread;
    if (with->guard && with->signal_stack != MAP_FAILED && pthread_attr_init(&attr) == 0) {
        pthread_sigmask(SIG_SETMASK, &outside, &before);
        int runs = pthread_attr_setstack(&attr, with->guard + NUNI_GUARD, stack) == 0 &&
                   pthread_create(&thread, &attr, nuni_deep_thread, with) == 0;
        pthread_sigmask(SIG_SETMASK, &before, NULL);
        pthread_attr_destroy(&attr);
        if (runs) {
            pthread_detach(thread);
            return 1;
        }
    }
    if (with->guard) munmap(with->guard, NUNI_GUARD + stack);
    if (with->signal_stack != MAP_FAILED) munmap(with->signal_stack, NUNI_SIGNAL_STACK);
    free(with);
    return 0;
}

/* What helper `me` does. */
static void nuni_help(int me) {
    for (unsigned long long round = 0;;) {
        pthread_mutex_lock(&nuni_team.lock);
        while (!nuni_team.open || nuni_team.round == round) pthread_cond_wait(&nuni_team.wake, &nuni_team.lock);
        round = nuni_team.round;
        int joins = nuni_team.next < nuni_team.parts;
        if (joins) nuni_team.inside++;
        pthread_mutex_unlock(&nuni_team.lock);
        if (!joins) continue;
        nuni_team_wake();
        nuni_team.step(me);
        pthread_mutex_lock(&nuni_team.lock);
        if (--nuni_team.inside == 0) pthread_cond_signal(&nuni_team.left);
        pthread_mutex_unlock(&nuni_team.lock);
    }
}

/* Starts helpers until there are `most`, or the system refuses. */
static void nuni_team_start(int most) {
    if (nuni_team.helpers == most || nuni_team.refused) return;
    if (!nuni_team.members) nuni_team.members = nuni_need(calloc((size_t)most + 1, sizeof *nuni_team.members));
    while (nuni_team.helpers < most && !nuni_team.refused) {
        if (nuni_start_deep(nuni_help, nuni_team.helpers + 1)) nuni_team.helpers++;
        else nuni_team.refused = 1;
    }
}

/* Calls `work`, borrowed, for the parts of a list of `size` elements: with the number of its first and how many
 * it has. How many parts, each for nuni_list_part to take once; or 0, having done nothing. */
static int64_t nuni_list_parts(int64_t size, nuni_w work) {
    /* A server's requests have the cores, and what a circle of top-level values computes is not there yet. */
    if (size < 2 || nuni_local || nuni_circular || nuni_host.core || nuni_host.spread || nuni_servers) return 0;
    int cores = nuni_core_count();
    if (cores < 2) return 0;
    nuni_cells_share();
    nuni_team_start(cores - 1);
    if (nuni_team.helpers == 0) return 0;
    int64_t parts = NUNI_PARTS * (nuni_team.helpers + 1);
    if (parts > size) parts = size;
    nuni_team.work = work;
    nuni_team.size = size;
    nuni_team.last = parts - 1;
    nuni_team.first = 0;
    nuni_team.made = nuni_need(calloc((size_t)parts, sizeof *nuni_team.made));
    nuni_team.done = nuni_need(calloc((size_t)parts, 1));

    nuni_lend();
    nuni_team_run(nuni_make_step, parts);
    nuni_lend_end();
    for (int i = 1; i <= nuni_team.helpers; i++) {
        nuni_member *m = &nuni_team.members[i];
        if (m->left) nuni_heap_take(&m->heap);
        m->left = 0;
    }
    nuni_count_held();
    free(nuni_team.done);
    return parts;
}

/* What part `part` gave, which is taken once; the last of all last. */
static nuni_w nuni_list_part(int64_t part) {
    nuni_w made = nuni_team.made[part];
    if (part == nuni_team.last) free(nuni_team.made);
    return made;
}
