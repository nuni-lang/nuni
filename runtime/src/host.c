/* What a program does with its host, for library/core's Task and the modules on it. A thread runs
 * the program, the only one but for its servers (cores.c), in fibers: a fiber is a chain of steps, each
 * a call of a callback, a closure of an Int and a String. A step ends by giving the fiber what it waits for and its next callback
 * (nuni_wait), or nothing, which ends the fiber. So a fiber has no stack of its own.
 *
 * A group is the fibers a waiting one started: they end before it goes on. Cancelling a fiber
 * drops what it waits for, cancels its groups and runs its cleanups, the latest first. What
 * cannot be undone halfway (a job of the pool, a masked step) ends first.
 *
 * Calls that block (files, name lookups, processes) are jobs of a few threads, which touch no
 * value of the program but the bytes of a string the job keeps. */

#include <arpa/inet.h>
#include <dirent.h>
#include <fcntl.h>
#include <linux/openat2.h>
#include <net/if.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <spawn.h>
#include <sys/epoll.h>
#include <sys/eventfd.h>
#include <sys/file.h>
#include <sys/inotify.h>
#include <sys/ioctl.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <termios.h>
#include <time.h>

extern char **environ;

enum { NUNI_RUNS, NUNI_READY, NUNI_READS, NUNI_WRITES, NUNI_SLEEPS, NUNI_WORKS, NUNI_JOINS, NUNI_ROOM, NUNI_CHANGES, NUNI_CALCULATES, NUNI_AWAITS, NUNI_EXITS, NUNI_HANGUP };

typedef struct nuni_fiber nuni_fiber;
typedef struct nuni_group nuni_group;
typedef struct nuni_job nuni_job;
typedef struct nuni_core nuni_core;
typedef struct nuni_calc nuni_calc;

typedef struct nuni_cleanup {
    struct nuni_cleanup *under;
    nuni_w run;
} nuni_cleanup;

struct nuni_fiber {
    /* Its neighbours in the queue of ready fibers, and among its group's. */
    nuni_fiber *next, *prev, *right, *left;
    nuni_group *of;
    /* The group it waits for, or made last and has not joined yet. */
    nuni_group *group;
    nuni_cleanup *cleanups;
    /* How it goes on once what it closes is closed (streams.c). */
    struct nuni_unwinding *after;
    struct nuni_transfer *transfer;
    struct nuni_child *child;
    nuni_fiber *next_waiter;
    /* The next step: a callback, 0 for none, and what it is called with. */
    nuni_w then;
    nuni_w text;
    int64_t code;
    double wakes;
    size_t heap;
    int32_t masked;
    int32_t fd;
    uint8_t waits, op, cancelled, timed;
    /* Whether `code` is a descriptor nobody has yet, closed if the step is never run. */
    uint8_t holds;
    /* Whether it goes before the others: it takes connections, which would else wait for a turn
     * of the queue each. */
    uint8_t first;
    /* Whether what it waits for ends when the program is to stop: nobody counts on it. */
    uint8_t idle;
    /* Whether it is getting something that is given back afterwards, and has nothing of it yet: while it waits for a cell
     * then, it can be cancelled in spite of its mask. */
    uint8_t untaken;
};

struct nuni_group {
    nuni_fiber *first, *waiter, *acceptor;
    int64_t live, room;
    nuni_w held;
    int settled;
    /* The threads that run some of its fibers, and the next group that has any (cores.c). */
    nuni_core *cores;
    nuni_group *next;
};

typedef struct {
    nuni_fiber *now, *first, *last, *root;
    nuni_fiber **timers;
    size_t ntimers, captimers;
    int epoll, event;
    int64_t steps, ready;
    /* Whether the running fiber has another step in this turn. */
    int unwound;
    const char *base;
    /* Jobs of this thread that are done, under the pool's lock. */
    nuni_job *done;
    /* The groups with fibers on other threads, and what this thread is to its own group's. */
    nuni_group *spread;
    nuni_core *core;
    /* Fibers whose cells have changed (cells.c). */
    struct nuni_waiting *changed;
    /* Calculations of this thread that are done, under their lock (compute.c). */
    nuni_calc *calculated;
} nuni_hosting;

NUNI_OWN nuni_hosting nuni_host;

/* Wakes a thread that waits, or is about to. */
static void nuni_wake(int event) {
    uint64_t one = 1;
    while (write(event, &one, sizeof one) < 0 && errno == EINTR) {}
}

/* The servers that end what they have begun before the program stops, and whether they do so now;
 * and those that are cancelled at once. */
static atomic_int nuni_servers, nuni_draining, nuni_listeners;

static void nuni_cell_leave(nuni_fiber *f);
#ifdef NUNI_COMPUTE
static void nuni_calc_leave(nuni_fiber *f);
static void nuni_calcs_done(void);
static int nuni_calcs_left(void);
#endif
static void nuni_latch_leave(nuni_fiber *f);
static void nuni_cells_heard(void);
static void nuni_cells_share(void);
static void nuni_cells_expect_shared(void);
static void nuni_cores_stop(nuni_group *g);
static void nuni_cores_drain(void);
static void nuni_cores_end(nuni_group *g);
static void nuni_cores_wait(nuni_group *g);
static void nuni_cores_heard(void);
static void nuni_core_left(nuni_core *c, nuni_group *g);

static nuni_w nuni_no_text(void) {
    static struct { nuni_w h, len, b; } none = {NUNI_STATIC_HDR(NUNI_STRING, 0, 0), 0, 0};
    return (nuni_w)&none;
}

static void *nuni_need(void *p) {
    if (p == NULL) nuni_out_of_memory();
    return p;
}

static double nuni_clock(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec * 1e3 + (double)t.tv_nsec / 1e6;
}

/* Standard output, written when full, before a thread waits, and as the program ends; at each write
 * if it is a terminal. All threads share it, so that what they print keeps its order. */

static struct {
    pthread_mutex_t lock;
    atomic_size_t len;
    int terminal, known;
    char bytes[1 << 16];
} nuni_out = {.lock = PTHREAD_MUTEX_INITIALIZER};

static _Noreturn void nuni_quit(int code);

static void nuni_put(const char *b, size_t n) {
    while (n > 0) {
        ssize_t k = write(1, b, n);
        if (k < 0 && errno == EINTR) continue;
        if (k < 0 && errno == EAGAIN) {
            struct pollfd p = {.fd = 1, .events = POLLOUT};
            poll(&p, 1, -1);
            continue;
        }
        if (k < 0) {
            nuni_out.len = 0;
            int error = errno;
            nuni_show();
            if (error == EPIPE) { /* As any program whose reader has gone. */
                signal(SIGPIPE, SIG_DFL);
                raise(SIGPIPE);
                _exit(141);
            }
            const char *why = strerror(error);
            nuni_say("cannot write to standard output: ", why, strlen(why));
            _exit(1);
        }
        b += k;
        n -= (size_t)k;
    }
}

static void nuni_flush_held(void) {
    size_t n = nuni_out.len;
    nuni_out.len = 0;
    if (n > 0) nuni_put(nuni_out.bytes, n);
}

static void nuni_flush(void) {
    if (atomic_load_explicit(&nuni_out.len, memory_order_relaxed) == 0) return;
    pthread_mutex_lock(&nuni_out.lock);
    nuni_flush_held();
    pthread_mutex_unlock(&nuni_out.lock);
}

/* `nuni_flush` for a thread out of stack. If it was printing it has the lock itself, and what is
 * printed is left; another thread has it for a moment only. */
static void nuni_flush_last(void) {
    for (int tries = 0; tries < 100; tries++) {
        if (pthread_mutex_trylock(&nuni_out.lock) == 0) {
            nuni_flush_held();
            return;
        }
        poll(NULL, 0, 1);
    }
}

/* Adds to standard output, whose lock the caller has. */
static void nuni_out_add(const char *b, size_t n) {
    if (n > sizeof nuni_out.bytes - nuni_out.len) nuni_flush_held();
    if (n >= sizeof nuni_out.bytes) {
        nuni_put(b, n);
        return;
    }
    memcpy(nuni_out.bytes + nuni_out.len, b, n);
    nuni_out.len += n;
}

/* Prints `s` and then `end`, with nothing of another thread between. */
static void nuni_print(int64_t fd, nuni_w s, const char *end) {
    nuni_turn();
    const char *b = nuni_str_bytes(s);
    size_t n = (size_t)nuni_str_len(s);
    if (fd != 1) {
        nuni_flush();
        struct iovec line[] = {{(char *)b, n}, {(char *)end, strlen(end)}};
        nuni_write_line((int)fd, line, 2);
        return;
    }
    pthread_mutex_lock(&nuni_out.lock);
    if (!nuni_out.known) {
        nuni_out.known = 1;
        nuni_out.terminal = isatty(1);
    }
    nuni_out_add(b, n);
    nuni_out_add(end, strlen(end));
    if (nuni_out.terminal) nuni_flush_held();
    pthread_mutex_unlock(&nuni_out.lock);
}

static int64_t nuni_host_print(int64_t fd, nuni_w s) {
    nuni_print(fd, s, "");
    return 0;
}

static int64_t nuni_host_print_line(int64_t fd, nuni_w s) {
    nuni_print(fd, s, "\n");
    return 0;
}

/* The terminal as it was before it hid what is typed. */
static struct termios nuni_shown;
static atomic_int nuni_hidden;

/* Has the terminal show what is typed again. A signal handler may call it. */
static void nuni_show(void) {
    if (atomic_exchange(&nuni_hidden, 0)) tcsetattr(0, TCSAFLUSH, &nuni_shown);
}

/* Hides what is typed (1), but for the end of the line, or shows it again (0). Nothing if standard input is no
 * terminal. */
static int64_t nuni_host_hide(int64_t hides) {
    if (!hides) {
        nuni_show();
        return 0;
    }
    if (nuni_hidden || tcgetattr(0, &nuni_shown) != 0) return 0;
    struct termios hidden = nuni_shown;
    hidden.c_lflag &= ~(tcflag_t)ECHO;
    hidden.c_lflag |= ECHONL;
    nuni_hidden = 1;
    if (tcsetattr(0, TCSAFLUSH, &hidden) != 0) nuni_hidden = 0;
    return 0;
}

/* The columns of the terminal at standard output, times 65,536, and its rows; 0 if it is none. */
static int64_t nuni_host_terminal(int64_t unused) {
    (void)unused;
    struct winsize size;
    if (ioctl(1, TIOCGWINSZ, &size) != 0 || size.ws_col == 0 || size.ws_row == 0) return 0;
    return (int64_t)size.ws_col << 16 | size.ws_row;
}

static _Noreturn void nuni_quit(int code) {
    nuni_turn();
    nuni_show();
    nuni_flush();
    _exit(code);
}

/* Standard input that cannot be read is not its end: what came of it is not all there was. */
static _Noreturn void nuni_unread(int error) {
    nuni_turn();
    nuni_show();
    nuni_flush();
    const char *why = strerror(error);
    nuni_say("cannot read standard input: ", why, strlen(why));
    _exit(1);
}

static _Noreturn nuni_w nuni_host_exit(int64_t code) { nuni_quit((int)(code & 0xFF)); }

/* Fibers. */

/* No callback: an immediate, so dropping it is nothing. */
#define NUNI_NO_STEP ((nuni_w)1)

static void nuni_enqueue(nuni_fiber *f) {
    f->waits = NUNI_READY;
    nuni_host.ready++;
    /* Deliver a settled result before another ready timer can beat its join.
     * A timeout's losing timer has no cleanup, so draining it and resuming
     * the waiter take consecutive turns at the front, even for nested joins.
     * Each turn unwinds to the loop. Actual cleanups can still wait. */
    int delivering = f->group && f->group->settled;
    int discarded = f->cancelled && !f->cleanups && f->then == NUNI_NO_STEP;
    if ((f->first || delivering || discarded) && nuni_host.first) {
        f->prev = NULL;
        f->next = nuni_host.first;
        nuni_host.first = nuni_host.first->prev = f;
        return;
    }
    f->next = NULL;
    f->prev = nuni_host.last;
    if (nuni_host.last) nuni_host.last->next = f;
    else nuni_host.first = f;
    nuni_host.last = f;
}

static void nuni_dequeue(nuni_fiber *f) {
    nuni_host.ready--;
    if (f->prev) f->prev->next = f->next;
    else nuni_host.first = f->next;
    if (f->next) f->next->prev = f->prev;
    else nuni_host.last = f->prev;
    f->next = f->prev = NULL;
}

static int64_t nuni_host_close(int64_t handle);
static void nuni_timer_remove(nuni_fiber *f);

static void nuni_child_cancel(nuni_fiber *f);
static void nuni_children_end(void);
static void nuni_child_ready(int64_t number);

/* Drops the step `f` would run next. */
static void nuni_forget(nuni_fiber *f) {
    if (f->child) nuni_child_cancel(f);
    if (f->holds) nuni_host_close(f->code);
    f->holds = 0;
    nuni_drop(f->then);
    nuni_drop(f->text);
    f->then = NUNI_NO_STEP;
    f->text = nuni_no_text();
}

/* Whether nothing may be interrupted now. */
static int nuni_masked(const nuni_fiber *f) {
    return f->masked > 0 && !(f->masked == 1 && f->untaken && f->waits == NUNI_CHANGES);
}

static int nuni_stops(const nuni_fiber *f) { return f->cancelled && !nuni_masked(f); }

/* What `f` waits for is there: its next step has `code` and `text`, consumed. */
static void nuni_answer(nuni_fiber *f, int64_t code, nuni_w text) {
    f->code = code;
    f->text = text;
    if (f->waits != NUNI_CHANGES) f->untaken = 0;
    if (f->timed) nuni_timer_remove(f);
    if (nuni_stops(f)) nuni_forget(f);
    nuni_enqueue(f);
}

static void nuni_wait(int waits, nuni_w then) {
    nuni_fiber *f = nuni_host.now;
    if (f == NULL || f->waits != NUNI_RUNS) nuni_internal("a step waits for two things");
    f->then = then;
    f->text = nuni_no_text();
    f->code = 0;
    f->waits = (uint8_t)waits;
}

/* The running fiber's step ends with its answer there. */
static void nuni_answers(nuni_w then, int64_t code, nuni_w text) {
    nuni_wait(NUNI_READY, then);
    nuni_host.now->untaken = 0;
    nuni_host.now->code = code;
    nuni_host.now->text = text;
    nuni_enqueue(nuni_host.now);
}

