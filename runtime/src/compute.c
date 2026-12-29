/* Long calculations on other threads (Task.compute; docs/parallel.md). A part of programs that use it.
 *
 * A few threads, the computers, call one function at a time, each with a heap of its own, while the thread that
 * asked goes on with its other fibers. No value is copied on the way there, and few on the way back:
 *
 * - The function is held until the calculation is done, and so is all it reaches. Nobody updates in place what
 *   another holds too, so a computer may read it. It counts only the objects it makes, which are marked, as the
 *   threads of a List.parallelMap do (parallel.c).
 * - When it is done only the result is in the computer's heap. Its pages become the asker's, who counts the references
 *   from there to what the function holds. A small result, which would keep pages nearly empty, is moved out of them.
 * - The segments stay the computers': an empty page of one goes back to them (alloc.c).
 *
 * A calculation cannot be cancelled halfway. Its fiber goes on without it, the result is dropped, and as it may never
 * end another computer has its place. */

struct nuni_calc {
    nuni_calc *next;
    /* Who waits for it, or NULL, and on which thread; that is NULL if it has ended, and left its heap. */
    nuni_fiber *fiber;
    nuni_hosting *host;
    /* What is called, and what it gave: 0 for nothing, as nobody waits. */
    nuni_w work, made;
    int begun; /* 2: and done. */
    /* The heap the result is in, its references to what was there before, and whether it is to be moved out. */
    nuni_estate heap;
    nuni_words held;
    int moves;
};

static struct {
    pthread_mutex_t lock;
    pthread_cond_t wake;
    nuni_calc *first, *last;
    /* How many wait; how many are under way that somebody waits for, and that nobody does; and how many of the former
     * there may be. */
    int queued, wanted, stray, most;
    /* How many threads there are, and sleep. */
    int computers, idle;
    /* What each does now. */
    nuni_calc **now;
    /* Those done after their thread had ended. What they were given is not freed: that is rare, a server that ends
     * and a program that goes on. */
    nuni_calc *left;
} nuni_calcs = {PTHREAD_MUTEX_INITIALIZER, PTHREAD_COND_INITIALIZER};

/* The threads there are at most for each core, with those at what nobody waits for. */
#define NUNI_COMPUTERS 4

/* A computer's side. */

/* How many objects the asker's thread moves at most, some 0.1 ms. */
#define NUNI_MOVED 4096

/* Whether the live objects of this heap are few, and leave most of their pages empty. Pages with nothing in them go
 * back first. */
static int nuni_heap_sparse(void) {
    size_t objects = nuni_large_objects, words = 0, pages = 0;
    for (size_t i = 0; i <= NUNI_SMALL; i++) {
        if (nuni_sizes[i] == &nuni_no_page) continue;
        for (nuni_page *page = nuni_sizes[i], *next; page != NULL; page = next) {
            next = page->next;
            if (page->used == 0) {
                nuni_page_retire(page);
                continue;
            }
            pages++;
            objects += page->used;
            words += page->used * i;
        }
    }
#ifdef __SANITIZE_ADDRESS__ /* All are the C library's, and there are results of both kinds. */
    return nuni_large_objects < 64;
#else
    return nuni_full_pages == 0 && objects <= NUNI_MOVED && 4 * words * sizeof(nuni_w) < pages * NUNI_PAGE;
#endif
}

/* Leaves the live objects of this heap in `e`; the segments and the empty pages stay. */
static void nuni_heap_give(nuni_estate *e) {
    *e = (nuni_estate){.live_bytes = nuni_live_bytes, .large_objects = nuni_large_objects, .stuck = nuni_stuck};
    for (size_t i = 0; i <= NUNI_SMALL; i++) {
        if (nuni_sizes[i] == &nuni_no_page) continue;
        e->sizes[i].first = nuni_sizes[i];
        for (nuni_page *page = nuni_sizes[i]; page != NULL; page = page->next) e->sizes[i].last = page;
    }
    nuni_heap_start();
    nuni_live_bytes = nuni_large_objects = nuni_stuck = nuni_full_pages = 0;
}

static void nuni_calculate(nuni_calc *c) {
    const nuni_w none[1] = {0};
    nuni_local = NUNI_LOCAL;
    nuni_w made = nuni_apply(c->work, 1, none);
    pthread_mutex_lock(&nuni_calcs.lock);
    int wanted = c->fiber != NULL;
    pthread_mutex_unlock(&nuni_calcs.lock);
    if (!wanted) nuni_drop(made);
    nuni_local = 0;
    if (!wanted) return;
    c->made = made;
    c->moves = nuni_heap_sparse();
    if (!c->moves) {
        nuni_words all = {&c->made, 1, 1};
        nuni_find_held(&all, &c->held);
    }
    nuni_heap_give(&c->heap);
}

