/* Servers on more than one core: a group's fibers on other threads.
 *
 * Each of these threads, a core, is as the program's first: it has a heap, descriptors it waits
 * for, timers and fibers, and shares no value that is counted. So counts stay plain and objects are
 * updated in place. What it reads of others are the top-level values, which lose their counts for
 * good before the first core starts (elmx_freeze), and the callback its fibers begin with, which it
 * copies into its heap as it starts, while the thread that has it waits.
 *
 * The thread with the group accepts connections and gives each to the core with the fewest; it runs
 * none of their fibers, so none of them keeps it from accepting. Cores start as there are
 * connections for them, end with the group, and hand nothing on: a fiber stays where it began. */

struct elmx_core {
    pthread_t thread;
    /* The thread whose group this is, and the callback its fibers begin with. */
    elmx_hosting *owner;
    elmx_w begin;
    char *guard;
    size_t stack;
    int epoll, event;
    void *signal_stack;
    /* Its own group, whose fibers those are. */
    elmx_group *group;
    /* How many it has, as its owner knows, and how many have ended since the owner last asked. */
    int64_t live;
    atomic_llong ended;
    /* Whether the owner wants to be woken when one ends; whether to cancel them; whether to end. */
    atomic_int asked, stop, quit;
    /* The connections given and not taken yet. */
    pthread_mutex_t lock;
    pthread_cond_t ready;
    int64_t *given;
    size_t len, cap;
    /* Whether it runs; -1 for one that found no room for a heap. */
    int started;
};

/* Copying. */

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
            if (!elmx_counted(*at)) continue;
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

/* A copy of object `from` in this thread's heap, its pointer-like words still the original's; or one
 * more reference to the copy made before, which `*old` says. */
static elmx_w elmx_copy_one(elmx_copies *c, elmx_w from, int *old) {
    elmx_hdr *h = ELMX_H(from);
    *old = 0;
    if (h->rc > 1 && c->len > 0) {
        elmx_w made = c->items[elmx_copy_at(c, from)].to;
        if (made) {
            *old = 1;
            return elmx_dup(made), made;
        }
    }
    size_t words = h->large ? malloc_usable_size(h) / sizeof(elmx_w) : elmx_page_of(h)->words;
    elmx_w to = elmx_obj(h->kind, h->tag, h->scan, words - 1);
    memcpy(ELMX_F(to), ELMX_F(from), (words - 1) * sizeof(elmx_w));
    if (h->rc > 1) elmx_copy_add(c, from, to);
    return to;
}

/* `v`, of another thread that waits meanwhile, in this thread's heap. What has no count is
 * everyone's, and stays. */
static elmx_w elmx_copy(elmx_w v) {
    elmx_trail t = {0};
    elmx_copies c = {0};
    elmx_trail_add(&t, &v, 1, 1);
    for (elmx_w *at; (at = elmx_trail_next(&t));) {
        if (!elmx_counted(*at)) continue;
        int old;
        *at = elmx_copy_one(&c, *at, &old);
        if (old) continue;
        elmx_w *f = ELMX_F(*at);
        if (ELMX_H(*at)->kind != ELMX_SLICE) {
            elmx_trail_into(&t, *at);
        } else if (elmx_counted(f[1])) {
            /* A piece of a string has the address of its bytes. */
            size_t offset = f[2] - (elmx_w)elmx_str_bytes(f[1]);
            f[1] = elmx_copy_one(&c, f[1], &old);
            f[2] = (elmx_w)elmx_str_bytes(f[1]) + offset;
        }
    }
    free(t.items);
    free(c.items);
    return v;
}

/* A core's own side. */

/* Begins a fiber for each connection given. */
static void elmx_core_takes(elmx_core *c) {
    int stop = c->stop;
    pthread_mutex_lock(&c->lock);
    int64_t *given = c->given;
    size_t n = c->len;
    c->given = NULL;
    c->len = c->cap = 0;
    pthread_mutex_unlock(&c->lock);
    for (size_t i = 0; i < n; i++) {
        int fd = elmx_fd(given[i]);
        if (fd >= 0) elmx_slot_of(fd)->owner = &elmx_host;
        elmx_dup(c->begin);
        elmx_host_fork((int64_t)(intptr_t)c->group, given[i], c->begin);
    }
    free(given);
    if (stop) elmx_group_stop(c->group, NULL);
}

/* A fiber of a core has ended, one of its group `g`. */
static void elmx_core_left(elmx_core *c, elmx_group *g) {
    if (g != c->group) return;
    atomic_fetch_add(&c->ended, 1);
    if (c->asked) elmx_wake(c->owner->event);
}

static void elmx_core_says(elmx_core *c, int started) {
    pthread_mutex_lock(&c->lock);
    c->started = started;
    pthread_cond_signal(&c->ready);
    pthread_mutex_unlock(&c->lock);
}