/* Whether a chain of steps has gone on long enough: deep in the stack, or many of them. */
static int64_t nuni_host_deep(int64_t unused) {
    (void)unused;
    const char *here = __builtin_frame_address(0);
    if (nuni_host.base - here < (1 << 16) && ++nuni_host.steps < 1024) return NUNI_FALSE;
    nuni_host.steps = 0;
    return NUNI_TRUE;
}

static int64_t nuni_host_later(nuni_w then) {
    nuni_answers(then, 0, nuni_no_text());
    return 0;
}

/* The next step of the running fiber, in the same turn: nothing comes between. */
static int64_t nuni_host_unwound(nuni_w then) {
    if (nuni_host.now->waits != NUNI_RUNS || nuni_host.unwound) nuni_internal("a step waits for two things");
    nuni_host.now->then = then;
    nuni_host.unwound = 1;
    return 0;
}

static int64_t nuni_host_push(nuni_w run) {
    nuni_cleanup *c = nuni_need(malloc(sizeof *c));
    c->run = run;
    c->under = nuni_host.now->cleanups;
    nuni_host.now->cleanups = c;
    return 0;
}

static nuni_w nuni_unclean(nuni_fiber *f) {
    nuni_cleanup *c = f->cleanups;
    nuni_w run = c->run;
    f->cleanups = c->under;
    free(c);
    return run;
}

static int64_t nuni_host_pop(int64_t unused) {
    (void)unused;
    if (nuni_host.now->cleanups == NULL) nuni_internal("no cleanup to take back");
    nuni_drop(nuni_unclean(nuni_host.now));
    return 0;
}

static void nuni_interrupt(void);

/* 2 is 1 for a fiber that begins to get something. */
static int64_t nuni_host_mask(int64_t by) {
    nuni_host.now->masked += by == 2 ? 1 : (int32_t)by;
    nuni_host.now->untaken = by == 2 && nuni_host.now->masked == 1;
    if (!nuni_host.now->masked) nuni_interrupt();
    return nuni_stops(nuni_host.now);
}

static nuni_group *nuni_group_of(int64_t g) { return (nuni_group *)(intptr_t)g; }

static void nuni_group_free(nuni_group *g) {
    if (g->cores) nuni_cores_end(g);
    nuni_drop(g->held);
    free(g);
}

static int64_t nuni_host_group(int64_t unused) {
    (void)unused;
    nuni_group *g = nuni_need(calloc(1, sizeof *g));
    g->held = NUNI_NO_STEP;
    if (nuni_host.now->group) nuni_internal("two groups at once");
    nuni_host.now->group = g;
    return (int64_t)(intptr_t)g;
}

static int64_t nuni_host_hold(int64_t group, nuni_w value) {
    nuni_group *g = nuni_group_of(group);
    nuni_drop(g->held);
    g->held = value;
    return 0;
}

/* Takes what the group holds. */
static nuni_w nuni_host_held(int64_t group) {
    nuni_group *g = nuni_group_of(group);
    nuni_w value = g->held;
    g->held = NUNI_NO_STEP;
    if (value == NUNI_NO_STEP) nuni_internal("a group holds nothing");
    return value;
}

static nuni_fiber *nuni_fiber_new(nuni_group *of, nuni_w then) {
    nuni_fiber *f = nuni_need(calloc(1, sizeof *f));
    f->then = then;
    f->text = nuni_no_text();
    f->of = of;
    f->fd = -1;
    if (of) {
        f->right = of->first;
        if (of->first) of->first->left = f;
        of->first = f;
        of->live++;
    }
    return f;
}

/* Starts a fiber in a group, its first step called with `code`: a descriptor it is to have, or
 * a number below 0. */
static int64_t nuni_host_fork(int64_t group, int64_t code, nuni_w then) {
    nuni_group *g = nuni_group_of(group);
    nuni_fiber *f = nuni_fiber_new(g, then);
    f->code = code;
    f->holds = code >= 0;
    if (g->settled) {
        f->cancelled = 1;
        nuni_forget(f);
    }
    nuni_enqueue(f);
    return 0;
}

static void nuni_group_ends(nuni_group *g) {
    nuni_fiber *f = g->waiter;
    if (g->live == 0 && f) {
        g->waiter = NULL;
        nuni_answer(f, 0, nuni_no_text());
    }
}

/* Goes on once all of a group's fibers have ended. */
static int64_t nuni_host_join(int64_t group, nuni_w then) {
    nuni_group *g = nuni_group_of(group);
    nuni_wait(NUNI_JOINS, then);
    g->waiter = nuni_host.now;
    nuni_group_ends(g);
    return 0;
}

/* Goes on once a group has fewer than `room` other fibers. */
static int64_t nuni_host_room(int64_t group, int64_t room, nuni_w then) {
    nuni_group *g = nuni_group_of(group);
    nuni_host.now->first = 1;
    if (g->live - 1 >= room && g->cores) nuni_cores_heard();
    if (g->live - 1 < room) {
        nuni_answers(then, 0, nuni_no_text());
        return 0;
    }
    nuni_wait(NUNI_ROOM, then);
    g->acceptor = nuni_host.now;
    g->room = room;
    if (g->cores) nuni_cores_wait(g);
    return 0;
}

static void nuni_cancel(nuni_fiber *f);

/* Settling spares the winner. Cancellation from outside stops every member. */
static void nuni_group_stop(nuni_group *g, nuni_fiber *except) {
    for (nuni_fiber *f = g->first; f; f = f->right)
        if (f != except) nuni_cancel(f);
    if (g->cores) nuni_cores_stop(g);
}

/* Ends a group early: its other fibers are cancelled, and `then` is the next step of the one
 * that waits for it. Only the first call of a group does something. */
static int64_t nuni_host_settle(int64_t group, nuni_w then) {
    nuni_group *g = nuni_group_of(group);
    if (g->settled || g->waiter == NULL || nuni_stops(g->waiter)) {
        nuni_drop(then);
        return 0;
    }
    g->settled = 1;
    nuni_drop(g->waiter->then);
    g->waiter->then = then;
    nuni_group_stop(g, nuni_host.now);
    return 0;
}

/* Timers: a binary heap, the first to wake at its top. */

static void nuni_timer_put(nuni_fiber *f, size_t i) {
    nuni_host.timers[i] = f;
    f->heap = i;
}

static void nuni_timer_sift(nuni_fiber *f, size_t i) {
    nuni_fiber **t = nuni_host.timers;
    while (i > 0 && t[(i - 1) / 2]->wakes > f->wakes) {
        nuni_timer_put(t[(i - 1) / 2], i);
        i = (i - 1) / 2;
    }
    for (;;) {
        size_t k = 2 * i + 1;
        if (k + 1 < nuni_host.ntimers && t[k + 1]->wakes < t[k]->wakes) k++;
        if (k >= nuni_host.ntimers || t[k]->wakes >= f->wakes) break;
        nuni_timer_put(t[k], i);
        i = k;
    }
    nuni_timer_put(f, i);
}

static void nuni_timer_remove(nuni_fiber *f) {
    nuni_fiber *last = nuni_host.timers[--nuni_host.ntimers];
    if (last != f) nuni_timer_sift(last, f->heap);
    f->timed = 0;
}

static void nuni_timer_set(nuni_fiber *f, double ms) {
    f->wakes = nuni_clock() + ms;
    f->timed = 1;
    if (nuni_host.ntimers == nuni_host.captimers)
        nuni_host.timers = nuni_grow(nuni_host.timers, &nuni_host.captimers, sizeof *nuni_host.timers);
    nuni_timer_sift(f, nuni_host.ntimers++);
}

static int64_t nuni_host_sleep(double ms, nuni_w then) {
    if (!(ms > 0)) return nuni_host_later(then);
    nuni_wait(NUNI_SLEEPS, then);
    nuni_timer_set(nuni_host.now, ms);
    return 0;
}

/* Descriptors: at most one fiber reads one and one writes it. An operation is tried first, and
 * waits only if the system says so; one that blocks (a pipe or terminal the program was given)
 * is asked first. */

typedef struct {
    nuni_fiber *reader, *writer, *hangup;
    /* Watched by epoll; may have something to read; its other end has gone. */
    uint8_t watched, readable, gone, blocks;
    /* With TLS: reading may wait until it can be written, and writing until it can be read; and what
     * of the two it was last. */
    uint8_t both;
    uint32_t needs;
    /* Whether epoll tells of it once and only when asked, and what it is asked for now. */
    uint8_t once_each;
    uint32_t asked;
    /* Nobody uses it for now, and whether it may come to that (`nuni_host_park`). */
    uint8_t parked, once;
    /* The last read got all it asked for. */
    uint8_t filled;
    /* Bytes given back, received before others, and a number for whoever reads it (streams.c). */
    nuni_w back;
    int64_t note;
    /* The descriptor's use this is about, 0 for none yet. */
    uint64_t use;
} nuni_file;

/* What this thread knows of each descriptor. */
NUNI_OWN nuni_file *nuni_files;
NUNI_OWN size_t nuni_nfiles;

/* What all threads know of one: its uses so far, twice, and 1 while it is open; and whether an
 * operation can block. */
typedef struct {
    _Atomic uint64_t use;
    /* The thread that has it, which alone closes it: another could close the next use of its number. */
    _Atomic(nuni_hosting *) owner;
#ifdef NUNI_TLS
    /* Its TLS (tls.c), if it has any. */
    _Atomic(struct nuni_tls *) tls;
#endif
    uint8_t blocks;
    /* Whether another thread than that has waited for it (nuni_watch). */
    atomic_uchar shared;
} nuni_slot;

#define NUNI_SLOTS 1024
static nuni_slot *_Atomic nuni_slots[1 << 20];

static nuni_slot *nuni_slot_of(int fd) {
    _Atomic(nuni_slot *) *at = &nuni_slots[(size_t)fd / NUNI_SLOTS];
    nuni_slot *some = atomic_load_explicit(at, memory_order_acquire);
    if (some == NULL) {
        nuni_slot *made = nuni_need(calloc(NUNI_SLOTS, sizeof *made));
        if (atomic_compare_exchange_strong(at, &some, made)) some = made;
        else free(made);
    }
    return &some[fd % NUNI_SLOTS];
}

static nuni_file *nuni_file_of(int fd) {
    if ((size_t)fd >= nuni_nfiles) {
        size_t n = nuni_nfiles ? nuni_nfiles : 64;
        while (n <= (size_t)fd) n *= 2;
        nuni_files = nuni_need(realloc(nuni_files, n * sizeof *nuni_files));
        memset(nuni_files + nuni_nfiles, 0, (n - nuni_nfiles) * sizeof *nuni_files);
        nuni_nfiles = n;
    }
    nuni_file *file = &nuni_files[fd];
    nuni_slot *slot = nuni_slot_of(fd);
    uint64_t use = atomic_load_explicit(&slot->use, memory_order_acquire);
    if (file->use != use) *file = (nuni_file){.use = use, .readable = 1, .blocks = slot->blocks};
    return file;
}

/* The low 31 bits name the descriptor, and the others say which use of it this is, so that one
 * closed is never taken for the next with its number. The three standard streams are their
 * numbers. */
static int64_t nuni_handle(int fd, uint64_t use) { return (int64_t)(use >> 1 << 31) | fd; }

static int nuni_blocks(int fd);

/* The handle of descriptor `fd`, just opened, which is the caller's; `asks` whether it may block. */
static int64_t nuni_file_open(int fd, int asks) {
    if ((size_t)fd / NUNI_SLOTS >= sizeof nuni_slots / sizeof *nuni_slots) {
        close(fd);
        return -EMFILE;
    }
    nuni_slot *slot = nuni_slot_of(fd);
    /* Skip a retired slot instead of reopening it forever. */
    while (slot->use >> 1 == UINT32_MAX) {
        int next = fcntl(fd, F_DUPFD_CLOEXEC, fd + 1);
        int error = errno;
        close(fd);
        if (next < 0) return -error;
        fd = next;
        slot = nuni_slot_of(fd);
    }
    slot->blocks = asks && nuni_blocks(fd);
    slot->owner = &nuni_host;
    slot->shared = 0;
    uint64_t use = (slot->use | 1) + 2;
    atomic_store_explicit(&slot->use, use, memory_order_release);
    return nuni_handle(fd, use);
}

static int nuni_fd(int64_t handle) {
    if (handle < 0) return -1;
    int fd = (int)(handle & INT32_MAX);
    if ((size_t)fd / NUNI_SLOTS >= sizeof nuni_slots / sizeof *nuni_slots) return -1;
    uint64_t use = atomic_load_explicit(&nuni_slot_of(fd)->use, memory_order_acquire);
    return use & 1 && nuni_handle(fd, use) == handle ? fd : -1;
}

/* Whether an operation on `fd` can block for longer than a disk takes. */
static int nuni_blocks(int fd) {
    int flags = fcntl(fd, F_GETFL);
    struct stat s;
    return flags >= 0 && !(flags & O_NONBLOCK) && !(fstat(fd, &s) == 0 && S_ISREG(s.st_mode));
}

enum { NUNI_IN = EPOLLIN | EPOLLRDHUP, NUNI_OUT = EPOLLOUT };

/* Has epoll tell this thread once of a descriptor that others use too, if `what` is so or becomes so. */
static int nuni_ask(int fd, nuni_file *file, uint32_t what) {
    if (file->both && what & (EPOLLIN | EPOLLOUT)) what = file->needs;
    what |= file->asked;
    if (file->once_each && what == file->asked) return 1;
    struct epoll_event e = {.events = what | EPOLLONESHOT, .data.u64 = (uint64_t)nuni_handle(fd, file->use)};
    if (epoll_ctl(nuni_host.epoll, file->watched ? EPOLL_CTL_MOD : EPOLL_CTL_ADD, fd, &e) != 0) return 0;
    file->watched = file->once_each = 1;
    file->asked = what;
    return 1;
}

/* Whether epoll will tell when `fd` can be used, for NUNI_IN or NUNI_OUT; if not, it always can.
 *
 * It tells the one thread that uses a descriptor of each change, asked once for all. Of one that several use,
 * such as a connection to a database, each would be woken by what is for one of them: they ask each time they wait. */
