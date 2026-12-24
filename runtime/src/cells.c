/* Cells: values that fibers of all cores read and change (library/core/src/Cell.elm).
 *
 * A cell and all it holds are objects of several threads, copied there when the cell is made or
 * changed: of a new value only the parts that are new. So a reader takes a reference and is done, and
 * goes on with its value while others change the cell.
 *
 * A change is a pure function, called with the value read, and takes effect if the cell still has that
 * value. If not, it is called again; after a few times the others wait, so that a slow one ends. */

typedef struct elmx_waiting elmx_waiting;

/* As an object it is a closure that holds its content: `length` is where that has its code, and lets
 * the cell pass for an empty string, which it is to compiled code. */
typedef struct {
    elmx_hdr h;
    elmx_w length;
    /* A function of no captures but the value, which `guard` is for reading and replacing. */
    elmx_w content;
    int64_t id;
    atomic_int guard;
    /* Held while it is changed. */
    pthread_mutex_t writer;
    /* The fibers that wait for a change. */
    elmx_waiting *waiting;
} elmx_state;

/* A fiber that waits, in its cell's list and then, once that has changed, in its thread's. */
struct elmx_waiting {
    elmx_waiting *next, **at;
    elmx_fiber *fiber;
    elmx_hosting *host;
    elmx_w cell;
};

/* For all of those lists. Whether a cell's is empty is asked without it, so their starts are written
 * atomically. */
static pthread_mutex_t elmx_waits = PTHREAD_MUTEX_INITIALIZER;

/* The cell whose `writer` this thread holds as it calls the function. */
ELMX_OWN elmx_w elmx_changing;

static void elmx_state_lock(elmx_state *s) {
    for (int tries = 0; atomic_exchange_explicit(&s->guard, 1, memory_order_acquire); tries++)
        while (atomic_load_explicit(&s->guard, memory_order_relaxed))
            if (++tries > 64) sched_yield();
}

static void elmx_state_unlock(elmx_state *s) { atomic_store_explicit(&s->guard, 0, memory_order_release); }

/* A cell that holds `content`, borrowed. */
static elmx_w elmx_host_cell(elmx_w content) {
    static atomic_llong ids;
    elmx_w cell = elmx_shared_obj(ELMX_CLOSURE, 0, 1, sizeof(elmx_state) / sizeof(elmx_w) - 1);
    elmx_state *s = (elmx_state *)cell;
    s->length = 0;
    s->content = elmx_copy(content, 1);
    s->id = atomic_fetch_add(&ids, 1);
    s->guard = 0;
    s->waiting = NULL;
    pthread_mutex_init(&s->writer, NULL);
    return cell;
}

static int64_t elmx_host_cell_id(elmx_w cell) { return ((elmx_state *)cell)->id; }

/* What `cell` holds. With `alone`, nobody else changes it until elmx_host_cell_put or
 * elmx_host_cell_wait. */
static elmx_w elmx_host_cell_get(elmx_w cell, int64_t alone) {
    elmx_state *s = (elmx_state *)cell;
    if (alone == ELMX_TRUE) {
        pthread_mutex_lock(&s->writer);
        elmx_changing = cell;
    }
    elmx_state_lock(s);
    elmx_w content = s->content;
    elmx_dup(content);
    elmx_state_unlock(s);
    return content;
}

static void elmx_waiting_unlink(elmx_waiting *w) {
    __atomic_store_n(w->at, w->next, __ATOMIC_RELAXED);
    if (w->next) w->next->at = w->at;
}

static void elmx_waiting_link(elmx_waiting *w, elmx_waiting **at) {
    w->next = *at;
    w->at = at;
    if (w->next) w->next->at = &w->next;
    __atomic_store_n(at, w, __ATOMIC_RELAXED);
}

/* Has `new` for `old` in `cell`, all borrowed, if it still holds that. */
static int64_t elmx_host_cell_put(elmx_w cell, elmx_w old, elmx_w new) {
    elmx_state *s = (elmx_state *)cell;
    int alone = elmx_changing == cell;
    elmx_changing = 0;
    if (!alone && __atomic_load_n(&s->content, __ATOMIC_RELAXED) != old) return ELMX_FALSE;
    /* `old` is held, so that no other content has its address meanwhile. */
    elmx_w content = elmx_copy(new, 1);
    if (!alone) pthread_mutex_lock(&s->writer);
    if (s->content != old) {
        pthread_mutex_unlock(&s->writer);
        elmx_drop(content);
        return ELMX_FALSE;
    }
    elmx_state_lock(s);
    __atomic_store_n(&s->content, content, __ATOMIC_RELAXED);
    elmx_state_unlock(s);
    if (__atomic_load_n(&s->waiting, __ATOMIC_RELAXED)) {
        pthread_mutex_lock(&elmx_waits);
        for (elmx_waiting *w; (w = s->waiting);) {
            elmx_waiting_unlink(w);
            int first = w->host->changed == NULL;
            elmx_waiting_link(w, &w->host->changed);
            if (first) elmx_wake(w->host->event);
        }
        pthread_mutex_unlock(&elmx_waits);
    }
    pthread_mutex_unlock(&s->writer);
    elmx_drop(old);
    return ELMX_TRUE;
}

/* Goes on once `cell` does not hold `old`; all consumed. */
static int64_t elmx_host_cell_wait(elmx_w cell, elmx_w old, elmx_w then) {
    elmx_state *s = (elmx_state *)cell;
    if (elmx_changing != cell) pthread_mutex_lock(&s->writer);
    elmx_changing = 0;
    int same = s->content == old;
    if (same) {
        elmx_waiting *w = elmx_need(malloc(sizeof *w));
        *w = (elmx_waiting){.fiber = elmx_host.now, .host = &elmx_host, .cell = cell};
        elmx_wait(ELMX_CHANGES, then);
        elmx_host.now->code = (int64_t)(intptr_t)w;
        pthread_mutex_lock(&elmx_waits);
        elmx_waiting_link(w, &s->waiting);
        pthread_mutex_unlock(&elmx_waits);
    }
    pthread_mutex_unlock(&s->writer);
    elmx_drop(old);
    if (!same) {
        elmx_drop(cell);
        elmx_answers(then, 0, elmx_no_text());
    }
    return 0;
}

/* Fiber `f` waits no longer, being cancelled. */
static void elmx_cell_leave(elmx_fiber *f) {
    elmx_waiting *w = (elmx_waiting *)(intptr_t)f->code;
    pthread_mutex_lock(&elmx_waits);
    elmx_waiting_unlink(w);
    pthread_mutex_unlock(&elmx_waits);
    elmx_drop(w->cell);
    free(w);
}

/* Wakes this thread's fibers whose cells have changed. */
static void elmx_cells_heard(void) {
    for (;;) {
        pthread_mutex_lock(&elmx_waits);
        elmx_waiting *w = elmx_host.changed;
        if (w) elmx_waiting_unlink(w);
        pthread_mutex_unlock(&elmx_waits);
        if (w == NULL) return;
        elmx_fiber *f = w->fiber;
        elmx_drop(w->cell);
        free(w);
        elmx_answer(f, 0, elmx_no_text());
    }
}
