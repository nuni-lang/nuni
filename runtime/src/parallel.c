/* A list mapped by all cores (List.parallelMap; docs/parallel.md). A part of programs that use it.
 *
 * The thread that asks for it, the owner, cuts the list into parts, and it and its helpers each take
 * the next part until none is left. It waits for all, so what it holds stays:
 *
 * - Meanwhile each thread counts only the objects it makes, which are marked (ELMX_LOCAL). All others
 *   have a count of 0 for it (elmx_rc), as constants do: nobody changes or frees them.
 * - A helper has a heap of its own, with pages the owner lends. When it is done only its results are
 *   there, and the owner takes the pages.
 * - Results may refer to what was there before, which nobody counted. Each thread goes through those it
 *   made, takes the marks away and lists such references, and the owner counts them.
 *
 * Whatever others can see of a part waits until those before it are done (elmx_turn), so it comes in
 * the order one thread would have it. Parts are taken in order: those before it have begun. */

/* A mark for a moment only, of an object held more than once: gone through already. */
#define ELMX_SEEN 8

/* Parts of a list for each thread: more share uneven work better, and cost more to put together. */
#define ELMX_PARTS 8

/* A heap on its way to another thread. */
typedef struct {
    struct {
        elmx_page *first, *last;
    } sizes[ELMX_SMALL + 1];
    elmx_segment *segments, *last;
    elmx_page *empty, *last_empty;
    size_t kept, live_bytes, large_objects, stuck;
} elmx_estate;

/* Leaves this thread's heap in `e`, and the thread with an empty one. */
static void elmx_heap_leave(elmx_estate *e) {
    *e = (elmx_estate){.segments = elmx_segments, .live_bytes = elmx_live_bytes, .large_objects = elmx_large_objects,
                       .stuck = elmx_stuck};
    /* Those of its pages never handed out are empty ones without memory. */
    for (elmx_segment *s = elmx_segments; s != NULL; s = s->next) {
        for (size_t i = 1; i < ELMX_PAGES; i++) {
            if (s->pages[i].words != 0) continue;
            s->pages[i].next = elmx_pool.first;
            elmx_pool.first = &s->pages[i];
        }
        e->last = s;
    }
    e->empty = elmx_pool.first;
    e->kept = elmx_pool.kept;
    for (elmx_page *page = e->empty; page != NULL; page = page->next) e->last_empty = page;
    for (size_t i = 0; i <= ELMX_SMALL; i++) {
        if (elmx_sizes[i] == &elmx_no_page) continue;
        e->sizes[i].first = elmx_sizes[i];
        for (elmx_page *page = elmx_sizes[i]; page != NULL; page = page->next) e->sizes[i].last = page;
    }
    elmx_heap_start();
    elmx_segments = NULL;
    elmx_segment_used = ELMX_PAGES;
    elmx_pool.first = NULL;
    elmx_pool.kept = elmx_live_bytes = elmx_large_objects = elmx_stuck = 0;
}

/* Puts the pages from `first` to `last`, of cells of `words` words, before this thread's. */
static void elmx_link_all(size_t words, elmx_page *first, elmx_page *last) {
    elmx_page *before = elmx_sizes[words] == &elmx_no_page ? NULL : elmx_sizes[words];
    last->next = before;
    if (before != NULL) before->prev = last;
    elmx_sizes[words] = first;
}

/* Makes the heap `e` a part of this thread's. */
static void elmx_heap_take(elmx_estate *e) {
    for (size_t i = 0; i <= ELMX_SMALL; i++)
        if (e->sizes[i].first != NULL) elmx_link_all(i, e->sizes[i].first, e->sizes[i].last);
    if (e->segments != NULL) {
        /* The first segment stays the one pages are handed out from. */
        elmx_segment **at = elmx_segments == NULL ? &elmx_segments : &elmx_segments->next;
        e->last->next = *at;
        *at = e->segments;
    }
    if (e->empty != NULL) {
        e->last_empty->next = elmx_pool.first;
        elmx_pool.first = e->empty;
    }
    elmx_pool.kept += e->kept;
    elmx_live_bytes += e->live_bytes;
    elmx_large_objects += e->large_objects;
    elmx_stuck += e->stuck;
}

/* Lends this thread's pages with room and its empty ones. */
static void elmx_lend(void) {
    for (size_t i = 0; i <= ELMX_SMALL; i++) {
        elmx_lent.sizes[i] = elmx_sizes[i] == &elmx_no_page ? NULL : elmx_sizes[i];
        elmx_sizes[i] = &elmx_no_page;
    }
    elmx_lent.empty = elmx_pool.first;
    elmx_lent.kept = elmx_pool.kept;
    elmx_lent.taken = 0;
    elmx_pool.first = NULL;
    elmx_pool.kept = 0;
}