static int nuni_watch(int fd, uint32_t what) {
    nuni_file *file = nuni_file_of(fd);
    nuni_slot *slot = nuni_slot_of(fd);
    nuni_hosting *owner = slot->owner;
    /* The standard streams are nobody's. */
    if (owner && owner != &nuni_host && !slot->shared) slot->shared = 1;
    if (slot->shared) return nuni_ask(fd, file, what);
    if (file->watched) return 1;
    struct epoll_event e = {.events = EPOLLIN | EPOLLOUT | EPOLLRDHUP | EPOLLET, .data.u64 = (uint64_t)nuni_handle(fd, file->use)};
    if (epoll_ctl(nuni_host.epoll, EPOLL_CTL_ADD, fd, &e) != 0) return 0;
    file->watched = 1;
    return 1;
}

static int nuni_can(int fd, short what) {
    struct pollfd p = {.fd = fd, .events = what};
    return poll(&p, 1, 0) != 0;
}

enum { NUNI_CHUNK = 1 << 16 };

enum { NUNI_RECEIVE, NUNI_ACCEPT, NUNI_SEND, NUNI_SEND_PAIR, NUNI_CONNECT, NUNI_LINE, NUNI_SECURE,
       NUNI_PACKETS_IN, NUNI_PACKETS_OUT };

static nuni_w nuni_str_mend(const char *b, int64_t n);
static nuni_w nuni_bytes_slice(nuni_w s, int64_t from, int64_t to);

/* Standard input's bytes read and not used yet, by this thread: it is for one to read. */
NUNI_OWN struct {
    char *bytes;
    size_t at, len, cap;
    int ended;
} nuni_in;

/* Waits, if `fd` can be waited for. */
static int nuni_again(int fd, uint32_t what) {
    return errno == EINTR ? 1 : errno == EAGAIN && nuni_watch(fd, what) ? 0 : -1;
}

/* A large read, when the bytes are already waiting, can go straight into the result.
 * Do not allocate for bytes that a peer has only promised. */
static size_t nuni_read_size(int fd, int64_t limit) {
    if (limit <= (int64_t)NUNI_CHUNK) return (size_t)limit;
    int waiting;
    if (ioctl(fd, FIONREAD, &waiting) < 0 || waiting <= (int)NUNI_CHUNK) return NUNI_CHUNK;
    if (waiting > limit) waiting = (int)limit;
    if (waiting > (1 << 20)) waiting = 1 << 20;
    return nuni_fits((size_t)waiting + 24) ? (size_t)waiting : NUNI_CHUNK;
}

#ifdef NUNI_TLS
static struct nuni_tls *nuni_tls_hold(int fd, uint64_t use);
static ssize_t nuni_tls_get(struct nuni_tls *t, char *to, size_t max);
static ssize_t nuni_tls_put(struct nuni_tls *t, const char *from, size_t size);
static void nuni_tls_give_up(int fd);
static int nuni_tls_finish(int fd, int again);
static void nuni_tls_close(int fd);
static void nuni_tls_try(nuni_fiber *f);
static void nuni_tls_move(int fd, uint64_t use);
#define NUNI_HAS_TLS(fd) (atomic_load_explicit(&nuni_slot_of(fd)->tls, memory_order_acquire) != NULL)
#else
#define NUNI_HAS_TLS(fd) 0
#endif

/* `read` and `write`, in TLS if the descriptor has it. */
static ssize_t nuni_file_read(int fd, char *to, size_t max) {
#ifdef NUNI_TLS
    struct nuni_tls *t = nuni_tls_hold(fd, nuni_file_of(fd)->use);
    if (t) return nuni_tls_get(t, to, max);
    if (errno) return -1;
#endif
    return read(fd, to, max);
}

static ssize_t nuni_file_write(int fd, const char *from, size_t size) {
#ifdef NUNI_TLS
    struct nuni_tls *t = nuni_tls_hold(fd, nuni_file_of(fd)->use);
    if (t) return nuni_tls_put(t, from, size);
    if (errno) return -1;
#endif
    return write(fd, from, size);
}

/* What is written goes out at once. A connection on which nothing comes is asked after 30 seconds whether the other side is still there, and
 * fails a minute after it was gone: a network that is cut says nothing, and whoever only waits would wait forever. A socket that listens
 * gives this to each that it accepts. */
static void nuni_tcp_options(int fd) {
    const int one = 1, idle = 30, between = 10, times = 3;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
    setsockopt(fd, IPPROTO_TCP, TCP_KEEPIDLE, &idle, sizeof idle);
    setsockopt(fd, IPPROTO_TCP, TCP_KEEPINTVL, &between, sizeof between);
    setsockopt(fd, IPPROTO_TCP, TCP_KEEPCNT, &times, sizeof times);
    setsockopt(fd, SOL_SOCKET, SO_KEEPALIVE, &one, sizeof one);
}

/* Where a read goes that may get little. */
NUNI_OWN char nuni_input[NUNI_CHUNK];

static void nuni_try_read(nuni_fiber *f) {
    int fd = f->fd;
    nuni_file *file = nuni_file_of(fd);
    for (;;) {
        ssize_t n = -1;
        errno = EAGAIN;
        int last = f->idle && nuni_draining;
        if (file->blocks ? nuni_can(fd, POLLIN) || !nuni_watch(fd, NUNI_IN) : file->readable || !file->watched || last || NUNI_HAS_TLS(fd)) {
            if (f->op == NUNI_ACCEPT) {
                n = accept4(fd, NULL, NULL, SOCK_NONBLOCK | SOCK_CLOEXEC);
            } else {
                size_t max = nuni_read_size(fd, f->code);
                size_t len = (size_t)nuni_str_len(f->text);
                /* What gets much is read into its string. A request that gets little would
                 * have to touch, and give back, the memory of a whole chunk for it. */
                int copied = !len && file->watched && !file->filled && max <= NUNI_CHUNK;
                char *dest = nuni_input;
                nuni_w buffer = 0;
                if (copied) {
                } else if (len) {
                    buffer = f->text = nuni_str_reserve(f->text, len + max);
                    NUNI_F(buffer)[0] = len;
                    dest = (char *)(NUNI_F(buffer) + 1) + len;
                } else {
                    /* Nothing reserved while waiting. malloc can reuse a dropped chunk. */
                    buffer = nuni_str_new((int64_t)max, &dest);
                }
                n = nuni_file_read(fd, dest, max);
                if (n > 0) {
                    file->filled = (size_t)n == max;
                    if (copied) buffer = nuni_str_of(nuni_input, n);
                    if ((size_t)n < max && file->watched && !file->gone) file->readable = 0;
                    if (!len) {
                        nuni_drop(f->text);
                        /* A small request must not pin a whole chunk. Shrink in place
                         * where possible, keeping the allocator's charge accurate. */
                        if (!copied && NUNI_LARGE(NUNI_H(buffer)) && (size_t)n < max / 2)
                            buffer = nuni_resize_buffer(buffer, 16 + (((size_t)n + 7) & ~(size_t)7));
                    }
                    NUNI_F(buffer)[0] = len + (size_t)n;
                    nuni_answer(f, n, buffer);
                    return;
                }
                if (!len && !copied) {
                    int error = errno;
                    nuni_drop(buffer);
                    errno = error;
                }
            }
        }
        if (n < 0) {
            int next = nuni_again(fd, NUNI_IN);
            if (next > 0) continue;
            if (next == 0) {
                if (!file->gone) file->readable = 0;
                if (last) {
                    nuni_drop(f->text);
                    nuni_answer(f, f->op == NUNI_ACCEPT ? -ECANCELED : 0, nuni_no_text());
                    return;
                }
                f->waits = NUNI_READS;
                file->reader = f;
                return;
            }
            int error = errno;
            if (fd == 0) nuni_unread(error);
            nuni_drop(f->text);
            nuni_answer(f, -(int64_t)error, nuni_no_text());
            return;
        }
        if (f->op == NUNI_ACCEPT) {
            int64_t handle = nuni_file_open((int)n, 0);
            f->holds = handle >= 0;
            nuni_answer(f, handle, nuni_no_text());
            return;
        }
        nuni_drop(f->text);
        nuni_answer(f, n, nuni_no_text());
        return;
    }
}

static void nuni_try_write(nuni_fiber *f) {
    int fd = f->fd;
    nuni_file *file = nuni_file_of(fd);
    if (f->op == NUNI_CONNECT) {
        int error = 0;
        socklen_t size = sizeof error;
        if (!nuni_can(fd, POLLOUT)) {
            f->waits = NUNI_WRITES;
            file->writer = f;
            return;
        }
        getsockopt(fd, SOL_SOCKET, SO_ERROR, &error, &size);
        if (error) {
            f->holds = 0;
            nuni_host_close(f->code);
        }
        nuni_answer(f, error ? -(int64_t)error : f->code, nuni_no_text());
        return;
    }
    /* code counts all bytes sent, including any part of the first buffer. */
    int pair = f->op == NUNI_SEND_PAIR;
    nuni_w body = pair ? NUNI_F(f->text)[1] : f->text;
    nuni_w head = pair ? NUNI_F(f->text)[0] : 0;
    int64_t prefix = pair ? nuni_str_len(head) : 0;
    for (;;) {
        size_t left = (size_t)(prefix + nuni_str_len(body) - f->code);
        if (left == 0) break;
        ssize_t n = -1;
        errno = EAGAIN;
        if (f->code < prefix && NUNI_HAS_TLS(fd)) {
            n = nuni_file_write(fd, nuni_str_bytes(head) + f->code, (size_t)(prefix - f->code));
        } else if (f->code < prefix) {
            struct iovec parts[2] = {
                {(void *)(nuni_str_bytes(head) + f->code), (size_t)(prefix - f->code)},
                {(void *)nuni_str_bytes(body), (size_t)nuni_str_len(body)}
            };
            n = writev(fd, parts, 2);
        } else if (!file->blocks || nuni_can(fd, POLLOUT) || !nuni_watch(fd, NUNI_OUT)) {
            /* A pipe with room has it for this much. */
            if (file->blocks && left > 4096) left = 4096;
            n = nuni_file_write(fd, nuni_str_bytes(body) + (f->code - prefix), left);
        }
        if (n >= 0) {
            f->code += n;
            continue;
        }
        int next = nuni_again(fd, NUNI_OUT);
        if (next > 0) continue;
        if (next == 0) {
            f->waits = NUNI_WRITES;
            file->writer = f;
            return;
        }
        int64_t error = errno;
        nuni_drop(f->text);
        nuni_answer(f, -error, nuni_no_text());
        return;
    }
    nuni_drop(f->text);
    nuni_answer(f, 0, nuni_no_text());
}

/* The next line of standard input, if a whole one or the last has been read. */
static int nuni_take_line(nuni_fiber *f) {
    char *from = nuni_in.bytes + nuni_in.at;
    size_t have = nuni_in.len - nuni_in.at;
    char *end = have ? memchr(from, '\n', have) : NULL;
    if (end == NULL && !nuni_in.ended) return 0;
    if (have == 0) {
        nuni_answer(f, 0, nuni_no_text());
        return 1;
    }
    size_t n = end ? (size_t)(end - from) : have;
    nuni_in.at += n + (end != NULL);
    if (n > 0 && from[n - 1] == '\r') n--;
    nuni_answer(f, 1, nuni_str_mend(from, (int64_t)n));
    return 1;
}

static void nuni_try_line(nuni_fiber *f) {
    nuni_file *file = nuni_file_of(0);
    while (!nuni_take_line(f)) {
        if (nuni_in.at > 0) {
            memmove(nuni_in.bytes, nuni_in.bytes + nuni_in.at, nuni_in.len - nuni_in.at);
            nuni_in.len -= nuni_in.at;
            nuni_in.at = 0;
        }
        if (nuni_in.cap - nuni_in.len < NUNI_CHUNK) {
            nuni_in.cap = 2 * nuni_in.cap + NUNI_CHUNK;
            nuni_in.bytes = nuni_need(realloc(nuni_in.bytes, nuni_in.cap));
        }
        ssize_t n = -1;
        errno = EAGAIN;
        if (!file->blocks || nuni_can(0, POLLIN) || !nuni_watch(0, NUNI_IN))
            n = read(0, nuni_in.bytes + nuni_in.len, NUNI_CHUNK);
        if (n > 0) {
            nuni_in.len += (size_t)n;
            continue;
        }
        int next = n == 0 ? -1 : nuni_again(0, NUNI_IN);
        if (next == 0) {
            f->waits = NUNI_READS;
            file->reader = f;
            return;
        }
        if (next < 0 && n < 0) nuni_unread(errno);
        if (next < 0) nuni_in.ended = 1;
    }
}

#ifdef NUNI_UDP
static void nuni_packets_in(nuni_fiber *f);
static void nuni_packets_out(nuni_fiber *f);
static void nuni_packets_end(void);
#endif

static void nuni_try(nuni_fiber *f) {
#ifdef NUNI_UDP
    if (f->op == NUNI_PACKETS_IN || f->op == NUNI_PACKETS_OUT) {
        (f->op == NUNI_PACKETS_IN ? nuni_packets_in : nuni_packets_out)(f);
        return;
    }
#endif
#ifdef NUNI_TLS
    if (f->op == NUNI_SECURE) {
        nuni_tls_try(f);
        return;
    }
#endif
    if (f->op == NUNI_LINE) nuni_try_line(f);
    else if (f->op == NUNI_RECEIVE || f->op == NUNI_ACCEPT) nuni_try_read(f);
    else nuni_try_write(f);
}

/* The running fiber's step ends in operation `op` on `handle`. */
static void nuni_operate(int64_t handle, int op, int64_t code, nuni_w text, nuni_w then) {
    int fd = nuni_fd(handle);
    if (fd < 0) {
        nuni_drop(text);
        nuni_answers(then, -EBADF, nuni_no_text());
        return;
    }
    nuni_file *file = nuni_file_of(fd);
    if ((op == NUNI_SEND || op == NUNI_SEND_PAIR || op == NUNI_CONNECT || op == NUNI_PACKETS_OUT ? file->writer : file->reader) != NULL) {
        nuni_drop(text);
        nuni_answers(then, -EBUSY, nuni_no_text());
        return;
    }
    nuni_wait(NUNI_READS, then);
    nuni_fiber *f = nuni_host.now;
    f->fd = fd;
    f->op = (uint8_t)op;
    f->code = code;
    f->text = text;
    nuni_try(f);
}

