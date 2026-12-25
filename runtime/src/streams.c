/* What streams rest on (library/core/src/Stream.elm): scopes, latches, and groups that outlive a step.
 *
 * A scope is what a running stream has opened and not closed yet: how to close each thing, and
 * scopes of its parts, in the order they were opened. Unwinding it closes them, the latest first,
 * each exactly once: a thing leaves the scope before its closing begins.
 *
 * All of these belong to one thread, as the fibers do that use them. */

typedef struct elmx_owned elmx_owned;

struct elmx_owned {
    /* The scope it is in, the one opened before it and after it there, and the last in it. */
    elmx_owned *outer, *under, *over, *top;
    /* What closes it; none for a scope and a latch. */
    elmx_w run;
    /* For a latch: the fiber that waits for it, and whether it was told so before one did. */
    elmx_fiber *waiter;
    uint8_t scope, told;
};

static elmx_owned *elmx_owned_of(int64_t n) { return (elmx_owned *)(intptr_t)n; }

static elmx_owned *elmx_owned_new(int64_t outer, elmx_w run) {
    elmx_owned *o = elmx_need(calloc(1, sizeof *o));
    o->run = run;
    if (outer) {
        o->outer = elmx_owned_of(outer);
        o->under = o->outer->top;
        if (o->under) o->under->over = o;
        o->outer->top = o;
    }
    return o;
}

static void elmx_owned_free(elmx_owned *o) {
    if (o->under) o->under->over = o->over;
    if (o->over) o->over->under = o->under;
    else if (o->outer) o->outer->top = o->under;
    free(o);
}

/* A new scope in another, or in none (0). */
static int64_t elmx_host_scope(int64_t outer) {
    elmx_owned *o = elmx_owned_new(outer, ELMX_NO_STEP);
    o->scope = 1;
    return (int64_t)(intptr_t)o;
}

/* Has a scope close something: `run` is called once and ends in elmx_host_closed. */
static int64_t elmx_host_own(int64_t scope, elmx_w run) {
    elmx_owned_new(scope, run);
    return 0;
}

/* A scope being closed, and how to go on then. */
typedef struct elmx_unwinding {
    struct elmx_unwinding *under;
    elmx_owned *all;
    elmx_w then;
} elmx_unwinding;

/* Closes the last thing in the scope, or goes on if there is none. */
static void elmx_unwind_one(void) {
    elmx_unwinding *u = elmx_host.now->after;
    elmx_owned *all = u->all;
    for (;;) {
        elmx_owned *o = all;
        while (o->top) o = o->top;
        elmx_w run = o->run;
        elmx_owned_free(o);
        if (o == all) break;
        if (run == ELMX_NO_STEP) continue;
        const elmx_w args[2] = {0, elmx_no_text()};
        elmx_apply(run, 2, args);
        return;
    }
    elmx_w then = u->then;
    elmx_host.now->after = u->under;
    free(u);
    if (elmx_host_mask(-1)) elmx_drop(then);
    else elmx_answers(then, 0, elmx_no_text());
}

/* Closes all in a scope, the latest first, and the scope. That is not interrupted, but if it was
 * to be, it does not go on. */
static int64_t elmx_host_unwind(int64_t scope, elmx_w then) {
    elmx_owned *empty = elmx_owned_of(scope);
    if (!empty->top && !elmx_stops(elmx_host.now) && elmx_host_deep(0) == ELMX_FALSE) {
        elmx_owned_free(empty);
        const elmx_w args[2] = {0, elmx_no_text()};
        elmx_apply(then, 2, args);
        return 0;
    }
    elmx_unwinding *u = elmx_need(malloc(sizeof *u));
    *u = (elmx_unwinding){elmx_host.now->after, elmx_owned_of(scope), then};
    elmx_host.now->after = u;
    elmx_host_mask(1);
    elmx_unwind_one();
    return 0;
}