/* Takes back what nobody borrowed. */
static void elmx_lend_end(void) {
    for (size_t i = 0; i <= ELMX_SMALL; i++) {
        elmx_page *rest = elmx_lent.sizes[i], *own = elmx_sizes[i];
        if (rest == NULL) continue;
        if (own == &elmx_no_page) {
            elmx_sizes[i] = rest;
            continue;
        }
        /* Its own are few. */
        while (own->next != NULL) own = own->next;
        own->next = rest;
        rest->prev = own;
    }
    elmx_page **end = &elmx_pool.first;
    while (*end != NULL) end = &(*end)->next;
    *end = elmx_lent.empty;
    elmx_pool.kept += elmx_lent.kept;
    elmx_live_bytes -= elmx_lent.taken;
}

/* How often the owner looks whether the last has left before it sleeps, some 10 µs. */
#define ELMX_LOOKS 400

/* How many references one thread counts at a time. */
#define ELMX_RANGE 4096

typedef struct {
    elmx_w *items;
    size_t len, cap;
} elmx_words;

/* What a thread of the team leaves: its heap, if it is a helper that has been there, and the references
 * to what was there before in its results. */
typedef struct {
    elmx_estate heap;
    int left;
    elmx_words held;
} elmx_member;

static void elmx_words_add(elmx_words *w, elmx_w v) {
    if (w->len == w->cap) w->items = elmx_grow(w->items, &w->cap, sizeof *w->items);
    w->items[w->len++] = v;
}

static struct {
    pthread_mutex_t lock;
    /* There is a step; the last helper has left; the parts before one are done. */
    pthread_cond_t wake, left, turn;
    /* The threads there are besides the owner, and whether the system refused more. */
    int helpers, refused;
    /* What the owner is 0 of. */
    elmx_member *members;
    /* Whether to join in, how many have, and the number of the step. */
    atomic_int open, inside;
    atomic_ullong round;
    /* The step, how many parts it has, and the next to be taken. */
    void (*step)(int me);
    int64_t parts;
    atomic_llong next;
    /* Of the mapping: what is called, for how many elements, what each part gave, and whether it is
     * done; all before `first` are. */
    elmx_w work;
    int64_t size, last;
    elmx_w *made;
    uint8_t *done;
    int64_t first;
    int waiting;
} elmx_team = {PTHREAD_MUTEX_INITIALIZER, PTHREAD_COND_INITIALIZER, PTHREAD_COND_INITIALIZER, PTHREAD_COND_INITIALIZER};

/* The part of the list this thread makes, counted from 1. */
ELMX_OWN int64_t elmx_part;

static void elmx_turn(void) {
    if (elmx_part <= 1) return;
    pthread_mutex_lock(&elmx_team.lock);
    elmx_team.waiting++;
    while (elmx_team.first < elmx_part - 1) pthread_cond_wait(&elmx_team.turn, &elmx_team.lock);
    elmx_team.waiting--;
    pthread_mutex_unlock(&elmx_team.lock);
}

/* The next part of the step, or -1. */
static int64_t elmx_team_next(void) {
    if (atomic_load_explicit(&elmx_team.next, memory_order_relaxed) >= elmx_team.parts) return -1;
    int64_t part = atomic_fetch_add(&elmx_team.next, 1);
    return part < elmx_team.parts ? part : -1;
}

/* Wakes two helpers if there are parts for them. Each wakes two more: so all are there soon, and few are
 * woken for what is done before they come. */
static void elmx_team_wake(void) {
    for (int64_t i = 0; i < 2 && atomic_load(&elmx_team.next) + i + 1 < elmx_team.parts; i++)
        pthread_cond_signal(&elmx_team.wake);
}

static void elmx_look_again(void) {
#if defined(__x86_64__) || defined(__i386__)
    __builtin_ia32_pause();
#endif
}

/* Runs `step` on all threads that come in time, this one among them, until its `parts` are done. */
static void elmx_team_run(void (*step)(int me), int64_t parts) {
    pthread_mutex_lock(&elmx_team.lock);
    elmx_team.step = step;
    elmx_team.parts = parts;
    elmx_team.next = 0;
    elmx_team.round++;
    elmx_team.open = 1;
    pthread_mutex_unlock(&elmx_team.lock);
    elmx_team_wake();
    step(0);
    pthread_mutex_lock(&elmx_team.lock);
    elmx_team.open = 0;
    pthread_mutex_unlock(&elmx_team.lock);
    for (int i = 0; i < ELMX_LOOKS && elmx_team.inside; i++) elmx_look_again();
    pthread_mutex_lock(&elmx_team.lock);
    while (elmx_team.inside) pthread_cond_wait(&elmx_team.left, &elmx_team.lock);
    pthread_mutex_unlock(&elmx_team.lock);
}