static int64_t nuni_host_receive(int64_t fd, int64_t max, double ms, nuni_w then) {
    if (max < 1) max = 1;
    int known = nuni_fd(fd);
    nuni_file *file = known > 2 ? nuni_file_of(known) : NULL;
    if (file && file->back) {
        nuni_w text = file->back;
        file->back = 0;
        int64_t n = nuni_str_len(text);
        if (n > max) {
            file->back = nuni_bytes_slice(text, max, n);
            nuni_w first = nuni_bytes_slice(text, 0, max);
            nuni_drop(text);
            text = first;
            n = max;
        }
        nuni_answers(then, n, text);
        return 0;
    }
    if (fd == 0 && nuni_in.len > nuni_in.at) {
        size_t n = nuni_in.len - nuni_in.at;
        if ((int64_t)n > max) n = (size_t)max;
        nuni_w text = nuni_str_of(nuni_in.bytes + nuni_in.at, (int64_t)n);
        nuni_in.at += n;
        nuni_answers(then, (int64_t)n, text);
        return 0;
    }
    nuni_operate(fd, NUNI_RECEIVE, max, nuni_no_text(), then);
    if (ms > 0 && nuni_host.now->waits == NUNI_READS) nuni_timer_set(nuni_host.now, ms);
    return 0;
}

static int64_t nuni_host_receive_into(int64_t fd, nuni_w prefix, int64_t left, double ms, nuni_w then) {
    nuni_operate(fd, NUNI_RECEIVE, left, prefix, then);
    if (ms > 0 && nuni_host.now->waits == NUNI_READS) nuni_timer_set(nuni_host.now, ms);
    return 0;
}

/* Up to `max` bytes of a file on the disk from byte `at` on, wherever others read it. */
static int64_t nuni_host_read_at(int64_t handle, int64_t at, int64_t max, nuni_w then) {
    int fd = nuni_fd(handle);
    if (max > NUNI_CHUNK) max = NUNI_CHUNK;
    char *to;
    nuni_w text = nuni_str_new(max, &to);
    ssize_t n;
    do n = pread(fd, to, (size_t)max, at);
    while (n < 0 && errno == EINTR);
    int64_t code = n < 0 ? -(int64_t)errno : n;
    if (n < max) {
        nuni_w less = nuni_str_of(to, n < 0 ? 0 : n);
        nuni_drop(text);
        text = less;
    }
    nuni_answers(then, code, text);
    return 0;
}

static int64_t nuni_host_line(nuni_w then) {
    nuni_operate(0, NUNI_LINE, 0, nuni_no_text(), then);
    return 0;
}

static int64_t nuni_host_accept(int64_t fd, nuni_w then) {
    nuni_operate(fd, NUNI_ACCEPT, 0, nuni_no_text(), then);
    return 0;
}

static int64_t nuni_host_send(int64_t fd, nuni_w bytes, nuni_w then) {
    if (fd == 1) {
        nuni_host_print(1, bytes);
        nuni_drop(bytes);
        nuni_answers(then, 0, nuni_no_text());
        return 0;
    }
    if (fd == 2) nuni_flush();
    nuni_operate(fd, NUNI_SEND, 0, bytes, then);
    return 0;
}

/* Keep both references together across partial writes, close and cancellation. */
static int64_t nuni_host_send_pair(int64_t fd, nuni_w head, nuni_w body, nuni_w then) {
    nuni_w pair = nuni_con(0, 2, 2);
    NUNI_F(pair)[0] = head;
    NUNI_F(pair)[1] = body;
    nuni_operate(fd, NUNI_SEND_PAIR, 0, pair, then);
    return 0;
}

static void nuni_transfer_leave(nuni_fiber *f);
static void nuni_transfer_end(nuni_fiber *f, int64_t code);
static void nuni_transfer_run(nuni_fiber *f);

static int64_t nuni_host_close(int64_t handle) {
    int fd = nuni_fd(handle);
    if (fd < 3) return 0;
    if (nuni_slot_of(fd)->owner != &nuni_host) return -EPERM;
    nuni_file *file = nuni_file_of(fd);
    /* Before it is closed: another thread may then have it at once. */
    nuni_slot_of(fd)->use = file->use & ~UINT64_C(1);
#ifdef NUNI_TLS
    nuni_tls_close(fd);
#endif
    nuni_fiber *waiting[2] = {file->reader, file->writer};
    if (file->hangup) nuni_answer(file->hangup, 0, nuni_no_text());
    if (file->back) nuni_drop(file->back);
    *file = (nuni_file){0};
    for (int i = 0; i < 2; i++) {
        if (!waiting[i]) continue;
        if (waiting[i]->transfer) {
            if (waiting[i]->waits == NUNI_READY) nuni_dequeue(waiting[i]);
            nuni_transfer_end(waiting[i], -EBADF - 1000 * i);
            continue;
        }
        nuni_drop(waiting[i]->text);
        nuni_answer(waiting[i], -EBADF, nuni_no_text());
    }
    return close(fd) == 0 || errno == EINTR ? 0 : -(int64_t)errno;
}

/* The address of `host`, written as numbers or `localhost`, and its length; 0 if it is a name. */
static socklen_t nuni_address(const char *host, int64_t port, struct sockaddr_storage *at) {
    memset(at, 0, sizeof *at);
    struct sockaddr_in *v4 = (struct sockaddr_in *)at;
    struct sockaddr_in6 *v6 = (struct sockaddr_in6 *)at;
    if (strcmp(host, "localhost") == 0) host = "127.0.0.1";
    if (inet_pton(AF_INET, host, &v4->sin_addr) == 1) {
        v4->sin_family = AF_INET;
        v4->sin_port = htons((uint16_t)port);
        return sizeof *v4;
    }
    /* `fe80::1%eth0`: an address that only counts at one of the machine's networks. */
    const char *scope = strchr(host, '%');
    char bare[INET6_ADDRSTRLEN];
    if (scope) {
        if ((size_t)(scope - host) >= sizeof bare) return 0;
        memcpy(bare, host, (size_t)(scope - host));
        bare[scope - host] = 0;
        host = bare;
        char *end;
        unsigned long number = strtoul(scope + 1, &end, 10);
        v6->sin6_scope_id = scope[1] && !*end ? (uint32_t)number : if_nametoindex(scope + 1);
        if (v6->sin6_scope_id == 0) return 0;
    }
    if (inet_pton(AF_INET6, host, &v6->sin6_addr) == 1) {
        v6->sin6_family = AF_INET6;
        v6->sin6_port = htons((uint16_t)port);
        return sizeof *v6;
    }
    return 0;
}

/* An address as text, always in the same way: one of IPv4 as such, also if it is written as one of IPv6. */
enum { NUNI_ADDRESS = INET6_ADDRSTRLEN + 12 };
static void nuni_address_text(const struct sockaddr_storage *at, char text[NUNI_ADDRESS]) {
    if (at->ss_family == AF_INET) {
        inet_ntop(AF_INET, &((const struct sockaddr_in *)at)->sin_addr, text, NUNI_ADDRESS);
        return;
    }
    const struct sockaddr_in6 *v6 = (const struct sockaddr_in6 *)at;
    if (IN6_IS_ADDR_V4MAPPED(&v6->sin6_addr)) {
        inet_ntop(AF_INET, v6->sin6_addr.s6_addr + 12, text, NUNI_ADDRESS);
        return;
    }
    inet_ntop(AF_INET6, &v6->sin6_addr, text, NUNI_ADDRESS);
    size_t n = strlen(text);
    if (v6->sin6_scope_id) snprintf(text + n, NUNI_ADDRESS - n, "%%%u", v6->sin6_scope_id);
}

/* A C string of `s`, or NULL if a zero byte would end it early. */
static char *nuni_c_string(nuni_w s) {
    size_t n = (size_t)nuni_str_len(s);
    if (n > 0 && memchr(nuni_str_bytes(s), 0, n)) return NULL;
    char *c = nuni_need(malloc(n + 1));
    memcpy(c, nuni_str_bytes(s), n);
    c[n] = 0;
    return c;
}

/* An address as `nuni_address_text` writes it, or no text if `s` is none. */
static nuni_w nuni_host_address(nuni_w s) {
    char *name = nuni_c_string(s), text[NUNI_ADDRESS] = "";
    struct sockaddr_storage at;
    if (name && strcmp(name, "localhost") != 0 && nuni_address(name, 0, &at) != 0) nuni_address_text(&at, text);
    free(name);
    return *text ? nuni_str_of(text, (int64_t)strlen(text)) : nuni_no_text();
}

static int64_t nuni_listen_at(const char *host, int64_t port) {
    struct sockaddr_storage at;
    socklen_t size = port < 0 || port > 65535 ? 0 : nuni_address(host, port, &at);
    if (size == 0) return -EINVAL;
    int fd = socket(at.ss_family, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (fd < 0) return -(int64_t)errno;
    int one = 1;
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    nuni_tcp_options(fd);
    if (bind(fd, (struct sockaddr *)&at, size) != 0 || listen(fd, 4096) != 0) {
        int64_t error = errno;
        close(fd);
        return -error;
    }
    return nuni_file_open(fd, 0);
}

static int64_t nuni_host_listen(nuni_w host, int64_t port) {
    char *name = nuni_c_string(host);
    if (name == NULL) return -EINVAL;
    int64_t fd = nuni_listen_at(name, port);
    free(name);
    return fd;
}

/* The address of a socket that is a file, and its length; an error below 0. */
static int64_t nuni_path_address(nuni_w path, struct sockaddr_un *at) {
    size_t n = (size_t)nuni_str_len(path);
    if (n == 0) return -ENOENT;
    if (memchr(nuni_str_bytes(path), 0, n)) return -EINVAL;
    if (n >= sizeof at->sun_path) return -ENAMETOOLONG;
    memset(at, 0, sizeof *at);
    at->sun_family = AF_UNIX;
    memcpy(at->sun_path, nuni_str_bytes(path), n);
    return (int64_t)sizeof *at;
}

/* Whether the socket at a path is of a server that ended without removing it. */
static int nuni_abandoned(const struct sockaddr_un *at) {
    struct stat s;
    if (lstat(at->sun_path, &s) != 0 || !S_ISSOCK(s.st_mode)) return 0;
    int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (fd < 0) return 0;
    int refused = connect(fd, (const struct sockaddr *)at, sizeof *at) != 0 && errno == ECONNREFUSED;
    close(fd);
    return refused;
}

/* Listens at a path. One server does so at a time in a directory, which it locks: else two that find an abandoned socket
 * could each remove the other's, or one take a socket for abandoned that does not listen yet. */
static int64_t nuni_host_listen_at(nuni_w path) {
    struct sockaddr_un at;
    int64_t error = nuni_path_address(path, &at);
    if (error < 0) return error;
    int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (fd < 0) return -(int64_t)errno;
    char *slash = strrchr(at.sun_path, '/'), above[sizeof at.sun_path + 1] = ".";
    if (slash) snprintf(above, sizeof above, "%.*s/", (int)(slash - at.sun_path), at.sun_path);
    int lock = open(above, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    /* Not for long: it may be locked by a program that does something else. */
    for (int i = 0; lock >= 0 && i < 100 && flock(lock, LOCK_EX | LOCK_NB) != 0; i++) usleep(1000);
    int bound = bind(fd, (struct sockaddr *)&at, sizeof at);
    if (bound != 0 && errno == EADDRINUSE) {
        if (nuni_abandoned(&at)) unlink(at.sun_path);
        bound = bind(fd, (struct sockaddr *)&at, sizeof at);
    }
    error = bound == 0 && listen(fd, 4096) == 0 ? 0 : -(int64_t)errno;
    struct stat s = {0};
    if (error == 0) stat(at.sun_path, &s);
    if (lock >= 0) close(lock);
    if (error < 0) {
        close(fd);
        return error;
    }
    int64_t handle = nuni_file_open(fd, 0);
    if (handle >= 0) nuni_file_of(nuni_fd(handle))->note = (int64_t)s.st_ino;
    return handle;
}

/* Closes a listening socket, and removes it if it is a file, and still this one. */
static int64_t nuni_host_unlisten(int64_t handle) {
    int fd = nuni_fd(handle);
    struct sockaddr_un at = {0};
    socklen_t size = sizeof at;
    struct stat s;
    if (fd >= 0 && getsockname(fd, (struct sockaddr *)&at, &size) == 0 && at.sun_family == AF_UNIX
        && lstat(at.sun_path, &s) == 0 && S_ISSOCK(s.st_mode) && (int64_t)s.st_ino == nuni_file_of(fd)->note)
        unlink(at.sun_path);
    return nuni_host_close(handle);
}

/* The port a listening socket has: the system chooses one for port 0. */
static int64_t nuni_host_port(int64_t fd) {
    struct sockaddr_storage at;
    socklen_t size = sizeof at;
    if (getsockname(nuni_fd(fd), (struct sockaddr *)&at, &size) != 0) return 0;
    return ntohs(at.ss_family == AF_INET6 ? ((struct sockaddr_in6 *)&at)->sin6_port
                                          : ((struct sockaddr_in *)&at)->sin_port);
}

/* The pool. */

/* The numbers are those of `Host.numberOf`. */
enum { NUNI_READ_FILE = 0, NUNI_WRITE_FILE = 1, NUNI_APPEND_FILE = 2, NUNI_REMOVE = 3, NUNI_RENAME = 4,
       NUNI_MAKE_DIRECTORY = 5, NUNI_LIST_DIRECTORY = 6, NUNI_INFO = 7, NUNI_OPEN_READ = 8,
       NUNI_OPEN_WRITE = 9, NUNI_LOOKUP = 10, NUNI_PROCESS = 11, NUNI_SQL = 12, NUNI_START = 13,
       NUNI_HASH_PASSWORD = 14, NUNI_CHECK_PASSWORD = 15, NUNI_SYNC = 16, NUNI_TRUNCATE = 17,
       NUNI_WATCH = 18, NUNI_READ_LINK = 19, NUNI_REMOVE_ALL = 20, NUNI_COPY = 21, NUNI_REPLACE = 22,
       NUNI_TEMPORARY = 23 };

struct nuni_job {
    struct nuni_child *child;
    nuni_job *next;
    nuni_fiber *fiber;
    nuni_hosting *host; /* The thread that waits for it, or NULL if it no longer does. */
    int op;
    /* What it is given: a path (a host, a program), and bytes the fiber keeps. */
    char *path;
    const char *data;
    size_t size;
    /* What it gives. */
    int64_t code;
    char *bytes;
    size_t len, cap;
    pid_t pid;
    int wake; /* An event that ends the wait for what the process writes. */
    int stop;
    void (*stopped)(nuni_job *); /* Told of `stop`, if it is not NULL. */
};

#define NUNI_POOL_THREADS 4

static struct {
    pthread_mutex_t lock;
    pthread_cond_t work;
    nuni_job *first, *last;
    int idle, threads;
} nuni_jobs = {.lock = PTHREAD_MUTEX_INITIALIZER, .work = PTHREAD_COND_INITIALIZER};

static void nuni_job_room(nuni_job *j, size_t more) {
    if (j->cap - j->len >= more) return;
    size_t cap = j->cap ? 2 * j->cap : 4096;
    while (cap - j->len < more) cap *= 2;
    j->bytes = nuni_need(realloc(j->bytes, cap));
    j->cap = cap;
}

static void nuni_job_add(nuni_job *j, const char *b, size_t n) {
    if (n == 0) return;
    nuni_job_room(j, n);
    memcpy(j->bytes + j->len, b, n);
    j->len += n;
}

static int64_t nuni_read_file(nuni_job *j) {
    int fd = open(j->path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) return -(int64_t)errno;
    struct stat s;
    if (fstat(fd, &s) == 0 && s.st_size > 0) nuni_job_room(j, (size_t)s.st_size + 1);
    int64_t error = 0;
    for (;;) {
        nuni_job_room(j, 1);
        ssize_t n = read(fd, j->bytes + j->len, j->cap - j->len);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) error = -(int64_t)errno;
        if (n <= 0) break;
        j->len += (size_t)n;
    }
    close(fd);
    return error;
}

static int64_t nuni_write_file(nuni_job *j, int how) {
    int fd = open(j->path, O_WRONLY | O_CREAT | O_CLOEXEC | how, 0666);
    if (fd < 0) return -(int64_t)errno;
    int64_t error = 0;
    for (size_t at = 0; at < j->size;) {
        ssize_t n = write(fd, j->data + at, j->size - at);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) {
            error = -(int64_t)errno;
            break;
        }
        at += (size_t)n;
    }
    if (close(fd) != 0 && error == 0 && errno != EINTR) error = -(int64_t)errno;
    return error;
}