static void *elmx_core_thread(void *arg) {
    elmx_core *c = arg;
    elmx_guard = c->guard;
    elmx_heap_start();
    if (!elmx_map_segment()) {
        elmx_core_says(c, -1);
        return NULL;
    }
    elmx_use_signal_stack(c->signal_stack);
    elmx_host.base = __builtin_frame_address(0);
    elmx_host.epoll = c->epoll;
    elmx_host.event = c->event;
    elmx_host.core = c;
    c->begin = elmx_copy(c->begin);
    c->group = elmx_need(calloc(1, sizeof *c->group));
    c->group->held = ELMX_NO_STEP;
    elmx_core_says(c, 1);
    while (!c->quit) {
        elmx_run_ready();
        elmx_wait_more();
    }
    elmx_drop(c->begin);
    elmx_group_free(c->group);
    elmx_loop_end();
#ifdef ELMX_CHECK
    elmx_check_empty();
#endif
    free(elmx_dead.items);
    elmx_heap_end();
#ifndef __SANITIZE_ADDRESS__ /* It unmaps the stack itself. */
    stack_t none = {.ss_flags = SS_DISABLE};
    sigaltstack(&none, NULL);
    munmap(c->signal_stack, ELMX_SIGNAL_STACK);
#endif
    return NULL;
}

/* The side of the thread with the group. */

/* The cores ELMX_CORES asks for, 0 for no answer. */
static int elmx_cores_wanted(void) {
    const char *text = getenv("ELMX_CORES");
    if (text == NULL || *text == 0) return 0;
    char *end;
    long n = strtol(text, &end, 10);
    if (*end != 0 || n < 1 || n > 1024) {
        const char why[] = "not a number from 1 to 1024";
        elmx_say("ELMX_CORES: ", why, sizeof why - 1);
        elmx_quit(2);
    }
    return (int)n;
}

/* At most `each` of a limited resource for a core, all of them a quarter of it. */
static size_t elmx_cores_within(int resource, size_t each) {
    struct rlimit l;
    return getrlimit(resource, &l) == 0 && l.rlim_cur != RLIM_INFINITY ? (size_t)l.rlim_cur / 4 / each : SIZE_MAX;
}

/* How many cores a group may have: ELMX_CORES, or those the process may use; fewer if they would
 * take descriptors and addresses its connections need. */
static int elmx_core_count(void) {
    static size_t count;
    if (count) return (int)count;
    size_t n = (size_t)elmx_cores_wanted();
    if (n == 0) {
        cpu_set_t set;
        n = sched_getaffinity(0, sizeof set, &set) == 0 ? (size_t)CPU_COUNT(&set)
                                                        : (size_t)sysconf(_SC_NPROCESSORS_ONLN);
        size_t share = elmx_cgroup_cores("/proc/self/cgroup", "/sys/fs/cgroup");
        if (share < n) n = share;
    }
    size_t files = elmx_cores_within(RLIMIT_NOFILE, 2);
    size_t room = elmx_cores_within(RLIMIT_AS, ELMX_STACK_BYTES + 2 * ELMX_SEGMENT);
    if (files < n) n = files;
    if (room < n) n = room;
    count = n < 1 ? 1 : n;
    if (count > 1) elmx_heaps = (int)count + 1;
    return (int)count;
}

/* Gives back what the owner made for core `c`, whose thread is none or has ended; its event too. */
static void elmx_core_free(elmx_core *c) {
    if (c->guard) munmap(c->guard, ELMX_GUARD + c->stack);
    close(c->event);
    pthread_mutex_destroy(&c->lock);
    pthread_cond_destroy(&c->ready);
}

/* Starts core `c` for fibers that begin with `begin`, borrowed; 0 if the system refuses. */
static int elmx_core_start(elmx_core *c, elmx_w begin) {
    elmx_freeze();
    *c = (elmx_core){.owner = &elmx_host, .begin = begin, .stack = ELMX_STACK_BYTES};
    if (!elmx_loop_make(&c->epoll, &c->event)) return 0;
    pthread_mutex_init(&c->lock, NULL);
    pthread_cond_init(&c->ready, NULL);
    c->guard = elmx_map_stack(&c->stack);
    c->signal_stack = elmx_map_signal_stack();
    int runs = 0;
    if (c->guard && c->signal_stack != MAP_FAILED) {
        pthread_attr_t attr;
        sigset_t outside, before;
        /* Signals from outside are the first thread's. */
        sigfillset(&outside);
        sigdelset(&outside, SIGSEGV);
        sigdelset(&outside, SIGBUS);
        sigdelset(&outside, SIGFPE);
        sigdelset(&outside, SIGILL);
        sigdelset(&outside, SIGABRT);
        if (pthread_attr_init(&attr) != 0 || pthread_attr_setstack(&attr, c->guard + ELMX_GUARD, c->stack) != 0)
            elmx_internal("thread attributes");
        pthread_sigmask(SIG_SETMASK, &outside, &before);
        runs = pthread_create(&c->thread, &attr, elmx_core_thread, c) == 0;
        pthread_sigmask(SIG_SETMASK, &before, NULL);
        pthread_attr_destroy(&attr);
    }
    if (runs) {
        /* It copies `begin`. */
        pthread_mutex_lock(&c->lock);
        while (!c->started) pthread_cond_wait(&c->ready, &c->lock);
        pthread_mutex_unlock(&c->lock);
        if (c->started > 0) return 1;
        pthread_join(c->thread, NULL);
        c->started = 0;
    }
    close(c->epoll);
    if (c->signal_stack != MAP_FAILED) munmap(c->signal_stack, ELMX_SIGNAL_STACK);
    elmx_core_free(c);
    return 0;
}