static void nuni_computer(int me) {
    nuni_computes = 1;
    for (;;) {
        pthread_mutex_lock(&nuni_calcs.lock);
        if (nuni_calcs.first == NULL) {
            pthread_mutex_unlock(&nuni_calcs.lock);
            nuni_pool_rest();
            pthread_mutex_lock(&nuni_calcs.lock);
        }
        while (nuni_calcs.first == NULL || nuni_calcs.wanted == nuni_calcs.most) {
            nuni_calcs.idle++;
            pthread_cond_wait(&nuni_calcs.wake, &nuni_calcs.lock);
            nuni_calcs.idle--;
        }
        nuni_calc *c = nuni_calcs.first;
        nuni_calcs.first = c->next;
        if (c->next == NULL) nuni_calcs.last = NULL;
        nuni_calcs.queued--;
        nuni_calcs.wanted++;
        nuni_calcs.now[me] = c;
        c->begun = 1;
        pthread_mutex_unlock(&nuni_calcs.lock);
        nuni_calculate(c);
        pthread_mutex_lock(&nuni_calcs.lock);
        nuni_calcs.now[me] = NULL;
        if (c->fiber) nuni_calcs.wanted--;
        else nuni_calcs.stray--;
        c->begun = 2;
        if (c->host) {
            c->next = c->host->calculated;
            c->host->calculated = c;
            nuni_wake(c->host->event);
        } else {
            c->next = nuni_calcs.left;
            nuni_calcs.left = c;
        }
        pthread_mutex_unlock(&nuni_calcs.lock);
    }
}

/* The side of the thread that asked. */

typedef struct {
    nuni_trail trail;
    /* The cells moved out of, and the objects of the C library, which stay, met more than once. */
    nuni_words old, seen;
} nuni_moving;

/* Where the object `from` of a result is now, which one reference says. `*fresh` says whether it has just been moved:
 * its words are still to be gone through. What was there before is counted. */
static nuni_w nuni_move_one(nuni_moving *m, nuni_w from, int *fresh) {
    *fresh = 0;
    if (from & 1) return from;
    nuni_hdr *h = NUNI_H(from);
    if (!(h->large & NUNI_LOCAL)) {
        nuni_dup(from);
        return from;
    }
    if (h->large & NUNI_SEEN) return NUNI_LARGE(h) ? from : NUNI_F(from)[0];
    *fresh = 1;
    if (NUNI_LARGE(h)) {
        if (h->rc == 1) {
            h->large &= (uint8_t)~NUNI_LOCAL;
        } else {
            h->large |= NUNI_SEEN;
            nuni_words_add(&m->seen, from);
        }
        return from;
    }
    size_t fields = nuni_page_of(h)->words - 1;
    nuni_w to = nuni_obj(h->kind, h->tag, h->scan, fields);
    memcpy(NUNI_F(to), NUNI_F(from), fields * sizeof(nuni_w));
    NUNI_H(to)->rc = h->rc;
    if (h->rc != 1) {
        h->large |= NUNI_SEEN;
        NUNI_F(from)[0] = to;
    }
    nuni_words_add(&m->old, from);
    return to;
}

/* Moves result `v` into this thread's own pages. Every reference to one of its objects is in it, so their counts stay
 * as they are. The cells it was in are listed, to be freed once their pages are this thread's. */
static nuni_w nuni_move(nuni_w v, nuni_words *old) {
    nuni_moving m = {0};
    nuni_trail_add(&m.trail, &v, 1, 1);
    for (nuni_w *at; (at = nuni_trail_next(&m.trail));) {
        int fresh;
        *at = nuni_move_one(&m, *at, &fresh);
        if (!fresh) continue;
        if (NUNI_H(*at)->kind != NUNI_SLICE) {
            nuni_trail_into(&m.trail, *at);
            continue;
        }
        /* A piece of a string has the address of its bytes. */
        nuni_w *f = NUNI_F(*at);
        size_t offset = f[2] - (nuni_w)nuni_str_bytes(f[1]);
        f[1] = nuni_move_one(&m, f[1], &fresh);
        f[2] = (nuni_w)nuni_str_bytes(f[1]) + offset;
    }
    for (size_t i = 0; i < m.seen.len; i++) NUNI_H(m.seen.items[i])->large &= (uint8_t)~(NUNI_LOCAL | NUNI_SEEN);
    free(m.seen.items);
    free(m.trail.items);
    *old = m.old;
    return v;
}

/* Makes what `c` gave a value of this thread. */
static nuni_w nuni_calc_result(nuni_calc *c) {
    nuni_words old = {0};
    /* Before its pages are here: it would else be moved into them. */
    nuni_w made = c->moves ? nuni_move(c->made, &old) : c->made;
    nuni_heap_take(&c->heap);
    for (size_t i = 0; i < old.len; i++) nuni_free(NUNI_H(old.items[i]));
    free(old.items);
    for (size_t i = 0; i < c->held.len; i++) nuni_dup(c->held.items[i]);
    free(c->held.items);
    return made;
}