/* Makes a directory and those above it; one that exists is fine. */
static int64_t nuni_make_directory(char *path) {
    for (char *p = path + (*path == '/');; p++) {
        char c = *p;
        if (c != '/' && c != 0) continue;
        *p = 0;
        int failed = *path != 0 && mkdir(path, 0777) != 0 ? errno : 0;
        struct stat s;
        if (failed && stat(path, &s) == 0) failed = S_ISDIR(s.st_mode) ? 0 : ENOTDIR;
        *p = c;
        if (failed) return -(int64_t)failed;
        if (c == 0) return 0;
    }
}

static int64_t nuni_list_directory(nuni_job *j) {
    DIR *d = opendir(j->path);
    if (d == NULL) return -(int64_t)errno;
    struct dirent *e;
    while (errno = 0, (e = readdir(d)) != NULL)
        if (strcmp(e->d_name, ".") != 0 && strcmp(e->d_name, "..") != 0)
            nuni_job_add(j, e->d_name, strlen(e->d_name) + 1);
    int64_t error = -(int64_t)errno;
    closedir(d);
    return error;
}

/* `kind size modified`: 0 a file, 1 a directory, 2 something else; bytes; microseconds since 1970. */
static int64_t nuni_file_info(nuni_job *j) {
    struct stat s;
    if (stat(j->path, &s) != 0) return -(int64_t)errno;
    char line[96];
    int n = snprintf(line, sizeof line, "%d %lld %lld", S_ISREG(s.st_mode) ? 0 : S_ISDIR(s.st_mode) ? 1 : 2,
                     (long long)s.st_size, (long long)s.st_mtim.tv_sec * 1000000 + s.st_mtim.tv_nsec / 1000);
    nuni_job_add(j, line, (size_t)n);
    return 0;
}

/* Where a symbolic link leads, or 1 if it is none. */
static int64_t nuni_read_link(nuni_job *j) {
    char to[PATH_MAX];
    ssize_t n = readlink(j->path, to, sizeof to);
    if (n < 0) return errno == EINVAL ? 1 : -(int64_t)errno;
    nuni_job_add(j, to, (size_t)n);
    return 0;
}

/* Goes on once what is at the path is on the disk, and its name in its directory. */
static int64_t nuni_sync(nuni_job *j) {
    int fd = open(j->path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) return -(int64_t)errno;
    int64_t error = fsync(fd) == 0 ? 0 : -(int64_t)errno;
    close(fd);
    if (error) return error;
    /* `..` of a directory, as its own path may end in one. */
    size_t len = strlen(j->path);
    char *above = nuni_need(malloc(len + 4));
    memcpy(above, j->path, len + 1);
    struct stat s;
    char *slash;
    if (stat(above, &s) == 0 && S_ISDIR(s.st_mode)) strcpy(above + len, "/..");
    else if ((slash = strrchr(above, '/'))) slash[1] = 0;
    else strcpy(above, ".");
    fd = open(above, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    free(above);
    if (fd < 0) return -(int64_t)errno;
    /* Some file systems have no such call for directories. */
    if (fsync(fd) != 0 && errno != EINVAL) error = -(int64_t)errno;
    close(fd);
    return error;
}

/* Watching directories. The system tells of those it is asked about, not of those in them: each is asked about, and
 * new ones as they come (File.watch). */

#define NUNI_CHANGED (IN_CREATE | IN_MODIFY | IN_CLOSE_WRITE | IN_DELETE | IN_MOVED_FROM | IN_MOVED_TO)

/* Watches the directory at the path, and if asked to all below it. The data are the descriptor of what watches and
 * whether to go below. Gives `number path` for each directory and `- path` for all else in them. */
static int64_t nuni_watch_tree(nuni_job *j) {
    char *end;
    int fd = (int)(strtoll(j->data, &end, 10) & INT32_MAX), below = end[1] == '1';
    char **left = NULL;
    size_t len = 0, cap = 0;
    int64_t error = 0;
    left = nuni_grow(left, &cap, sizeof *left);
    left[len++] = nuni_need(strdup(j->path));
    while (len > 0) {
        char *path = left[--len];
        /* Before it is read, so that nothing gets lost in between. A link is followed only at the start: it may lead
         * back up. */
        int first = j->len == 0;
        int number = inotify_add_watch(fd, path, NUNI_CHANGED | IN_ONLYDIR | IN_EXCL_UNLINK | (first ? 0 : IN_DONT_FOLLOW));
        if (number < 0 && (first || errno == ENOSPC || errno == ENOMEM)) error = -(int64_t)errno;
        DIR *d = number < 0 || !below ? NULL : opendir(path);
        if (number >= 0) {
            char text[16];
            int n = snprintf(text, sizeof text, "%d ", number);
            nuni_job_add(j, text, (size_t)n);
            nuni_job_add(j, path, strlen(path) + 1);
        }
        size_t at = strlen(path);
        for (struct dirent *e; d && !error && (e = readdir(d));) {
            if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
            size_t n = strlen(e->d_name);
            char *in = nuni_need(malloc(at + n + 2));
            memcpy(in, path, at);
            size_t slash = at > 0 && path[at - 1] != '/';
            if (slash) in[at] = '/';
            memcpy(in + at + slash, e->d_name, n + 1);
            struct stat s;
            if (e->d_type == DT_DIR || (e->d_type == DT_UNKNOWN && lstat(in, &s) == 0 && S_ISDIR(s.st_mode))) {
                if (len == cap) left = nuni_grow(left, &cap, sizeof *left);
                left[len++] = in;
                continue;
            }
            nuni_job_add(j, "- ", 2);
            nuni_job_add(j, in, strlen(in) + 1);
            free(in);
        }
        if (d) closedir(d);
        free(path);
        if (error) break;
    }
    while (len > 0) free(left[--len]);
    free(left);
    if (error) j->len = 0;
    return error;
}

static int64_t nuni_host_watcher(int64_t unused) {
    (void)unused;
    int fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
    return fd < 0 ? -(int64_t)errno : nuni_file_open(fd, 0);
}

static int64_t nuni_host_unwatch(int64_t handle, int64_t number) {
    int fd = nuni_fd(handle);
    return fd >= 0 && inotify_rm_watch(fd, (int)number) == 0 ? 0 : -EBADF;
}

/* What the system told of changes, as text: `what number name` and a zero byte for each. `what` is `d` for a new
 * directory, `m` for one moved away, `x` for the end of a watch, `o` if some were lost, and `c` for all else. A name
 * is as the system has it, which need not be UTF-8. */
static nuni_w nuni_host_changes(nuni_w told) {
    const char *b = nuni_str_bytes(told);
    size_t n = (size_t)nuni_str_len(told);
    nuni_job j = {0};
    for (size_t at = 0; at + sizeof(struct inotify_event) <= n;) {
        struct inotify_event e;
        memcpy(&e, b + at, sizeof e);
        const char *name = b + at + sizeof e;
        at += sizeof e + e.len;
        int directory = (e.mask & IN_ISDIR) != 0;
        char what = e.mask & IN_Q_OVERFLOW ? 'o' : e.mask & IN_IGNORED ? 'x' : directory && e.mask & (IN_CREATE | IN_MOVED_TO) ? 'd'
                    : directory && e.mask & IN_MOVED_FROM ? 'm' : 'c';
        if (what == 'c' && e.len == 0) continue;
        char text[24];
        int k = snprintf(text, sizeof text, "%c %d ", what, e.wd);
        nuni_job_add(&j, text, (size_t)k);
        if (e.len) nuni_job_add(&j, name, strnlen(name, e.len));
        nuni_job_add(&j, "", 1);
    }
    nuni_w text = j.len ? nuni_str_of(j.bytes, (int64_t)j.len) : nuni_no_text();
    free(j.bytes);
    return text;
}

/* The addresses of a host, as numbers, a zero byte after each; -EHOSTUNREACH if there is none. */
static int64_t nuni_lookup(nuni_job *j) {
    struct addrinfo want = {.ai_socktype = SOCK_STREAM}, *all;
    if (getaddrinfo(j->path, NULL, &want, &all) != 0) return -EHOSTUNREACH;
    for (struct addrinfo *a = all; a; a = a->ai_next) {
        if (a->ai_family != AF_INET && a->ai_family != AF_INET6) continue;
        struct sockaddr_storage one = {0};
        memcpy(&one, a->ai_addr, a->ai_addrlen);
        char name[NUNI_ADDRESS];
        nuni_address_text(&one, name);
        size_t at = 0;
        while (at < j->len && strcmp(j->bytes + at, name) != 0) at += strlen(j->bytes + at) + 1;
        if (at == j->len) nuni_job_add(j, name, strlen(name) + 1);
    }
    freeaddrinfo(all);
    return j->len ? 0 : -EHOSTUNREACH;
}

/* Both process APIs use the same argument encoding and child environment. */
static int nuni_spawn_program(nuni_job *j, const int stdio[3], pid_t *pid, int wake) {
    if (j->size && j->data[j->size - 1]) return EINVAL;
    size_t n = 0;
    for (size_t i = 0; i < j->size; i++) n += j->data[i] == 0;
    char **argv = nuni_need(malloc((n + 2) * sizeof *argv));
    argv[0] = j->path;
    const char *at = j->data;
    for (size_t i = 0; i < n; i++, at += strlen(at) + 1) argv[i + 1] = (char *)at;
    argv[n + 1] = NULL;
    posix_spawn_file_actions_t files;
    posix_spawnattr_t how;
    sigset_t none, pipes;
    sigemptyset(&none);
    sigemptyset(&pipes);
    sigaddset(&pipes, SIGPIPE);
    int error = posix_spawn_file_actions_init(&files);
    if (error) goto done;
    for (int i = 0; i < 3 && !error; i++)
        error = stdio[i] < 0 ? posix_spawn_file_actions_addopen(&files, i, "/dev/null", O_RDONLY, 0)
                             : posix_spawn_file_actions_adddup2(&files, stdio[i], i);
    if (!error) error = posix_spawn_file_actions_addclosefrom_np(&files, 3);
    if (!error) error = posix_spawnattr_init(&how);
    if (!error) {
        posix_spawnattr_setflags(&how, POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_SETSIGDEF);
        posix_spawnattr_setsigmask(&how, &none);
        posix_spawnattr_setsigdefault(&how, &pipes);
        pthread_mutex_lock(&nuni_jobs.lock);
        error = j->stop ? ECANCELED : posix_spawnp(pid, j->path, &files, &how, argv, environ);
        if (!error && wake >= 0) j->pid = *pid, j->wake = wake;
        pthread_mutex_unlock(&nuni_jobs.lock);
        posix_spawnattr_destroy(&how);
    }
    posix_spawn_file_actions_destroy(&files);
done:
    free(argv);
    return error;
}

/* Runs a program to its end with no input. `data` is its arguments, each followed by a zero
 * byte. Gives its exit code (128 and the signal's number if one ended it) and the length of what
 * it wrote to standard output, a space, that, and what it wrote to standard error. */
static int64_t nuni_process(nuni_job *j) {
    int out[2], err[2], wake = eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC);
    if (wake < 0) {
        return -(int64_t)errno;
    }
    if (pipe2(out, O_CLOEXEC) != 0) {
        close(wake);
        return -(int64_t)errno;
    }
    if (pipe2(err, O_CLOEXEC) != 0) {
        int64_t error = errno;
        close(wake), close(out[0]), close(out[1]);
        return -error;
    }
    pid_t pid = 0;
    int failed = nuni_spawn_program(j, (int[]){-1, out[1], err[1]}, &pid, wake);
    close(out[1]);
    close(err[1]);
    nuni_job errors = {0};
    struct pollfd p[3] = {
        {.fd = out[0], .events = POLLIN}, {.fd = err[0], .events = POLLIN}, {.fd = wake, .events = POLLIN}};
    for (int open = failed ? 0 : 2; open > 0;) {
        if (poll(p, 3, -1) < 0) continue;
        if (p[2].revents) break; /* Cancelled. What the process started may hold the pipes for long. */
        for (int i = 0; i < 2; i++) {
            if (p[i].fd < 0 || p[i].revents == 0) continue;
            nuni_job *to = i ? &errors : j;
            nuni_job_room(to, 1 << 14);
            ssize_t got = read(p[i].fd, to->bytes + to->len, to->cap - to->len);
            if (got > 0) to->len += (size_t)got;
            else if (got == 0 || errno != EINTR) p[i].fd = -1, open--;
        }
    }
    close(out[0]);
    close(err[0]);
    if (failed) {
        close(wake);
        return -(int64_t)failed;
    }
    siginfo_t info;
    /* Reaped under the lock: a pid is never signalled after. */
    while (waitid(P_PID, (id_t)pid, &info, WEXITED | WNOWAIT) != 0 && errno == EINTR) {}
    int status = 0;
    pthread_mutex_lock(&nuni_jobs.lock);
    j->pid = 0;
    while (waitpid(pid, &status, 0) < 0 && errno == EINTR) {}
    pthread_mutex_unlock(&nuni_jobs.lock);
    close(wake);
    char line[32];
    size_t k = (size_t)snprintf(line, sizeof line, "%zu ", j->len);
    nuni_job_room(j, k + errors.len + 1);
    memmove(j->bytes + k, j->bytes, j->len);
    memcpy(j->bytes, line, k);
    j->len += k;
    if (errors.len) nuni_job_add(j, errors.bytes, errors.len);
    free(errors.bytes);
    return WIFSIGNALED(status) ? 256 + WTERMSIG(status) : WEXITSTATUS(status);
}

