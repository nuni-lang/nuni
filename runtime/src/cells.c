/* Cells: values that fibers of all cores read and change (library/core/src/Cell.nuni).
 *
 * A cell and all it holds are objects of several threads, copied there when the cell is made or
 * changed: of a new value only the parts that are new. So a reader takes a reference and is done, and
 * goes on with its value while others change the cell.
 *
 * A change is a pure function, called with the value read, and takes effect if the cell still has that
 * value. If not, it is called again; after a few times the others wait, so that a slow one ends.
 *
 * Until a second thread runs code of the program there is nobody to share with. A cell then holds its value as it is, without a
 * copy and without locks. All that there are get theirs copied just before that thread starts (nuni_cells_share). */

typedef struct nuni_waiting nuni_waiting;

/* As an object it is a closure that holds its content: `length` is where that has its code, and lets
 * the cell pass for an empty string, which it is to compiled code. */
typedef struct nuni_state {
    nuni_hdr h;
    nuni_w length;
    /* A function of no captures but the value, which `guard` is for reading and replacing. */
    nuni_w content;
    int64_t id;
    atomic_int guard;
    /* Held while it is changed. */
    pthread_mutex_t writer;
    /* The fibers that wait for a change. */
    nuni_waiting *waiting;
    /* In the list of those whose value is the first thread's own, and NULL if it is everybody's. */
    struct nuni_state *next, **at;
} nuni_state;

/* A fiber that waits, in its cell's list and then, once that has changed, in its thread's. */
struct nuni_waiting {
    nuni_waiting *next, **at;
    nuni_fiber *fiber;
    nuni_hosting *host;
    nuni_w cell;
};

/* For all of those lists. Whether a cell's is empty is asked without it, so their starts are written
 * atomically. */
static pthread_mutex_t nuni_waits = PTHREAD_MUTEX_INITIALIZER;

/* The cell whose `writer` this thread holds as it calls the function. */
NUNI_OWN nuni_w nuni_changing;

/* Whether several threads run code of the program, or did. Written by the first alone, before there is another. */
static int nuni_cells_shared;
static nuni_state *nuni_cells_own;

/* `v`, borrowed, as a cell holds it. */
static nuni_w nuni_cell_keeps(nuni_w v) {
    if (nuni_cells_shared) return nuni_copy(v, 1);
    nuni_dup(v);
    return v;
}

static void nuni_state_lock(nuni_state *s) {
    if (!nuni_cells_shared) return;
    for (int tries = 0; atomic_exchange_explicit(&s->guard, 1, memory_order_acquire); tries++)
        while (atomic_load_explicit(&s->guard, memory_order_relaxed))
            if (++tries > 64) sched_yield();
}

static void nuni_state_unlock(nuni_state *s) {
    if (nuni_cells_shared) atomic_store_explicit(&s->guard, 0, memory_order_release);
}

/* Before another thread runs code of the program: from here on what cells hold is of all threads. A change that is being computed
 * now finds another value than it was called with, and is made again. */
static void nuni_cells_share(void) {
    if (nuni_cells_shared) return;
    nuni_cells_shared = 1;
    for (nuni_state *s = nuni_cells_own, *next; s; s = next) {
        next = s->next;
        s->next = NULL;
        s->at = NULL;
        nuni_w own = s->content;
        s->content = nuni_copy(own, 1);
        nuni_drop(own);
    }
    nuni_cells_own = NULL;
}

/* Each thread that runs code of the program calls this first. */
static void nuni_cells_expect_shared(void) {
    if (!nuni_cells_shared) nuni_internal("a thread before cells are shared");
}

/* The closure `p` of all threads is freed: if it is a cell with a value of the first thread's own, it leaves their list. */
static void nuni_cell_ends(void *p) {
    nuni_state *s = p;
    if (s->length != 0 || s->at == NULL) return;
    *s->at = s->next;
    if (s->next) s->next->at = s->at;
}

/* A cell that holds `content`, borrowed. */
static nuni_w nuni_host_cell(nuni_w content) {
    static atomic_llong ids;
    nuni_w cell = nuni_shared_obj(NUNI_CLOSURE, 0, 1, sizeof(nuni_state) / sizeof(nuni_w) - 1);
    nuni_state *s = (nuni_state *)cell;
    s->length = 0;
    s->content = nuni_cell_keeps(content);
    s->next = NULL;
    s->at = NULL;
    if (!nuni_cells_shared) {
        s->next = nuni_cells_own;
        s->at = &nuni_cells_own;
        if (s->next) s->next->at = &s->next;
        nuni_cells_own = s;
    }
    s->id = atomic_fetch_add(&ids, 1);
    s->guard = 0;
    s->waiting = NULL;
    pthread_mutex_init(&s->writer, NULL);
    return cell;
}

static int64_t nuni_host_cell_id(nuni_w cell) { return ((nuni_state *)cell)->id; }

/* What `cell` holds. With `alone`, nobody else changes it until nuni_host_cell_put or
 * nuni_host_cell_wait. */
static nuni_w nuni_host_cell_get(nuni_w cell, int64_t alone) {
    nuni_state *s = (nuni_state *)cell;
    if (alone == NUNI_TRUE) {
        pthread_mutex_lock(&s->writer);
        nuni_changing = cell;
    }
    nuni_state_lock(s);
    nuni_w content = s->content;
    nuni_dup(content);
    nuni_state_unlock(s);
    return content;
}