/* What a scope closed is closed. */
static int64_t elmx_host_closed(int64_t unused) {
    (void)unused;
    if (elmx_host.now->after == NULL) elmx_internal("nothing was to be closed");
    elmx_unwind_one();
    return 0;
}

/* A latch of a scope: one fiber waits until another tells it. */
static int64_t elmx_host_latch(int64_t scope) { return (int64_t)(intptr_t)elmx_owned_new(scope, ELMX_NO_STEP); }

static int64_t elmx_host_await(int64_t latch, elmx_w then) {
    elmx_owned *o = elmx_owned_of(latch);
    if (o->told) {
        o->told = 0;
        elmx_answers(then, 0, elmx_no_text());
        return 0;
    }
    if (o->waiter) elmx_internal("two wait for a latch");
    elmx_wait(ELMX_AWAITS, then);
    o->waiter = elmx_host.now;
    elmx_host.now->code = latch;
    return 0;
}

static int64_t elmx_host_tell(int64_t latch) {
    elmx_owned *o = elmx_owned_of(latch);
    elmx_fiber *f = o->waiter;
    if (f == NULL) {
        o->told = 1;
        return 0;
    }
    o->waiter = NULL;
    elmx_answer(f, 0, elmx_no_text());
    return 0;
}

/* `f`, which waits for a latch, does so no more. */
static void elmx_latch_leave(elmx_fiber *f) {
    elmx_owned_of(f->code)->waiter = NULL;
    f->code = 0;
}

/* A group whose fibers go on while the one that made it does other things, until it disbands it. */
static int64_t elmx_host_band(int64_t unused) {
    int64_t group = elmx_host_group(unused);
    elmx_host.now->group = NULL;
    return group;
}

/* Cancels a band and goes on once its fibers have ended. */
static int64_t elmx_host_disband(int64_t group, elmx_w then) {
    elmx_group *g = elmx_group_of(group);
    if (elmx_host.now->group) elmx_internal("two groups at once");
    elmx_host.now->group = g;
    g->settled = 1;
    elmx_group_stop(g, elmx_host.now);
    return elmx_host_join(group, then);
}

/* Gives bytes back to a descriptor: they are received next. */
static int64_t elmx_host_put_back(int64_t handle, elmx_w text) {
    int fd = elmx_fd(handle);
    if (fd < 0) {
        elmx_drop(text);
        return -EBADF;
    }
    elmx_file *file = elmx_file_of(fd);
    if (file->back) text = elmx_str_append(text, file->back);
    file->back = 0;
    if (elmx_str_len(text) > 0) file->back = text;
    else elmx_drop(text);
    return 0;
}

/* A number kept with a descriptor while it is open. */
static int64_t elmx_host_note(int64_t handle, int64_t n) {
    int fd = elmx_fd(handle);
    if (fd < 0) return -EBADF;
    elmx_file_of(fd)->note = n;
    return 0;
}

static int64_t elmx_host_noted(int64_t handle) {
    int fd = elmx_fd(handle);
    return fd < 0 ? -EBADF : elmx_file_of(fd)->note;
}

/* The reader may still be taking the request body, or the next request may already be there. */
static int64_t elmx_host_hangup(int64_t handle, elmx_w then) {
    int fd = elmx_fd(handle);
    if (fd < 0 || !elmx_watch(fd) || elmx_files[fd].gone) {
        elmx_answers(then, 0, elmx_no_text());
    } else {
        elmx_wait(ELMX_HANGUP, then);
        elmx_files[fd].hangup = elmx_host.now;
        elmx_host.now->fd = fd;
    }
    return 0;
}

/* Tells the other side of a socket that nothing more comes. */
static int64_t elmx_host_finish(int64_t handle) {
    int fd = elmx_fd(handle);
    return fd < 0 ? -EBADF : shutdown(fd, SHUT_WR) == 0 ? 0 : -(int64_t)errno;
}