static int64_t nuni_spawn_interactive(nuni_job *j);
static void nuni_child_give(nuni_job *j);
static int64_t nuni_remove_all(char *path);
static int64_t nuni_copy_file(nuni_job *j);
static int64_t nuni_replace_file(nuni_job *j);
static int64_t nuni_temporary_directory(nuni_job *j);

#ifdef NUNI_CRYPTO
static int64_t nuni_hash_password(nuni_job *j);
static int64_t nuni_check_password(nuni_job *j);
#endif

static int64_t nuni_work(nuni_job *j) {
    switch (j->op) {
        case NUNI_READ_FILE: return nuni_read_file(j);
        case NUNI_WRITE_FILE: return nuni_write_file(j, O_TRUNC);
        case NUNI_APPEND_FILE: return nuni_write_file(j, O_APPEND);
        case NUNI_REMOVE: return remove(j->path) == 0 ? 0 : -(int64_t)errno;
        case NUNI_RENAME: return rename(j->path, j->data) == 0 ? 0 : -(int64_t)errno;
        case NUNI_MAKE_DIRECTORY: return nuni_make_directory(j->path);
        case NUNI_LIST_DIRECTORY: return nuni_list_directory(j);
        case NUNI_INFO: return nuni_file_info(j);
        case NUNI_LOOKUP: return nuni_lookup(j);
        case NUNI_READ_LINK: return nuni_read_link(j);
        case NUNI_SYNC: return nuni_sync(j);
        case NUNI_TRUNCATE: return truncate(j->path, strtoll(j->data, NULL, 10)) == 0 ? 0 : -(int64_t)errno;
        case NUNI_WATCH: return nuni_watch_tree(j);
        case NUNI_REMOVE_ALL: return nuni_remove_all(j->path);
        case NUNI_COPY: return nuni_copy_file(j);
        case NUNI_REPLACE: return nuni_replace_file(j);
        case NUNI_TEMPORARY: return nuni_temporary_directory(j);
        case NUNI_PROCESS: return nuni_process(j);
        case NUNI_START: return nuni_spawn_interactive(j);
#ifdef NUNI_CRYPTO
        case NUNI_HASH_PASSWORD: return nuni_hash_password(j);
        case NUNI_CHECK_PASSWORD: return nuni_check_password(j);
#endif
        case NUNI_OPEN_READ:
        case NUNI_OPEN_WRITE: break;
        default: nuni_internal("no such job");
    }
    int write = j->op == NUNI_OPEN_WRITE;
    int fd = open(j->path, (write ? O_WRONLY | O_CREAT | (j->data[0] ? O_APPEND : O_TRUNC) : O_RDONLY) | O_CLOEXEC, 0666);
    if (fd < 0) return -(int64_t)errno;
    /* One to read may start at a byte. */
    if (!write && j->size && lseek(fd, strtoll(j->data, NULL, 10), SEEK_SET) < 0) {
        int64_t error = -(int64_t)errno;
        close(fd);
        return error;
    }
    return fd;
}

static void nuni_job_free(nuni_job *j) {
    free(j->bytes);
    free(j->path);
    free(j);
}

/* Gives a job back to the thread that waits for it, under the pool's lock. */
static void nuni_job_give(nuni_job *j) {
    if (j->host == NULL) {
        nuni_job_free(j);
        return;
    }
    j->next = j->host->done;
    j->host->done = j;
    nuni_wake(j->host->event);
}

static void *nuni_pool_thread(void *unused) {
    (void)unused;
    pthread_mutex_lock(&nuni_jobs.lock);
    for (;;) {
        while (nuni_jobs.first == NULL) {
            nuni_jobs.idle++;
            pthread_cond_wait(&nuni_jobs.work, &nuni_jobs.lock);
            nuni_jobs.idle--;
        }
        nuni_job *j = nuni_jobs.first;
        nuni_jobs.first = j->next;
        if (j->next == NULL) nuni_jobs.last = NULL;
        if (j->host) {
            pthread_mutex_unlock(&nuni_jobs.lock);
            j->code = nuni_work(j);
            pthread_mutex_lock(&nuni_jobs.lock);
        }
        nuni_job_give(j);
    }
    return NULL;
}

/* Starts a thread that signals leave alone: whether it runs. */
static int nuni_start_thread(void *(*run)(void *), void *with, size_t stack) {
    pthread_attr_t attr;
    pthread_t thread;
    sigset_t all, before;
    sigfillset(&all);
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, stack);
    pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
    pthread_sigmask(SIG_SETMASK, &all, &before);
    int failed = pthread_create(&thread, &attr, run, with);
    pthread_sigmask(SIG_SETMASK, &before, NULL);
    pthread_attr_destroy(&attr);
    return !failed;
}

static void nuni_hire(void) {
    if (nuni_start_thread(nuni_pool_thread, NULL, 1 << 18)) nuni_jobs.threads++;
    else if (nuni_jobs.threads == 0) nuni_out_of_memory();
}

/* Whether the system has all it needs to know of a path in memory, so that asking for it or opening it, if `regular`
 * is right, waits for no disk. */
static int nuni_at_hand(const char *path, int regular) {
    struct open_how how = {.flags = O_PATH | O_CLOEXEC, .resolve = RESOLVE_CACHED};
    int fd = (int)syscall(SYS_openat2, AT_FDCWD, path, &how, sizeof how);
    if (fd < 0) return 0;
    struct stat s;
    int fine = !regular || (fstat(fd, &s) == 0 && S_ISREG(s.st_mode));
    close(fd);
    return fine;
}

static int64_t nuni_host_job(int64_t op, nuni_w path, nuni_w data, nuni_w then) {
    char *name = nuni_c_string(path);
    nuni_drop(path);
    /* Both arguments of these are paths. Only the terminator we add is allowed. */
    if (op == NUNI_RENAME || op == NUNI_COPY) {
        if (memchr(nuni_str_bytes(data), 0, (size_t)nuni_str_len(data))) {
            free(name);
            name = NULL;
        }
        data = nuni_str_append(data, nuni_str_of("", 1));
    }
    if (name == NULL) {
        nuni_drop(data);
        nuni_answers(then, -EINVAL, nuni_no_text());
        return 0;
    }
    if ((op == NUNI_INFO || op == NUNI_OPEN_READ) && nuni_at_hand(name, op == NUNI_OPEN_READ)) {
        /* Faster than a thread of the pool is told. */
        nuni_job j = {.op = (int)op, .path = name, .data = nuni_str_bytes(data), .size = (size_t)nuni_str_len(data)};
        j.code = nuni_work(&j);
        if (op == NUNI_OPEN_READ && j.code >= 0) j.code = nuni_file_open((int)j.code, 0);
        nuni_answers(then, j.code, j.len ? nuni_str_of(j.bytes, (int64_t)j.len) : nuni_no_text());
        nuni_host.now->holds = op == NUNI_OPEN_READ && j.code >= 0;
        nuni_drop(data);
        free(j.bytes);
        free(name);
        return 0;
    }
    nuni_wait(NUNI_WORKS, then);
    nuni_fiber *f = nuni_host.now;
    f->text = data;
    nuni_job *j = nuni_need(calloc(1, sizeof *j));
    j->fiber = f;
    j->host = &nuni_host;
    j->op = (int)op;
    j->path = name;
    j->data = nuni_str_bytes(data);
    j->size = (size_t)nuni_str_len(data);
    f->code = (int64_t)(intptr_t)j;
    pthread_mutex_lock(&nuni_jobs.lock);
    if (nuni_jobs.last) nuni_jobs.last->next = j;
    else nuni_jobs.first = j;
    nuni_jobs.last = j;
    if (nuni_jobs.idle == 0 && nuni_jobs.threads < NUNI_POOL_THREADS) nuni_hire();
    pthread_cond_signal(&nuni_jobs.work);
    pthread_mutex_unlock(&nuni_jobs.lock);
    return 0;
}

static void nuni_jobs_done(void) {
    pthread_mutex_lock(&nuni_jobs.lock);
    nuni_job *j = nuni_host.done, *next;
    nuni_host.done = NULL;
    pthread_mutex_unlock(&nuni_jobs.lock);
    for (; j; j = next) {
        next = j->next;
        nuni_fiber *f = j->fiber;
        if (j->host == NULL) {
            nuni_job_free(j);
            continue;
        }
        nuni_drop(f->text);
        if (j->child) nuni_child_give(j);
        if ((j->op == NUNI_OPEN_READ || j->op == NUNI_OPEN_WRITE) && j->code >= 0) {
            j->code = nuni_file_open((int)j->code, 1);
            f->holds = j->code >= 0;
        }
        nuni_answer(f, j->code, j->len == 0 ? nuni_no_text()
                              : j->op == NUNI_SQL && j->code < 0 ? nuni_str_mend(j->bytes, (int64_t)j->len)
                              : nuni_str_of(j->bytes, (int64_t)j->len));
        nuni_job_free(j);
    }
}

/* Goes on with the handle of `fd`, or with an error, once it is connected. */
static int64_t nuni_connect(int fd, const struct sockaddr *at, socklen_t size, nuni_w then) {
    if (connect(fd, at, size) != 0 && errno != EINPROGRESS) {
        int64_t error = errno;
        close(fd);
        nuni_answers(then, -error, nuni_no_text());
        return 0;
    }
    int64_t handle = nuni_file_open(fd, 0);
    if (handle < 0) {
        nuni_answers(then, handle, nuni_no_text());
        return 0;
    }
    nuni_watch(nuni_fd(handle), NUNI_OUT);
    nuni_host.now->holds = 1;
    nuni_operate(handle, NUNI_CONNECT, handle, nuni_no_text(), then);
    return 0;
}

