/* What streams rest on (library/core/src/Stream.nuni): scopes, latches, and groups that outlive a step.
 *
 * A scope is what a running stream has opened and not closed yet: how to close each thing, and
 * scopes of its parts, in the order they were opened. Unwinding it closes them, the latest first,
 * each exactly once: a thing leaves the scope before its closing begins.
 *
 * All of these belong to one thread, as the fibers do that use them. */

typedef struct nuni_owned nuni_owned;

struct nuni_owned {
    /* The scope it is in, the one opened before it and after it there, and the last in it. */
    nuni_owned *outer, *under, *over, *top;
    /* What closes it; none for a scope and a latch. */
    nuni_w run;
    /* For a latch: the fiber that waits for it, and whether it was told so before one did. */
    nuni_fiber *waiter;
    uint8_t scope, told;
};

static nuni_owned *nuni_owned_of(int64_t n) { return (nuni_owned *)(intptr_t)n; }

static nuni_owned *nuni_owned_new(int64_t outer, nuni_w run) {
    nuni_owned *o = nuni_need(calloc(1, sizeof *o));
    o->run = run;
    if (outer) {
        o->outer = nuni_owned_of(outer);
        o->under = o->outer->top;
        if (o->under) o->under->over = o;
        o->outer->top = o;
    }
    return o;
}

static void nuni_owned_free(nuni_owned *o) {
    if (o->under) o->under->over = o->over;
    if (o->over) o->over->under = o->under;
    else if (o->outer) o->outer->top = o->under;
    free(o);
}

/* A new scope in another, or in none (0). */
static int64_t nuni_host_scope(int64_t outer) {
    nuni_owned *o = nuni_owned_new(outer, NUNI_NO_STEP);
    o->scope = 1;
    return (int64_t)(intptr_t)o;
}

/* Has a scope close something: `run` is called once and ends in nuni_host_closed. */
static int64_t nuni_host_own(int64_t scope, nuni_w run) {
    nuni_owned_new(scope, run);
    return 0;
}

/* A scope being closed, and how to go on then. */
typedef struct nuni_unwinding {
    struct nuni_unwinding *under;
    nuni_owned *all;
    nuni_w then;
} nuni_unwinding;

/* Closes the last thing in the scope, or goes on if there is none. */
static void nuni_unwind_one(void) {
    nuni_unwinding *u = nuni_host.now->after;
    nuni_owned *all = u->all;
    for (;;) {
        nuni_owned *o = all;
        while (o->top) o = o->top;
        nuni_w run = o->run;
        nuni_owned_free(o);
        if (o == all) break;
        if (run == NUNI_NO_STEP) continue;
        const nuni_w args[2] = {0, nuni_no_text()};
        nuni_apply(run, 2, args);
        return;
    }
    nuni_w then = u->then;
    nuni_host.now->after = u->under;
    free(u);
    if (nuni_host_mask(-1)) nuni_drop(then);
    else nuni_answers(then, 0, nuni_no_text());
}

/* Closes all in a scope, the latest first, and the scope. That is not interrupted, but if it was
 * to be, it does not go on. */
static int64_t nuni_host_unwind(int64_t scope, nuni_w then) {
    nuni_owned *empty = nuni_owned_of(scope);
    if (!empty->top && !nuni_stops(nuni_host.now) && nuni_host_deep(0) == NUNI_FALSE) {
        nuni_owned_free(empty);
        const nuni_w args[2] = {0, nuni_no_text()};
        nuni_apply(then, 2, args);
        return 0;
    }
    nuni_unwinding *u = nuni_need(malloc(sizeof *u));
    *u = (nuni_unwinding){nuni_host.now->after, nuni_owned_of(scope), then};
    nuni_host.now->after = u;
    nuni_host_mask(1);
    nuni_unwind_one();
    return 0;
}

/* What a scope closed is closed. */
static int64_t nuni_host_closed(int64_t unused) {
    (void)unused;
    if (nuni_host.now->after == NULL) nuni_internal("nothing was to be closed");
    nuni_unwind_one();
    return 0;
}

/* A latch of a scope: one fiber waits until another tells it. */
static int64_t nuni_host_latch(int64_t scope) { return (int64_t)(intptr_t)nuni_owned_new(scope, NUNI_NO_STEP); }