/* Hears of the fibers of `g` that have ended on its cores. */
static int64_t elmx_cores_ended(elmx_group *g) {
    int64_t all = 0;
    for (int i = 0; i < elmx_core_count() && g->cores[i].started; i++) {
        elmx_core *c = &g->cores[i];
        if (c->ended == 0) continue;
        int64_t n = atomic_exchange(&c->ended, 0);
        c->live -= n;
        all += n;
    }
    return all;
}

static void elmx_cores_heard(void) {
    if (elmx_host.core) elmx_core_takes(elmx_host.core);
    for (elmx_group *g = elmx_host.spread; g; g = g->next) {
        int64_t n = elmx_cores_ended(g);
        if (n > 0) elmx_group_left(g, n);
    }
}

/* From now on each end of a fiber of `g` wakes this thread, those before this was known too. */
static void elmx_cores_wait(elmx_group *g) {
    for (int i = 0; i < elmx_core_count() && g->cores[i].started; i++) g->cores[i].asked = 1;
    int64_t n = elmx_cores_ended(g);
    if (n > 0) elmx_group_left(g, n);
}

/* Cancels the fibers of `g` on its cores. */
static void elmx_cores_stop(elmx_group *g) {
    for (int i = 0; i < elmx_core_count() && g->cores[i].started; i++) {
        g->cores[i].asked = 1;
        g->cores[i].stop = 1;
        elmx_wake(g->cores[i].event);
    }
    /* What ended before is heard of in the loop: the caller may be going through the group. */
    elmx_wake(elmx_host.event);
}

/* Ends the cores of `g`, which have no fibers left. */
static void elmx_cores_end(elmx_group *g) {
    elmx_group **at = &elmx_host.spread;
    while (*at != g) at = &(*at)->next;
    *at = g->next;
    for (int i = 0; i < elmx_core_count() && g->cores[i].started; i++) {
        g->cores[i].quit = 1;
        elmx_wake(g->cores[i].event);
    }
    for (int i = 0; i < elmx_core_count() && g->cores[i].started; i++) {
        elmx_core *c = &g->cores[i];
        pthread_join(c->thread, NULL);
        free(c->given);
        elmx_core_free(c);
    }
    free(g->cores);
    g->cores = NULL;
}

/* Starts a fiber as elmx_host_fork does, on a core of the group if it may have any. `then` does the
 * same for each of the group's fibers: a core has the first's. */
static int64_t elmx_host_spread(int64_t group, int64_t code, elmx_w then) {
    elmx_group *g = elmx_group_of(group);
    int count = elmx_core_count();
    if (count < 2 || elmx_host.core || g->settled) return elmx_host_fork(group, code, then);
    if (g->cores == NULL) {
        g->cores = elmx_need(calloc((size_t)count, sizeof *g->cores));
        g->next = elmx_host.spread;
        elmx_host.spread = g;
    }
    int64_t ended = elmx_cores_ended(g);
    elmx_core *best = NULL;
    for (int i = 0; i < count; i++) {
        elmx_core *c = &g->cores[i];
        if (!c->started && ((best && best->live == 0) || !elmx_core_start(c, then))) break;
        if (best == NULL || c->live < best->live) best = c;
        if (c->live == 0) break;
    }
    if (best == NULL) {
        g->live -= ended;
        return elmx_host_fork(group, code, then);
    }
    elmx_drop(then);
    g->live += 1 - ended;
    best->live++;
    if (best->asked) best->asked = 0; /* The group has room. */
    pthread_mutex_lock(&best->lock);
    int first = best->len == 0;
    if (best->len == best->cap) best->given = elmx_grow(best->given, &best->cap, sizeof *best->given);
    best->given[best->len++] = code;
    pthread_mutex_unlock(&best->lock);
    if (first) elmx_wake(best->event);
    return 0;
}