/* Connects to a socket that is a file; -EAGAIN if too many wait for it already. */
static int64_t nuni_host_connect_at(nuni_w path, nuni_w then) {
    struct sockaddr_un at;
    int64_t size = nuni_path_address(path, &at);
    nuni_drop(path);
    int fd = size < 0 ? -1 : socket(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (fd >= 0) return nuni_connect(fd, (struct sockaddr *)&at, (socklen_t)size, then);
    nuni_answers(then, size < 0 ? size : -(int64_t)errno, nuni_no_text());
    return 0;
}

/* Connects to an address written as numbers, within so many milliseconds; 0 for no limit. */
static int64_t nuni_host_connect(nuni_w host, int64_t port, double ms, nuni_w then) {
    char *name = nuni_c_string(host);
    nuni_drop(host);
    struct sockaddr_storage at;
    socklen_t size = name == NULL || port < 0 || port > 65535 ? 0 : nuni_address(name, port, &at);
    free(name);
    int fd = size == 0 ? -1 : socket(at.ss_family, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (fd < 0) {
        nuni_answers(then, size == 0 ? -EINVAL : -(int64_t)errno, nuni_no_text());
        return 0;
    }
    nuni_tcp_options(fd);
    nuni_connect(fd, (struct sockaddr *)&at, size, then);
    if (ms > 0 && nuni_host.now->waits == NUNI_WRITES) nuni_timer_set(nuni_host.now, ms);
    return 0;
}

/* Cancelling. */

static void nuni_cancel(nuni_fiber *f) {
    if (f->cancelled) return;
    f->cancelled = 1;
    if (nuni_masked(f)) return;
    if (f->transfer) {
        if (f->waits == NUNI_READY) nuni_dequeue(f);
        nuni_transfer_leave(f);
    } else switch (f->waits) {
        case NUNI_RUNS: return; /* It stops at the end of its step. */
        case NUNI_WORKS: { /* It ends by itself, but for a process. */
            nuni_job *j = (nuni_job *)(intptr_t)f->code;
            pthread_mutex_lock(&nuni_jobs.lock);
            if (j->op == NUNI_LOOKUP) {
                /* It can take many seconds and changes nothing, so it is left to itself. */
                j->host = NULL;
                pthread_mutex_unlock(&nuni_jobs.lock);
                break;
            }
            __atomic_store_n(&j->stop, 1, __ATOMIC_RELAXED);
            if (j->stopped) j->stopped(j);
            if (j->pid > 0) {
                kill(j->pid, SIGKILL);
                nuni_wake(j->wake);
            }
            pthread_mutex_unlock(&nuni_jobs.lock);
            return;
        }
        case NUNI_JOINS: nuni_group_stop(f->group, NULL); return;
        case NUNI_READY: nuni_dequeue(f); break;
        case NUNI_READS: nuni_files[f->fd].reader = NULL; break;
        case NUNI_WRITES:
            nuni_files[f->fd].writer = NULL;
#ifdef NUNI_TLS
            nuni_tls_give_up(f->fd);
#endif
            break;
        case NUNI_ROOM: f->of->acceptor = NULL; break;
        case NUNI_CHANGES: nuni_cell_leave(f); break;
#ifdef NUNI_COMPUTE
        case NUNI_CALCULATES: nuni_calc_leave(f); break;
#endif
        case NUNI_HANGUP: nuni_files[f->fd].hangup = NULL; break;
        case NUNI_AWAITS: nuni_latch_leave(f); break;
        default: break;
    }
    if (f->timed) nuni_timer_remove(f);
    nuni_forget(f);
    nuni_enqueue(f);
}

/* The loop. */

/* `n` fibers of a group have ended. */
static void nuni_group_left(nuni_group *g, int64_t n) {
    g->live -= n;
    nuni_fiber *a = g->acceptor;
    if (a && g->live - 1 < g->room) {
        g->acceptor = NULL;
        nuni_answer(a, 0, nuni_no_text());
    }
    nuni_group_ends(g);
}

static void nuni_fiber_ends(nuni_fiber *f) {
    nuni_group *g = f->of;
    if (g) {
        if (f->left) f->left->right = f->right;
        else g->first = f->right;
        if (f->right) f->right->left = f->left;
        nuni_group_left(g, 1);
        if (nuni_host.core) nuni_core_left(nuni_host.core, g);
    } else {
        nuni_host.root = NULL;
    }
    free(f);
}

/* After a step of `f`: it waits, or a cancelled one is to stop, or it has ended. */
static void nuni_settle_step(nuni_fiber *f) {
    if (f->waits != NUNI_RUNS) {
        if (nuni_stops(f)) {
            f->cancelled = 0; /* For nuni_cancel to go through. */
            nuni_cancel(f);
        }
        return;
    }
    if (f->group) nuni_internal("a group nobody waits for");
    if (f->cancelled && f->cleanups) {
        /* The next cleanup, which nothing interrupts. */
        f->masked = 1;
        f->untaken = 0;
        f->then = nuni_unclean(f);
        f->text = nuni_no_text();
        f->code = 0;
        nuni_enqueue(f);
        return;
    }
    nuni_fiber_ends(f);
}

/* The steps the running fiber `f` has in this turn after its first. */
static void nuni_go_on(nuni_fiber *f) {
    while (nuni_host.unwound) {
        nuni_host.unwound = 0;
        if (nuni_stops(f)) {
            nuni_forget(f);
            return;
        }
        const nuni_w none[2] = {0, nuni_no_text()};
        nuni_w then = f->then;
        f->then = NUNI_NO_STEP;
        nuni_apply(then, 2, none);
    }
}

static void nuni_step(nuni_fiber *f) {
    nuni_w then = f->then;
    const nuni_w args[2] = {(nuni_w)f->code, f->text};
    int joined = f->group != NULL;
    nuni_group *g = f->group;
    f->group = NULL;
    f->waits = NUNI_RUNS;
    f->child = NULL;
    f->holds = 0;
    f->idle = 0;
    f->then = NUNI_NO_STEP;
    f->text = nuni_no_text();
    nuni_host.now = f;
    if (then != NUNI_NO_STEP) nuni_apply(then, 2, args);
    nuni_go_on(f);
    nuni_host.now = NULL;
    if (joined) nuni_group_free(g);
    nuni_settle_step(f);
}

/* Even with an empty cleanup stack a masked acquisition or release can be in flight.
 * The first signal requests cancellation and a second one terminates immediately. */
_Static_assert(ATOMIC_INT_LOCK_FREE == 2, "signals need lock-free integer atomics");
static atomic_int nuni_signal;
/* What wakes the program's first thread, the one a signal comes to. */
static int nuni_signal_event;

/* How long the servers have to end what they have begun, in ms. */
#define NUNI_DRAIN_TIME 8000
static double nuni_drain_until;
/* Whether the signal found a server, which only ends by one, and it ended as it should: then the
 * program exits with 0. Any other was interrupted, and ends by the signal, so that a shell sees it. */
static int nuni_served;

/* Ends what is idle on this thread, unless something has come for it. */
static void nuni_drain(void) {
    for (size_t fd = 0; fd < nuni_nfiles; fd++) {
        nuni_fiber *f = nuni_files[fd].reader;
        if (!f || !f->idle || f->transfer) continue;
        nuni_files[fd].reader = NULL;
        nuni_try(f);
    }
}

/* Whether the program knows of the signal, and the seconds it has until it does: a long computation
 * holds the loop, and the signal then ends the program as it would any other. */
static int nuni_heard;
enum { NUNI_DEAF_TIME = 2 };

/* The signal cancels the program, but servers first end what they have begun. */
static void nuni_interrupt(void) {
    if (!nuni_signal || !nuni_host.root) return;
    if (!nuni_heard) {
        nuni_heard = 1;
        alarm(0);
    }
    if (nuni_servers > 0) {
        if (!nuni_draining) {
            nuni_drain_until = nuni_clock() + NUNI_DRAIN_TIME;
            nuni_draining = 1;
            nuni_drain();
            nuni_cores_drain();
            return;
        }
        if (nuni_clock() < nuni_drain_until) return;
    } else if (nuni_draining || nuni_listeners > 0) {
        nuni_served = 1;
    }
    nuni_cancel(nuni_host.root);
}

/* The next thing the running fiber waits for ends when the program is to stop. */
static int64_t nuni_host_idle(int64_t unused) {
    (void)unused;
    nuni_host.now->idle = 1;
    return 0;
}

/* Counts a server that ends what it has begun (1), or one that is cancelled at once (2), or one
 * less of them (-1, -2). */
static int64_t nuni_host_serving(int64_t more) {
    if (more % 2) nuni_servers += (int)more;
    else nuni_listeners += (int)more / 2;
    return 0;
}

static int64_t nuni_host_stopping(int64_t unused) {
    (void)unused;
    return nuni_bool(nuni_draining);
}

static void nuni_on_deaf(int alarm_) {
    (void)alarm_;
    nuni_show();
    signal(nuni_signal, SIG_DFL);
    /* The alarm may come to a thread that others' signals do not. */
    kill(getpid(), nuni_signal);
}

static void nuni_on_signal(int signal_) {
    int saved = errno;
    int first = 0;
    if (!atomic_compare_exchange_strong(&nuni_signal, &first, signal_)) {
        nuni_show();
        signal(signal_, SIG_DFL);
        raise(signal_);
        return;
    }
    alarm(NUNI_DEAF_TIME + (nuni_servers > 0 ? NUNI_DRAIN_TIME / 1000 : 0));
    nuni_wake(nuni_signal_event);
    errno = saved;
}

/* Connections nobody uses for now, for the next who wants one to the same place: the last to be used first. */
typedef struct nuni_park {
    struct nuni_park *next;
    int64_t handle;
    double until;
    nuni_w place;
} nuni_park;

NUNI_OWN struct {
    nuni_park *first;
    int count;
} nuni_parked;

#define NUNI_PARKED 128
#define NUNI_PARK_TIME 15000

/* Takes one out, and closes it if so told. */
static void nuni_unpark_at(nuni_park **at, int closes) {
    nuni_park *p = *at;
    *at = p->next;
    nuni_parked.count--;
    int fd = nuni_fd(p->handle);
    if (fd >= 0) nuni_file_of(fd)->parked = 0;
    if (closes) nuni_host_close(p->handle);
    nuni_drop(p->place);
    free(p);
}

static void nuni_unpark_gone(int64_t handle) {
    for (nuni_park **at = &nuni_parked.first; *at; at = &(*at)->next) {
        if ((*at)->handle != handle) continue;
        nuni_unpark_at(at, 1);
        return;
    }
}

/* Closes those that nobody wanted for long, and says how long it is until the next, or -1. */
static double nuni_unpark_old(void) {
    double now = nuni_clock(), next = -1;
    for (nuni_park **at = &nuni_parked.first; *at;) {
        if ((*at)->until <= now) {
            nuni_unpark_at(at, 1);
        } else {
            next = ceil((*at)->until - now);
            at = &(*at)->next;
        }
    }
    return next;
}

/* It is not to be kept: its other end will close it. */
static int64_t nuni_host_once(int64_t handle) {
    int fd = nuni_fd(handle);
    if (fd >= 0) nuni_file_of(fd)->once = 1;
    return 0;
}

/* Keeps a connection to `place`, or closes it if something came that nobody asked for. Its handle
 * is another from then on: who still has the old one gets nothing of what the next user does. */
static int64_t nuni_host_park(int64_t handle, nuni_w place) {
    int fd = nuni_fd(handle);
    nuni_file *file = fd < 0 ? NULL : nuni_file_of(fd);
    if (file == NULL || file->once || file->back || file->gone || file->reader || file->writer || !nuni_watch(fd, NUNI_IN) || file->once_each
        || file->use >> 1 >= UINT32_MAX - 1) {
        nuni_drop(place);
        nuni_host_close(handle);
        return 0;
    }
    if (nuni_parked.count == NUNI_PARKED) {
        nuni_park **last = &nuni_parked.first;
        while ((*last)->next) last = &(*last)->next;
        nuni_unpark_at(last, 1);
    }
    file->use += 2;
    atomic_store_explicit(&nuni_slot_of(fd)->use, file->use, memory_order_release);
#ifdef NUNI_TLS
    nuni_tls_move(fd, file->use);
#endif
    handle = nuni_handle(fd, file->use);
    struct epoll_event e = {.events = EPOLLIN | EPOLLOUT | EPOLLRDHUP | EPOLLET, .data.u64 = (uint64_t)handle};
    if (epoll_ctl(nuni_host.epoll, EPOLL_CTL_MOD, fd, &e) != 0) nuni_internal("epoll");
    nuni_park *p = nuni_need(malloc(sizeof *p));
    *p = (nuni_park){nuni_parked.first, handle, nuni_clock() + NUNI_PARK_TIME, place};
    nuni_parked.first = p;
    nuni_parked.count++;
    file->parked = 1;
    return 0;
}

/* A connection to `place` that was kept and is still open, its number then 1; or -1. */
static int64_t nuni_host_unpark(nuni_w place) {
    int64_t found = -1;
    nuni_unpark_old();
    for (nuni_park **at = &nuni_parked.first; *at && found < 0;) {
        nuni_park *p = *at;
        int64_t size = nuni_str_len(place);
        if (nuni_str_len(p->place) != size || memcmp(nuni_str_bytes(p->place), nuni_str_bytes(place), (size_t)size) != 0) {
            at = &p->next;
            continue;
        }
        int64_t handle = p->handle;
        /* It has nothing to say but its end, or a word of TLS's own. */
        char byte;
        int fd = nuni_fd(handle);
        int fine = nuni_file_read(fd, &byte, 1) < 0 && errno == EAGAIN;
        nuni_unpark_at(at, !fine);
        if (!fine) continue;
        nuni_file_of(fd)->note = 1;
        found = handle;
    }
    return found;
}

/* After an event of a descriptor: if several threads use it, asks again for what fibers still wait for, and
 * for nothing if none does. */
static void nuni_ask_again(int64_t handle) {
    int fd = nuni_fd(handle);
    if (fd < 0 || !nuni_slot_of(fd)->shared) return;
    nuni_file *file = nuni_file_of(fd);
    uint32_t what = file->hangup ? EPOLLRDHUP : 0;
    if (file->reader && file->reader->waits == NUNI_READS) what |= NUNI_IN;
    if (file->writer && file->writer->waits == NUNI_WRITES) what |= NUNI_OUT;
    if (what || !file->once_each) nuni_ask(fd, file, what);
}

static void nuni_poll(int timeout) {
    struct epoll_event events[256];
    int n = epoll_wait(nuni_host.epoll, events, 256, timeout);
    for (int i = 0; i < n; i++) {
        uint64_t handle = events[i].data.u64;
        uint32_t what = events[i].events;
        if (handle == UINT64_MAX) {
            uint64_t count;
            if (read(nuni_host.event, &count, sizeof count) < 0) {}
            nuni_jobs_done();
            nuni_cells_heard();
#ifdef NUNI_COMPUTE
            nuni_calcs_done();
#endif
            nuni_cores_heard();
            continue;
        }
        if (handle >> 63) {
            nuni_child_ready((int64_t)(handle & INT64_MAX));
            continue;
        }
        int fd = nuni_fd((int64_t)handle);
        if (fd < 0) continue;
        nuni_file *file = nuni_file_of(fd);
        file->asked = 0;
        if (file->both) {
            file->both = 0;
            what |= EPOLLIN | EPOLLOUT;
        }
        if (what & (EPOLLRDHUP | EPOLLHUP | EPOLLERR)) {
            file->gone = 1;
            if (file->parked) {
                nuni_unpark_gone((int64_t)handle);
                continue;
            }
            if (file->hangup) {
                nuni_answer(file->hangup, 0, nuni_no_text());
                file->hangup = NULL;
            }
        }
        if (what & (EPOLLIN | EPOLLRDHUP | EPOLLHUP | EPOLLERR)) {
            file->readable = 1;
            nuni_fiber *f = file->reader;
            if (f && f->transfer) {
                if (f->waits == NUNI_READS) nuni_transfer_run(f);
            } else if (f) {
                nuni_files[fd].reader = NULL;
                nuni_try(f);
            }
        }
        if (what & (EPOLLOUT | EPOLLHUP | EPOLLERR)) {
            /* Accepting a connection may have moved the file table. */
            nuni_fiber *f = nuni_files[fd].writer;
            if (f && f->transfer) {
                if (f->waits == NUNI_WRITES) nuni_transfer_run(f);
            } else if (f) {
                nuni_files[fd].writer = NULL;
                nuni_try(f);
            }
#ifdef NUNI_TLS
            if (nuni_fd((int64_t)handle) == fd) nuni_tls_finish(fd, 1);
#endif
        }
        nuni_ask_again((int64_t)handle);
    }
}

/* What a thread waits with; 0 if the system refuses. */
static int nuni_loop_make(int *epoll, int *event) {
    *epoll = epoll_create1(EPOLL_CLOEXEC);
    *event = eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC);
    struct epoll_event e = {.events = EPOLLIN, .data.u64 = UINT64_MAX};
    if (*epoll >= 0 && *event >= 0 && epoll_ctl(*epoll, EPOLL_CTL_ADD, *event, &e) == 0) return 1;
    if (*epoll >= 0) close(*epoll);
    if (*event >= 0) close(*event);
    return 0;
}

static int nuni_cores_wanted(void);

/* Before the program's first step, which runs as its top-level values are made. */
static void nuni_host_init(void) {
    nuni_cores_wanted();
    nuni_host.base = __builtin_frame_address(0);
    if (!nuni_loop_make(&nuni_host.epoll, &nuni_host.event)) nuni_internal("epoll");
    nuni_signal_event = nuni_host.event;
    for (int fd = 0; fd < 3; fd++) {
        nuni_slot_of(fd)->use = 1;
        nuni_slot_of(fd)->blocks = (uint8_t)nuni_blocks(fd);
    }
    signal(SIGPIPE, SIG_IGN);
    struct sigaction action = {.sa_handler = nuni_on_signal, .sa_flags = SA_NODEFER | SA_ONSTACK};
    sigemptyset(&action.sa_mask);
    sigaction(SIGINT, &action, NULL);
    sigaction(SIGTERM, &action, NULL);
    action.sa_handler = nuni_on_deaf;
    sigaction(SIGALRM, &action, NULL);
    nuni_host.root = nuni_fiber_new(NULL, NUNI_NO_STEP);
    nuni_host.now = nuni_host.root;
}

/* Runs the steps that are ready now. */
static void nuni_run_ready(void) {
    for (int64_t n = nuni_host.ready; n > 0 && nuni_host.first; n--) {
        nuni_interrupt();
        nuni_fiber *f = nuni_host.first;
        nuni_dequeue(f);
        if (f->transfer) nuni_transfer_run(f);
        else nuni_step(f);
    }
    nuni_interrupt();
}

/* Waits for something to happen, if nothing is ready, and says so to who waits for it. */
static void nuni_wait_more(void) {
    double left = -1;
    if (nuni_host.first) {
        left = 0;
    } else {
        if (nuni_nfiles <= 1 || !nuni_files[1].writer || !nuni_files[1].writer->transfer) nuni_flush();
        nuni_pool_rest();
        if (nuni_host.ntimers) {
            left = nuni_host.timers[0]->wakes - nuni_clock();
            left = left < 0 ? 0 : left > 1e9 ? 1e9 : ceil(left);
        }
    }
    if (nuni_parked.first && left != 0) {
        double end = nuni_unpark_old();
        if (end >= 0 && (left < 0 || end < left)) left = end;
    }
    if (nuni_draining && nuni_host.root && nuni_servers > 0) {
        double end = nuni_drain_until - nuni_clock();
        end = end < 0 ? 0 : ceil(end);
        if (left < 0 || end < left) left = end;
    }
    nuni_poll((int)left);
    if (nuni_host.ntimers) {
        double now = nuni_clock();
        while (nuni_host.ntimers && nuni_host.timers[0]->wakes <= now) {
            nuni_fiber *f = nuni_host.timers[0];
            int reads = f->waits == NUNI_READS, connects = f->waits == NUNI_WRITES;
            if (reads) {
                nuni_files[f->fd].reader = NULL;
                nuni_drop(f->text);
            } else if (connects) {
                nuni_files[f->fd].writer = NULL;
                nuni_host_close(f->code);
                f->holds = 0;
            }
            nuni_answer(f, reads || connects ? -ETIMEDOUT : 0, nuni_no_text());
        }
    }
}

/* What this thread waited with, but its event: others may be about to wake it. */
static void nuni_loop_end(void) {
    nuni_children_end();
    while (nuni_parked.first) nuni_unpark_at(&nuni_parked.first, 1);
    close(nuni_host.epoll);
    free(nuni_files);
    free(nuni_host.timers);
    free(nuni_in.bytes);
#ifdef NUNI_UDP
    nuni_packets_end();
#endif
}

/* Runs the program to its end, its first step done. */
static void nuni_host_run(void) {
    nuni_fiber *first = nuni_host.now;
    nuni_go_on(first);
    nuni_host.now = NULL;
    nuni_settle_step(first);
    while (nuni_host.root) {
        nuni_run_ready();
        if (nuni_host.root) nuni_wait_more();
    }
    while (nuni_parked.first) nuni_unpark_at(&nuni_parked.first, 1);
    nuni_children_end();
    nuni_flush();
#ifndef NUNI_CHECK /* It ends as any other, to be checked. */
    if (nuni_signal && !nuni_served) {
        signal(nuni_signal, SIG_DFL);
        raise(nuni_signal);
    }
#else
#ifdef NUNI_COMPUTE
    if (nuni_calcs_left()) nuni_stuck++;
#endif
    nuni_loop_end();
    close(nuni_host.event);
#endif
}

/* What the program was started with, and other calls answered at once. */

/* The arguments, the program's name left out; bytes that are not UTF-8 are replaced. */
static nuni_list nuni_host_arguments(int64_t unused) {
    (void)unused;
    if (nuni_argc < 2) return NUNI_NO_LIST;
    nuni_w list = nuni_list_block((size_t)nuni_argc - 1, 0, 1, 1);
    for (int i = 1; i < nuni_argc; i++) {
        nuni_w arg = nuni_str_mend(nuni_argv[i], (int64_t)strlen(nuni_argv[i]));
        list = nuni_list_add(list, &arg, 1, 1);
    }
    return nuni_list_end(list, NUNI_NO_LIST);
}

static nuni_w nuni_host_variable(nuni_w name) {
    char *c = nuni_c_string(name);
    const char *value = c ? getenv(c) : NULL;
    free(c);
    if (value == NULL) return NUNI_NOTHING_WORD;
    nuni_w just = nuni_con(NUNI_JUST, 1, 1);
    NUNI_F(just)[0] = nuni_str_mend(value, (int64_t)strlen(value));
    return just;
}

static nuni_w nuni_host_directory(int64_t unused) {
    (void)unused;
    char *path = getcwd(NULL, 0);
    nuni_w s = path ? nuni_str_of(path, strlen(path)) : nuni_no_text();
    free(path);
    return s;
}

static int64_t nuni_host_now(int64_t unused) {
    (void)unused;
    nuni_turn();
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    return (int64_t)t.tv_sec * 1000000 + t.tv_nsec / 1000;
}

/* A use of `value` that the C compiler cannot see through. */
static int64_t nuni_host_use(nuni_w value) {
    __asm__ volatile("" : : "r"(value) : "memory");
    return 0;
}

static double nuni_host_elapsed(int64_t unused) {
    (void)unused;
    nuni_turn();
    return nuni_clock();
}

/* `n` random bytes fit for secrets. */
static nuni_w nuni_host_random(int64_t n) {
    char *b;
    nuni_turn();
    if (n < 0) n = 0;
    nuni_w s = nuni_str_new(n, &b);
    for (int64_t at = 0; at < n;) {
        ssize_t k = getrandom(b + at, (size_t)(n - at), 0);
        if (k < 0 && errno != EINTR) nuni_internal("getrandom");
        if (k > 0) at += k;
    }
    return s;
}

/* A random Int, from a buffer the system fills. */
static int64_t nuni_host_random_int(int64_t unused) {
    (void)unused;
    nuni_turn();
    NUNI_OWN int64_t some[32];
    NUNI_OWN size_t left;
    if (left == 0) {
        while (getrandom(some, sizeof some, 0) != (ssize_t)sizeof some) {}
        left = 32;
    }
    return some[--left];
}

static nuni_w nuni_host_message(int64_t error) {
    const char *why = strerror((int)error);
    return nuni_str_of(why, (int64_t)strlen(why));
}

/* Bytes: a string's, whatever they are. */

static int64_t nuni_byte_at(nuni_w s, int64_t i) {
    return i < 0 || i >= nuni_str_len(s) ? -1 : (int64_t)(unsigned char)nuni_str_bytes(s)[i];
}

static nuni_w nuni_bytes_slice(nuni_w s, int64_t from, int64_t to) {
    int64_t n = nuni_str_len(s);
    if (from < 0) from = 0;
    if (to > n) to = n;
    return from >= to ? nuni_no_text() : nuni_str_piece(s, from, to);
}

/* Where `sub` first is in `s` at `from` or after, or -1. */
static int64_t nuni_bytes_find(nuni_w sub, nuni_w s, int64_t from) {
    int64_t n = nuni_str_len(s);
    if (from < 0) from = 0;
    if (from > n) return -1;
    const char *b = nuni_str_bytes(s);
    const char *at = memmem(b + from, (size_t)(n - from), nuni_str_bytes(sub), (size_t)nuni_str_len(sub));
    return at ? at - b : -1;
}

/* A set of bytes as a bit for each and, if they are few, as ranges to compare 16 bytes with at once. A
 * thread keeps the last ones, as a parser asks for the same few again and again. */
typedef unsigned char nuni_v16 __attribute__((vector_size(16)));

enum { NUNI_SETS = 8, NUNI_SET_NAME = 128, NUNI_RANGES = 8 };

typedef struct {
    nuni_v16 from[NUNI_RANGES], span[NUNI_RANGES];
    uint64_t bits[4];
    int ranges; /* -1 if they are too many. */
    int64_t none, size; /* What it was made of; no size, -1. */
    char name[NUNI_SET_NAME];
} nuni_byte_set;

NUNI_OWN struct {
    nuni_byte_set sets[NUNI_SETS];
    int next;
} nuni_sets;

/* Whether two names of a set are the same. Most are of a few bytes, for which a call takes longer than the rest. */
static inline int nuni_same_name(const char *a, const char *b, int64_t n) {
    if (n > 8) return memcmp(a, b, (size_t)n) == 0;
    /* Two overlapping words cover a name of four to eight bytes. */
    if (n >= 4) return memcmp(a, b, 4) == 0 && memcmp(a + n - 4, b + n - 4, 4) == 0;
    for (int64_t i = 0; i < n; i++)
        if (a[i] != b[i]) return 0;
    return 1;
}

static inline int nuni_in_set(const nuni_byte_set *set, unsigned char c) { return set->bits[c >> 6] >> (c & 63) & 1; }

/* The set of the bytes in `b`, or with `none` of all others. */
static __attribute__((noinline)) const nuni_byte_set *nuni_set_make(const char *b, int64_t n, int64_t none) {
    nuni_byte_set *set = &nuni_sets.sets[nuni_sets.next];
    nuni_sets.next = (nuni_sets.next + 1) % NUNI_SETS;
    uint64_t flip = none ? UINT64_MAX : 0;
    for (int i = 0; i < 4; i++) set->bits[i] = flip;
    for (int64_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)b[i];
        uint64_t bit = UINT64_C(1) << (c & 63);
        set->bits[c >> 6] = none ? set->bits[c >> 6] & ~bit : set->bits[c >> 6] | bit;
    }
    set->ranges = 0;
    for (int c = 0; c < 256; c++) {
        if (!nuni_in_set(set, (unsigned char)c)) continue;
        int first = c;
        while (c < 255 && nuni_in_set(set, (unsigned char)(c + 1))) c++;
        if (set->ranges == NUNI_RANGES) {
            set->ranges = -1;
            break;
        }
        for (int i = 0; i < 16; i++) {
            set->from[set->ranges][i] = (unsigned char)first;
            set->span[set->ranges][i] = (unsigned char)(c - first);
        }
        set->ranges++;
    }
    set->none = none;
    set->size = n <= NUNI_SET_NAME ? n : -1;
    if (n <= NUNI_SET_NAME) memcpy(set->name, b, (size_t)n);
    return set;
}