static int64_t nuni_host_await(int64_t latch, nuni_w then) {
    nuni_owned *o = nuni_owned_of(latch);
    if (o->told) {
        o->told = 0;
        nuni_answers(then, 0, nuni_no_text());
        return 0;
    }
    if (o->waiter) nuni_internal("two wait for a latch");
    nuni_wait(NUNI_AWAITS, then);
    o->waiter = nuni_host.now;
    nuni_host.now->code = latch;
    return 0;
}

static int64_t nuni_host_tell(int64_t latch) {
    nuni_owned *o = nuni_owned_of(latch);
    nuni_fiber *f = o->waiter;
    if (f == NULL) {
        o->told = 1;
        return 0;
    }
    o->waiter = NULL;
    nuni_answer(f, 0, nuni_no_text());
    return 0;
}

/* `f`, which waits for a latch, does so no more. */
static void nuni_latch_leave(nuni_fiber *f) {
    nuni_owned_of(f->code)->waiter = NULL;
    f->code = 0;
}

/* A group whose fibers go on while the one that made it does other things, until it disbands it. */
static int64_t nuni_host_band(int64_t unused) {
    int64_t group = nuni_host_group(unused);
    nuni_host.now->group = NULL;
    return group;
}

/* Cancels a band and goes on once its fibers have ended. */
static int64_t nuni_host_disband(int64_t group, nuni_w then) {
    nuni_group *g = nuni_group_of(group);
    if (nuni_host.now->group) nuni_internal("two groups at once");
    nuni_host.now->group = g;
    g->settled = 1;
    nuni_group_stop(g, nuni_host.now);
    return nuni_host_join(group, then);
}

/* Gives bytes back to a descriptor: they are received next. */
static int64_t nuni_host_put_back(int64_t handle, nuni_w text) {
    int fd = nuni_fd(handle);
    if (fd < 0) {
        nuni_drop(text);
        return -EBADF;
    }
    nuni_file *file = nuni_file_of(fd);
    if (file->back) text = nuni_str_append(text, file->back);
    file->back = 0;
    if (nuni_str_len(text) > 0) file->back = text;
    else nuni_drop(text);
    return 0;
}

/* The address of a connection's other end, without its port. An IPv4 one looks the same on a socket for both. */
static nuni_w nuni_host_peer(int64_t handle) {
    int fd = nuni_fd(handle);
    struct sockaddr_storage peer;
    socklen_t size = sizeof peer;
    char text[INET6_ADDRSTRLEN] = "";
    if (fd < 0 || getpeername(fd, (struct sockaddr *)&peer, &size) < 0) return nuni_no_text();
    if (peer.ss_family == AF_INET) {
        inet_ntop(AF_INET, &((struct sockaddr_in *)&peer)->sin_addr, text, sizeof text);
    } else if (peer.ss_family == AF_INET6) {
        const struct in6_addr *address = &((struct sockaddr_in6 *)&peer)->sin6_addr;
        if (IN6_IS_ADDR_V4MAPPED(address)) inet_ntop(AF_INET, address->s6_addr + 12, text, sizeof text);
        else inet_ntop(AF_INET6, address, text, sizeof text);
    }
    return nuni_str_of(text, (int64_t)strlen(text));
}

/* A number kept with a descriptor while it is open. */
static int64_t nuni_host_note(int64_t handle, int64_t n) {
    int fd = nuni_fd(handle);
    if (fd < 0) return -EBADF;
    nuni_file_of(fd)->note = n;
    return 0;
}

static int64_t nuni_host_noted(int64_t handle) {
    int fd = nuni_fd(handle);
    return fd < 0 ? -EBADF : nuni_file_of(fd)->note;
}

/* The reader may still be taking the request body, or the next request may already be there. */
static int64_t nuni_host_hangup(int64_t handle, nuni_w then) {
    int fd = nuni_fd(handle);
    if (fd < 0 || !nuni_watch(fd) || nuni_files[fd].gone) {
        nuni_answers(then, 0, nuni_no_text());
    } else {
        nuni_wait(NUNI_HANGUP, then);
        nuni_files[fd].hangup = nuni_host.now;
        nuni_host.now->fd = fd;
    }
    return 0;
}

/* Tells the other side of a socket that nothing more comes. */
static int64_t nuni_host_finish(int64_t handle) {
    int fd = nuni_fd(handle);
#ifdef NUNI_TLS
    if (fd >= 0 && nuni_tls_finish(fd, 0)) return 0;
#endif
    return fd < 0 ? -EBADF : shutdown(fd, SHUT_WR) == 0 ? 0 : -(int64_t)errno;
}