/* Making the list. */

/* Takes the marks from what `made` reaches, and adds to `held` each reference to what was there before. */
static void elmx_find_held(elmx_words *made, elmx_words *held) {
    elmx_trail t = {0};
    elmx_words seen = {0};
    for (size_t i = 0; i < made->len; i++) {
        elmx_trail_add(&t, &made->items[i], 1, 1);
        for (elmx_w *at; (at = elmx_trail_next(&t));) {
            if (*at & 1) continue;
            elmx_hdr *h = ELMX_H(*at);
            if (h->large & ELMX_SEEN) continue;
            if (!(h->large & ELMX_LOCAL)) {
                if (__atomic_load_n(&h->rc, __ATOMIC_RELAXED) != 0) elmx_words_add(held, *at);
                continue;
            }
            h->large &= (uint8_t)~ELMX_LOCAL;
            if (h->rc != 1) {
                h->large |= ELMX_SEEN;
                elmx_words_add(&seen, *at);
            }
            elmx_trail_into(&t, *at);
        }
    }
    for (size_t i = 0; i < seen.len; i++) ELMX_H(seen.items[i])->large &= (uint8_t)~ELMX_SEEN;
    free(seen.items);
    free(t.items);
}

static void elmx_make_step(int me) {
    elmx_member *m = &elmx_team.members[me];
    elmx_words made = {0};
    elmx_local = ELMX_LOCAL;
    for (int64_t part; (part = elmx_team_next()) >= 0;) {
        int64_t start = part * elmx_team.size / elmx_team.parts;
        const elmx_w args[2] = {(elmx_w)start, (elmx_w)((part + 1) * elmx_team.size / elmx_team.parts - start)};
        elmx_part = part + 1;
        elmx_team.made[part] = elmx_apply(elmx_team.work, 2, args);
        elmx_part = 0;
        elmx_words_add(&made, elmx_team.made[part]);
        pthread_mutex_lock(&elmx_team.lock);
        elmx_team.done[part] = 1;
        while (elmx_team.first < elmx_team.parts && elmx_team.done[elmx_team.first]) elmx_team.first++;
        if (elmx_team.waiting) pthread_cond_broadcast(&elmx_team.turn);
        pthread_mutex_unlock(&elmx_team.lock);
    }
    elmx_local = 0;
    elmx_find_held(&made, &m->held);
    free(made.items);
    if (me == 0) return;
    elmx_heap_leave(&m->heap);
    m->left = 1;
}

/* Counting what results hold. */

/* The room of the ranges what `m` holds takes. */
static size_t elmx_whole_ranges(const elmx_member *m) {
    return (m->held.len + ELMX_RANGE - 1) / ELMX_RANGE * ELMX_RANGE;
}

static void elmx_held_step(int me) {
    (void)me;
    for (int64_t part; (part = elmx_team_next()) >= 0;) {
        elmx_member *m = elmx_team.members;
        size_t from = (size_t)part * ELMX_RANGE;
        while (from >= elmx_whole_ranges(m)) from -= elmx_whole_ranges(m++);
        for (size_t i = from; i < m->held.len && i < from + ELMX_RANGE; i++) {
            int32_t *rc = &ELMX_H(m->held.items[i])->rc, now = __atomic_load_n(rc, __ATOMIC_RELAXED);
            /* One of several threads, or near the last count, is for the owner. */
            if (now < 0 || now > INT32_MAX / 2) continue;
            __atomic_fetch_add(rc, 1, __ATOMIC_RELAXED);
            m->held.items[i] = ELMX_EMPTY;
        }
    }
}

/* Counts the references in all results to what was there before. */
static void elmx_count_held(void) {
    size_t all = 0;
    for (int i = 0; i <= elmx_team.helpers; i++) all += elmx_whole_ranges(&elmx_team.members[i]);
    if (all > 2 * ELMX_RANGE) elmx_team_run(elmx_held_step, (int64_t)(all / ELMX_RANGE));
    for (int i = 0; i <= elmx_team.helpers; i++) {
        elmx_words *held = &elmx_team.members[i].held;
        for (size_t k = 0; k < held->len; k++) elmx_dup(held->items[k]);
        free(held->items);
        *held = (elmx_words){0};
    }
}

/* The helpers. */

typedef struct {
    char *guard;
    void *signal_stack;
    int me;
} elmx_helper;