/* Where the first of `any` is in `s` at `from` or after, or with `none` the first byte that is not of them; or -1. */
static int64_t nuni_bytes_find_any(nuni_w any, nuni_w s, int64_t from, int64_t none) {
    int64_t n = nuni_str_len(s), size = nuni_str_len(any);
    const unsigned char *b = (const unsigned char *)nuni_str_bytes(s);
    const char *name = nuni_str_bytes(any);
    if (from < 0) from = 0;
    if (from >= n) return -1;
    if (size == 1 && !none) {
        const unsigned char *at = memchr(b + from, *name, (size_t)(n - from));
        return at ? at - b : -1;
    }
    const nuni_byte_set *set = NULL;
    for (int i = 0; i < NUNI_SETS && set == NULL; i++) {
        const nuni_byte_set *it = &nuni_sets.sets[i];
        /* One never made has no ranges, as the empty set, which it is then. */
        if (it->size == size && it->none == none && nuni_same_name(it->name, name, size)) set = it;
    }
    if (set == NULL) set = nuni_set_make(name, size, none);
    int64_t i = from;
    /* Often it is near. */
    for (int64_t near = n - i < 4 ? n : i + 4; i < near; i++)
        if (nuni_in_set(set, b[i])) return i;
    if (set->ranges >= 0) {
        for (; i + 16 <= n; i += 16) {
            nuni_v16 x, found = {0};
            uint64_t half[2];
            memcpy(&x, b + i, 16);
            /* At most NUNI_RANGES comparisons per block. */
            #pragma GCC unroll 8
            for (int k = 0; k < set->ranges; k++) found |= (nuni_v16)((nuni_v16)(x - set->from[k]) <= set->span[k]);
            memcpy(half, &found, 16);
            if (half[0]) return i + __builtin_ctzll(half[0]) / 8;
            if (half[1]) return i + 8 + __builtin_ctzll(half[1]) / 8;
        }
    }
    for (; i < n; i++)
        if (nuni_in_set(set, b[i])) return i;
    return -1;
}

static int64_t nuni_bytes_valid(nuni_w s) { return nuni_utf8_valid(nuni_str_bytes(s), nuni_str_len(s)); }

/* A copy of `n` bytes at `b` in which U+FFFD stands for each that is not part of UTF-8. */
static nuni_w nuni_str_mend(const char *b, int64_t n) {
    int64_t bad = 0;
    for (int64_t i = 0; (i += nuni_utf8_valid(b + i, n - i)) < n; i++) bad++;
    char *to;
    nuni_w s = nuni_str_new(n + 2 * bad, &to);
    for (int64_t i = 0;;) {
        int64_t k = nuni_utf8_valid(b + i, n - i);
        memcpy(to, b + i, (size_t)k);
        to += k;
        if ((i += k) == n) return s;
        memcpy(to, "\xEF\xBF\xBD", 3);
        to += 3;
        i++;
    }
}

static nuni_w nuni_bytes_mend(nuni_w s) {
    if (nuni_bytes_valid(s) == nuni_str_len(s)) {
        nuni_dup(s);
        return s;
    }
    return nuni_str_mend(nuni_str_bytes(s), nuni_str_len(s));
}

/* `bytes`, consumed, and one more. */
static nuni_w nuni_bytes_push(nuni_w s, int64_t byte) {
    char b[1] = {(char)byte};
    return nuni_str_append(s, nuni_str_of(b, 1));
}

static int64_t nuni_host_last_byte(nuni_w s, int64_t byte) {
    const char *b = nuni_str_bytes(s);
    const char *at = byte < 0 || byte > 255 ? NULL : memrchr(b, (int)byte, (size_t)nuni_str_len(s));
    return at ? at - b : -1;
}