/* Goes on with what this thread's calculations gave. */
static void nuni_calcs_done(void) {
    pthread_mutex_lock(&nuni_calcs.lock);
    nuni_calc *c = nuni_host.calculated, *next;
    nuni_host.calculated = NULL;
    pthread_mutex_unlock(&nuni_calcs.lock);
    for (; c; c = next) {
        next = c->next;
        nuni_w made = c->made ? nuni_calc_result(c) : NUNI_EMPTY;
        nuni_drop(c->work);
        if (c->fiber) nuni_answer(c->fiber, 0, made);
        else nuni_drop(made);
        free(c);
    }
}

/* Sees to it that a computer takes the next calculation, if there is one and room for it. The lock is held. */
static void nuni_calcs_hire(void) {
    if (nuni_calcs.queued == 0) return;
    if (nuni_calcs.queued > nuni_calcs.idle && nuni_calcs.computers - nuni_calcs.stray < nuni_calcs.most &&
        nuni_calcs.computers < NUNI_COMPUTERS * nuni_calcs.most && nuni_start_deep(nuni_computer, nuni_calcs.computers))
        nuni_calcs.computers++;
    pthread_cond_signal(&nuni_calcs.wake);
}

/* Fiber `f` waits no longer, being cancelled. */
static void nuni_calc_leave(nuni_fiber *f) {
    nuni_calc *c = (nuni_calc *)(intptr_t)f->code;
    pthread_mutex_lock(&nuni_calcs.lock);
    c->fiber = NULL;
    int begun = c->begun;
    if (!begun) {
        nuni_calc **at = &nuni_calcs.first, *before = NULL;
        while (*at != c) {
            before = *at;
            at = &before->next;
        }
        *at = c->next;
        if (c->next == NULL) nuni_calcs.last = before;
        nuni_calcs.queued--;
    } else if (begun == 1) {
        nuni_calcs.wanted--;
        nuni_calcs.stray++;
        nuni_calcs_hire();
    }
    pthread_mutex_unlock(&nuni_calcs.lock);
    if (begun) return;
    nuni_drop(c->work);
    free(c);
}

/* This thread ends. Whether a calculation nobody waits for goes on: it reads this thread's heap, which is then to
 * stay. */
static int nuni_calcs_left(void) {
    nuni_calcs_done();
    int left = 0;
    pthread_mutex_lock(&nuni_calcs.lock);
    for (int i = 0; i < nuni_calcs.computers; i++) {
        nuni_calc *c = nuni_calcs.now[i];
        if (c == NULL || c->host != &nuni_host) continue;
        c->host = NULL;
        left = 1;
    }
    pthread_mutex_unlock(&nuni_calcs.lock);
    /* One may have been done in between. */
    nuni_calcs_done();
    return left;
}

/* Has another thread call `work`, and goes on with what it gave. */
static int64_t nuni_host_compute(nuni_w work, nuni_w then) {
    int most = nuni_core_count();
    nuni_freeze();
    nuni_cells_share();
    nuni_calc *c = nuni_need(calloc(1, sizeof *c));
    pthread_mutex_lock(&nuni_calcs.lock);
    if (nuni_calcs.now == NULL) {
        nuni_calcs.most = most;
        nuni_calcs.now = nuni_need(calloc((size_t)most * NUNI_COMPUTERS, sizeof *nuni_calcs.now));
        /* The empty pages kept are shared with the computers. */
        if (nuni_heaps == 0) nuni_heaps = 2;
    }
    if (nuni_calcs.last) nuni_calcs.last->next = c;
    else nuni_calcs.first = c;
    nuni_calcs.last = c;
    nuni_calcs.queued++;
    nuni_calcs_hire();
    if (nuni_calcs.computers == 0) {
        /* The system has no thread for it. */
        nuni_calcs.first = nuni_calcs.last = NULL;
        nuni_calcs.queued = 0;
        pthread_mutex_unlock(&nuni_calcs.lock);
        free(c);
        const nuni_w none[1] = {0};
        nuni_answers(then, 0, nuni_apply(work, 1, none));
        return 0;
    }
    c->fiber = nuni_host.now;
    c->host = &nuni_host;
    c->work = work;
    pthread_mutex_unlock(&nuni_calcs.lock);
    nuni_wait(NUNI_CALCULATES, then);
    nuni_host.now->code = (int64_t)(intptr_t)c;
    return 0;
}

/* A result as what it is: a function that gives it, passed on as a string is. */
static nuni_w nuni_host_computed(nuni_w made) {
    nuni_dup(made);
    return made;
}