static void nuni_waiting_unlink(nuni_waiting *w) {
    __atomic_store_n(w->at, w->next, __ATOMIC_RELAXED);
    if (w->next) w->next->at = w->at;
}

static void nuni_waiting_link(nuni_waiting *w, nuni_waiting **at) {
    w->next = *at;
    w->at = at;
    if (w->next) w->next->at = &w->next;
    __atomic_store_n(at, w, __ATOMIC_RELAXED);
}

/* Whether two contents hold the very same value, as when a change gives back what it was given: they
 * are functions of one code, and what they capture is the value, a small one as its parts. */
static int nuni_same_content(nuni_w a, nuni_w b) {
    if (a == b) return 1;
    if (NUNI_H(a)->kind != NUNI_CLOSURE || NUNI_H(b)->kind != NUNI_CLOSURE) return 0;
    const nuni_info *info = nuni_info_of(a);
    size_t captures = info->captures;
    return info == nuni_info_of(b) && memcmp(NUNI_F(a) + 1, NUNI_F(b) + 1, captures * sizeof(nuni_w)) == 0;
}

/* Has `new` for `old` in `cell`, all borrowed, if it still holds that. The same value is no change: nobody has to look
 * at it again. Only what succeeds has taken something: after a failure the task may still have to wait, and be cancelled. */
static int64_t nuni_host_cell_put(nuni_w cell, nuni_w old, nuni_w new) {
    nuni_state *s = (nuni_state *)cell;
    int alone = nuni_changing == cell;
    nuni_changing = 0;
    if (!alone && __atomic_load_n(&s->content, __ATOMIC_RELAXED) != old) return NUNI_FALSE;
    if (nuni_same_content(old, new)) {
        if (alone) pthread_mutex_unlock(&s->writer);
        nuni_host.now->untaken = 0;
        return NUNI_TRUE;
    }
    /* `old` is held, so that no other content has its address meanwhile. */
    nuni_w content = nuni_cell_keeps(new);
    if (!alone) pthread_mutex_lock(&s->writer);
    if (s->content != old) {
        pthread_mutex_unlock(&s->writer);
        nuni_drop(content);
        return NUNI_FALSE;
    }
    nuni_state_lock(s);
    __atomic_store_n(&s->content, content, __ATOMIC_RELAXED);
    nuni_state_unlock(s);
    if (__atomic_load_n(&s->waiting, __ATOMIC_RELAXED)) {
        pthread_mutex_lock(&nuni_waits);
        for (nuni_waiting *w; (w = s->waiting);) {
            nuni_waiting_unlink(w);
            int first = w->host->changed == NULL;
            nuni_waiting_link(w, &w->host->changed);
            if (first) nuni_wake(w->host->event);
        }
        pthread_mutex_unlock(&nuni_waits);
    }
    pthread_mutex_unlock(&s->writer);
    nuni_drop(old);
    nuni_host.now->untaken = 0;
    return NUNI_TRUE;
}

/* Goes on once `cell` does not hold `old`; all consumed. */
static int64_t nuni_host_cell_wait(nuni_w cell, nuni_w old, nuni_w then) {
    nuni_state *s = (nuni_state *)cell;
    if (nuni_changing != cell) pthread_mutex_lock(&s->writer);
    nuni_changing = 0;
    int same = s->content == old;
    if (same) {
        nuni_waiting *w = nuni_need(malloc(sizeof *w));
        *w = (nuni_waiting){.fiber = nuni_host.now, .host = &nuni_host, .cell = cell};
        nuni_wait(NUNI_CHANGES, then);
        nuni_host.now->code = (int64_t)(intptr_t)w;
        pthread_mutex_lock(&nuni_waits);
        nuni_waiting_link(w, &s->waiting);
        pthread_mutex_unlock(&nuni_waits);
    }
    pthread_mutex_unlock(&s->writer);
    nuni_drop(old);
    if (!same) {
        nuni_drop(cell);
        const uint8_t untaken = nuni_host.now->untaken;
        nuni_answers(then, 0, nuni_no_text());
        nuni_host.now->untaken = untaken;
    }
    return 0;
}

/* Fiber `f` waits no longer, being cancelled. */
static void nuni_cell_leave(nuni_fiber *f) {
    nuni_waiting *w = (nuni_waiting *)(intptr_t)f->code;
    pthread_mutex_lock(&nuni_waits);
    nuni_waiting_unlink(w);
    pthread_mutex_unlock(&nuni_waits);
    nuni_drop(w->cell);
    free(w);
}

/* Wakes this thread's fibers whose cells have changed. */
static void nuni_cells_heard(void) {
    for (;;) {
        pthread_mutex_lock(&nuni_waits);
        nuni_waiting *w = nuni_host.changed;
        if (w) nuni_waiting_unlink(w);
        pthread_mutex_unlock(&nuni_waits);
        if (w == NULL) return;
        nuni_fiber *f = w->fiber;
        nuni_drop(w->cell);
        free(w);
        nuni_answer(f, 0, nuni_no_text());
    }
}