static void *elmx_helper_thread(void *arg) {
    elmx_helper with = *(elmx_helper *)arg;
    free(arg);
    elmx_guard = with.guard;
    elmx_heap_start();
    elmx_use_signal_stack(with.signal_stack);
    for (unsigned long long round = 0;;) {
        pthread_mutex_lock(&elmx_team.lock);
        while (!elmx_team.open || elmx_team.round == round) pthread_cond_wait(&elmx_team.wake, &elmx_team.lock);
        round = elmx_team.round;
        int joins = elmx_team.next < elmx_team.parts;
        if (joins) elmx_team.inside++;
        pthread_mutex_unlock(&elmx_team.lock);
        if (!joins) continue;
        elmx_team_wake();
        elmx_team.step(with.me);
        pthread_mutex_lock(&elmx_team.lock);
        if (--elmx_team.inside == 0) pthread_cond_signal(&elmx_team.left);
        pthread_mutex_unlock(&elmx_team.lock);
    }
    return NULL;
}

/* Starts helpers until there are `most`, or the system refuses. */
static void elmx_team_start(int most) {
    if (elmx_team.helpers == most || elmx_team.refused) return;
    if (!elmx_team.members) elmx_team.members = elmx_need(calloc((size_t)most + 1, sizeof *elmx_team.members));
    sigset_t outside, before;
    /* Signals from outside are the first thread's. */
    sigfillset(&outside);
    sigdelset(&outside, SIGSEGV);
    sigdelset(&outside, SIGBUS);
    sigdelset(&outside, SIGFPE);
    sigdelset(&outside, SIGILL);
    sigdelset(&outside, SIGABRT);
    pthread_sigmask(SIG_SETMASK, &outside, &before);
    while (elmx_team.helpers < most && !elmx_team.refused) {
        size_t stack = ELMX_STACK_BYTES;
        elmx_helper *with = elmx_need(malloc(sizeof *with));
        *with = (elmx_helper){elmx_map_stack(&stack), elmx_map_signal_stack(), elmx_team.helpers + 1};
        pthread_attr_t attr;
        pthread_t thread;
        if (with->guard && with->signal_stack != MAP_FAILED && pthread_attr_init(&attr) == 0) {
            if (pthread_attr_setstack(&attr, with->guard + ELMX_GUARD, stack) == 0 &&
                pthread_create(&thread, &attr, elmx_helper_thread, with) == 0) {
                pthread_detach(thread);
                pthread_attr_destroy(&attr);
                elmx_team.helpers++;
                continue;
            }
            pthread_attr_destroy(&attr);
        }
        elmx_team.refused = 1;
        if (with->guard) munmap(with->guard, ELMX_GUARD + stack);
        if (with->signal_stack != MAP_FAILED) munmap(with->signal_stack, ELMX_SIGNAL_STACK);
        free(with);
    }
    pthread_sigmask(SIG_SETMASK, &before, NULL);
}

/* Calls `work`, borrowed, for the parts of a list of `size` elements: with the number of its first and how many
 * it has. How many parts, each for elmx_list_part to take once; or 0, having done nothing. */
static int64_t elmx_list_parts(int64_t size, elmx_w work) {
    /* A server's requests have the cores, and what a circle of top-level values computes is not there yet. */
    if (size < 2 || elmx_local || elmx_circular || elmx_host.core || elmx_host.spread || elmx_servers) return 0;
    int cores = elmx_core_count();
    if (cores < 2) return 0;
    elmx_team_start(cores - 1);
    if (elmx_team.helpers == 0) return 0;
    int64_t parts = ELMX_PARTS * (elmx_team.helpers + 1);
    if (parts > size) parts = size;
    elmx_team.work = work;
    elmx_team.size = size;
    elmx_team.last = parts - 1;
    elmx_team.first = 0;
    elmx_team.made = elmx_need(calloc((size_t)parts, sizeof *elmx_team.made));
    elmx_team.done = elmx_need(calloc((size_t)parts, 1));

    elmx_lend();
    elmx_team_run(elmx_make_step, parts);
    elmx_lend_end();
    for (int i = 1; i <= elmx_team.helpers; i++) {
        elmx_member *m = &elmx_team.members[i];
        if (m->left) elmx_heap_take(&m->heap);
        m->left = 0;
    }
    elmx_count_held();
    free(elmx_team.done);
    return parts;
}

/* What part `part` gave, which is taken once; the last of all last. */
static elmx_w elmx_list_part(int64_t part) {
    elmx_w made = elmx_team.made[part];
    if (part == elmx_team.last) free(elmx_team.made);
    return made;
}
