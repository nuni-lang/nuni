/* What a program does with its host, for library/core's Task and the modules on it. A thread runs
 * Elm code, the program's only one but for its servers (cores.c), in fibers: a fiber is a chain of steps, each a call of a callback, a closure
 * of an Int and a String. A step ends by giving the fiber what it waits for and its next callback
 * (elmx_wait), or nothing, which ends the fiber. So a fiber has no stack of its own.
 *
 * A group is the fibers a waiting one started: they end before it goes on. Cancelling a fiber
 * drops what it waits for, cancels its groups and runs its cleanups, the latest first. What
 * cannot be undone halfway (a job of the pool, a masked step) ends first.
 *
 * Calls that block (files, name lookups, processes) are jobs of a few threads, which touch no
 * Elm value but the bytes of a string the job keeps. */

#include <arpa/inet.h>
#include <dirent.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <spawn.h>
#include <sys/epoll.h>
#include <sys/eventfd.h>
#include <sys/ioctl.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>

extern char **environ;

enum { ELMX_RUNS, ELMX_READY, ELMX_READS, ELMX_WRITES, ELMX_SLEEPS, ELMX_WORKS, ELMX_JOINS, ELMX_ROOM, ELMX_CHANGES, ELMX_AWAITS, ELMX_EXITS, ELMX_HANGUP };

typedef struct elmx_fiber elmx_fiber;
typedef struct elmx_group elmx_group;
typedef struct elmx_job elmx_job;
typedef struct elmx_core elmx_core;

typedef struct elmx_cleanup {
    struct elmx_cleanup *under;
    elmx_w run;
} elmx_cleanup;

struct elmx_fiber {
    /* Its neighbours in the queue of ready fibers, and among its group's. */
    elmx_fiber *next, *prev, *right, *left;
    elmx_group *of;
    /* The group it waits for, or made last and has not joined yet. */
    elmx_group *group;
    elmx_cleanup *cleanups;
    /* How it goes on once what it closes is closed (streams.c). */
    struct elmx_unwinding *after;
    struct elmx_transfer *transfer;
    struct elmx_child *child;
    elmx_fiber *next_waiter;
    /* The next step: a callback, 0 for none, and what it is called with. */
    elmx_w then;
    elmx_w text;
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
};

struct elmx_group {
    elmx_fiber *first, *waiter, *acceptor;
    int64_t live, room;
    elmx_w held;
    int settled;
    /* The threads that run some of its fibers, and the next group that has any (cores.c). */
    elmx_core *cores;
    elmx_group *next;
};

typedef struct {
    elmx_fiber *now, *first, *last, *root;
    elmx_fiber **timers;
    size_t ntimers, captimers;
    int epoll, event;
    int64_t steps, ready;
    const char *base;
    /* Jobs of this thread that are done, under the pool's lock. */
    elmx_job *done;
    /* The groups with fibers on other threads, and what this thread is to its own group's. */
    elmx_group *spread;
    elmx_core *core;
    /* Fibers whose cells have changed (cells.c). */
    struct elmx_waiting *changed;
} elmx_hosting;

ELMX_OWN elmx_hosting elmx_host;

/* Wakes a thread that waits, or is about to. */
static void elmx_wake(int event) {
    uint64_t one = 1;
    while (write(event, &one, sizeof one) < 0 && errno == EINTR) {}
}

/* The servers that end what they have begun before the program stops, and whether they do so now. */
static atomic_int elmx_servers, elmx_draining;

static void elmx_cell_leave(elmx_fiber *f);
static void elmx_latch_leave(elmx_fiber *f);
static void elmx_cells_heard(void);
static void elmx_cores_stop(elmx_group *g);
static void elmx_cores_drain(void);
static void elmx_cores_end(elmx_group *g);
static void elmx_cores_wait(elmx_group *g);
static void elmx_cores_heard(void);
static void elmx_core_left(elmx_core *c, elmx_group *g);

static elmx_w elmx_no_text(void) {
    static struct { elmx_w h, len, b; } none = {ELMX_STATIC_HDR(ELMX_STRING, 0, 0), 0, 0};
    return (elmx_w)&none;
}

static void *elmx_need(void *p) {
    if (p == NULL) elmx_out_of_memory();
    return p;
}

static double elmx_clock(void) {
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
} elmx_out = {.lock = PTHREAD_MUTEX_INITIALIZER};

static _Noreturn void elmx_quit(int code);

static void elmx_put(const char *b, size_t n) {
    while (n > 0) {
        ssize_t k = write(1, b, n);
        if (k < 0 && errno == EINTR) continue;
        if (k < 0 && errno == EAGAIN) {
            struct pollfd p = {.fd = 1, .events = POLLOUT};
            poll(&p, 1, -1);
            continue;
        }
        if (k < 0) {
            elmx_out.len = 0;
            if (errno == EPIPE) { /* As any program whose reader has gone. */
                signal(SIGPIPE, SIG_DFL);
                raise(SIGPIPE);
                _exit(141);
            }
            const char *why = strerror(errno);
            elmx_say("cannot write to standard output: ", why, strlen(why));
            _exit(1);
        }
        b += k;
        n -= (size_t)k;
    }
}

static void elmx_flush_held(void) {
    size_t n = elmx_out.len;
    elmx_out.len = 0;
    if (n > 0) elmx_put(elmx_out.bytes, n);
}

static void elmx_flush(void) {
    if (atomic_load_explicit(&elmx_out.len, memory_order_relaxed) == 0) return;
    pthread_mutex_lock(&elmx_out.lock);
    elmx_flush_held();
    pthread_mutex_unlock(&elmx_out.lock);
}

/* `elmx_flush` for a thread out of stack. If it was printing it has the lock itself, and what is
 * printed is left; another thread has it for a moment only. */
static void elmx_flush_last(void) {
    for (int tries = 0; tries < 100; tries++) {
        if (pthread_mutex_trylock(&elmx_out.lock) == 0) {
            elmx_flush_held();
            return;
        }
        poll(NULL, 0, 1);
    }
}

/* Adds to standard output, whose lock the caller has. */
static void elmx_out_add(const char *b, size_t n) {
    if (n > sizeof elmx_out.bytes - elmx_out.len) elmx_flush_held();
    if (n >= sizeof elmx_out.bytes) {
        elmx_put(b, n);
        return;
    }
    memcpy(elmx_out.bytes + elmx_out.len, b, n);
    elmx_out.len += n;
}

/* Prints `s` and then `end`, with nothing of another thread between. */
static void elmx_print(int64_t fd, elmx_w s, const char *end) {
    elmx_turn();
    const char *b = elmx_str_bytes(s);
    size_t n = (size_t)elmx_str_len(s);
    if (fd != 1) {
        elmx_flush();
        struct iovec line[] = {{(char *)b, n}, {(char *)end, strlen(end)}};
        elmx_write_line((int)fd, line, 2);
        return;
    }
    pthread_mutex_lock(&elmx_out.lock);
    if (!elmx_out.known) {
        elmx_out.known = 1;
        elmx_out.terminal = isatty(1);
    }
    elmx_out_add(b, n);
    elmx_out_add(end, strlen(end));
    if (elmx_out.terminal) elmx_flush_held();
    pthread_mutex_unlock(&elmx_out.lock);
}

static int64_t elmx_host_print(int64_t fd, elmx_w s) {
    elmx_print(fd, s, "");
    return 0;
}

static int64_t elmx_host_print_line(int64_t fd, elmx_w s) {
    elmx_print(fd, s, "\n");
    return 0;
}

static _Noreturn void elmx_quit(int code) {
    elmx_turn();
    elmx_flush();
    _exit(code);
}

static _Noreturn elmx_w elmx_host_exit(int64_t code) { elmx_quit((int)(code & 0xFF)); }

/* Fibers. */

/* No callback: an immediate, so dropping it is nothing. */
#define ELMX_NO_STEP ((elmx_w)1)

static void elmx_enqueue(elmx_fiber *f) {
    f->waits = ELMX_READY;
    elmx_host.ready++;
    /* Deliver a settled result before another ready timer can beat its join.
     * A timeout's losing timer has no cleanup, so draining it and resuming
     * the waiter take consecutive turns at the front, even for nested joins.
     * Each turn unwinds to the loop. Actual cleanups can still wait. */
    int delivering = f->group && f->group->settled;
    int discarded = f->cancelled && !f->cleanups && f->then == ELMX_NO_STEP;
    if ((f->first || delivering || discarded) && elmx_host.first) {
        f->prev = NULL;
        f->next = elmx_host.first;
        elmx_host.first = elmx_host.first->prev = f;
        return;
    }
    f->next = NULL;
    f->prev = elmx_host.last;
    if (elmx_host.last) elmx_host.last->next = f;
    else elmx_host.first = f;
    elmx_host.last = f;
}

static void elmx_dequeue(elmx_fiber *f) {
    elmx_host.ready--;
    if (f->prev) f->prev->next = f->next;
    else elmx_host.first = f->next;
    if (f->next) f->next->prev = f->prev;
    else elmx_host.last = f->prev;
    f->next = f->prev = NULL;
}

static int64_t elmx_host_close(int64_t handle);
static void elmx_timer_remove(elmx_fiber *f);

static void elmx_child_cancel(elmx_fiber *f);
static void elmx_children_end(void);
static void elmx_child_ready(int64_t number);

/* Drops the step `f` would run next. */
static void elmx_forget(elmx_fiber *f) {
    if (f->child) elmx_child_cancel(f);
    if (f->holds) elmx_host_close(f->code);
    f->holds = 0;
    elmx_drop(f->then);
    elmx_drop(f->text);
    f->then = ELMX_NO_STEP;
    f->text = elmx_no_text();
}

static int elmx_stops(const elmx_fiber *f) { return f->cancelled && f->masked == 0; }

/* What `f` waits for is there: its next step has `code` and `text`, consumed. */
static void elmx_answer(elmx_fiber *f, int64_t code, elmx_w text) {
    f->code = code;
    f->text = text;
    if (f->timed) elmx_timer_remove(f);
    if (elmx_stops(f)) elmx_forget(f);
    elmx_enqueue(f);
}

static void elmx_wait(int waits, elmx_w then) {
    elmx_fiber *f = elmx_host.now;
    if (f == NULL || f->waits != ELMX_RUNS) elmx_internal("a step waits for two things");
    f->then = then;
    f->text = elmx_no_text();
    f->code = 0;
    f->waits = (uint8_t)waits;
}

/* The running fiber's step ends with its answer there. */
static void elmx_answers(elmx_w then, int64_t code, elmx_w text) {
    elmx_wait(ELMX_READY, then);
    elmx_host.now->code = code;
    elmx_host.now->text = text;
    elmx_enqueue(elmx_host.now);
}

/* Whether a chain of steps has gone on long enough: deep in the stack, or many of them. */
static int64_t elmx_host_deep(int64_t unused) {
    (void)unused;
    const char *here = __builtin_frame_address(0);
    if (elmx_host.base - here < (1 << 16) && ++elmx_host.steps < 1024) return ELMX_FALSE;
    elmx_host.steps = 0;
    return ELMX_TRUE;
}

static int64_t elmx_host_later(elmx_w then) {
    elmx_answers(then, 0, elmx_no_text());
    return 0;
}

static int64_t elmx_host_push(elmx_w run) {
    elmx_cleanup *c = elmx_need(malloc(sizeof *c));
    c->run = run;
    c->under = elmx_host.now->cleanups;
    elmx_host.now->cleanups = c;
    return 0;
}

static elmx_w elmx_unclean(elmx_fiber *f) {
    elmx_cleanup *c = f->cleanups;
    elmx_w run = c->run;
    f->cleanups = c->under;
    free(c);
    return run;
}

static int64_t elmx_host_pop(int64_t unused) {
    (void)unused;
    if (elmx_host.now->cleanups == NULL) elmx_internal("no cleanup to take back");
    elmx_drop(elmx_unclean(elmx_host.now));
    return 0;
}

static void elmx_interrupt(void);

static int64_t elmx_host_mask(int64_t by) {
    elmx_host.now->masked += (int32_t)by;
    if (!elmx_host.now->masked) elmx_interrupt();
    return elmx_stops(elmx_host.now);
}

static elmx_group *elmx_group_of(int64_t g) { return (elmx_group *)(intptr_t)g; }

static void elmx_group_free(elmx_group *g) {
    if (g->cores) elmx_cores_end(g);
    elmx_drop(g->held);
    free(g);
}

static int64_t elmx_host_group(int64_t unused) {
    (void)unused;
    elmx_group *g = elmx_need(calloc(1, sizeof *g));
    g->held = ELMX_NO_STEP;
    if (elmx_host.now->group) elmx_internal("two groups at once");
    elmx_host.now->group = g;
    return (int64_t)(intptr_t)g;
}

static int64_t elmx_host_hold(int64_t group, elmx_w value) {
    elmx_group *g = elmx_group_of(group);
    elmx_drop(g->held);
    g->held = value;
    return 0;
}

/* Takes what the group holds. */
static elmx_w elmx_host_held(int64_t group) {
    elmx_group *g = elmx_group_of(group);
    elmx_w value = g->held;
    g->held = ELMX_NO_STEP;
    if (value == ELMX_NO_STEP) elmx_internal("a group holds nothing");
    return value;
}

static elmx_fiber *elmx_fiber_new(elmx_group *of, elmx_w then) {
    elmx_fiber *f = elmx_need(calloc(1, sizeof *f));
    f->then = then;
    f->text = elmx_no_text();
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
static int64_t elmx_host_fork(int64_t group, int64_t code, elmx_w then) {
    elmx_group *g = elmx_group_of(group);
    elmx_fiber *f = elmx_fiber_new(g, then);
    f->code = code;
    f->holds = code >= 0;
    if (g->settled) {
        f->cancelled = 1;
        elmx_forget(f);
    }
    elmx_enqueue(f);
    return 0;
}

static void elmx_group_ends(elmx_group *g) {
    elmx_fiber *f = g->waiter;
    if (g->live == 0 && f) {
        g->waiter = NULL;
        elmx_answer(f, 0, elmx_no_text());
    }
}

/* Goes on once all of a group's fibers have ended. */
static int64_t elmx_host_join(int64_t group, elmx_w then) {
    elmx_group *g = elmx_group_of(group);
    elmx_wait(ELMX_JOINS, then);
    g->waiter = elmx_host.now;
    elmx_group_ends(g);
    return 0;
}

/* Goes on once a group has fewer than `room` other fibers. */
static int64_t elmx_host_room(int64_t group, int64_t room, elmx_w then) {
    elmx_group *g = elmx_group_of(group);
    elmx_host.now->first = 1;
    if (g->live - 1 >= room && g->cores) elmx_cores_heard();
    if (g->live - 1 < room) {
        elmx_answers(then, 0, elmx_no_text());
        return 0;
    }
    elmx_wait(ELMX_ROOM, then);
    g->acceptor = elmx_host.now;
    g->room = room;
    if (g->cores) elmx_cores_wait(g);
    return 0;
}

static void elmx_cancel(elmx_fiber *f);

/* Settling spares the winner. Cancellation from outside stops every member. */
static void elmx_group_stop(elmx_group *g, elmx_fiber *except) {
    for (elmx_fiber *f = g->first; f; f = f->right)
        if (f != except) elmx_cancel(f);
    if (g->cores) elmx_cores_stop(g);
}

/* Ends a group early: its other fibers are cancelled, and `then` is the next step of the one
 * that waits for it. Only the first call of a group does something. */
static int64_t elmx_host_settle(int64_t group, elmx_w then) {
    elmx_group *g = elmx_group_of(group);
    if (g->settled || g->waiter == NULL || elmx_stops(g->waiter)) {
        elmx_drop(then);
        return 0;
    }
    g->settled = 1;
    elmx_drop(g->waiter->then);
    g->waiter->then = then;
    elmx_group_stop(g, elmx_host.now);
    return 0;
}

/* Timers: a binary heap, the first to wake at its top. */

static void elmx_timer_put(elmx_fiber *f, size_t i) {
    elmx_host.timers[i] = f;
    f->heap = i;
}

static void elmx_timer_sift(elmx_fiber *f, size_t i) {
    elmx_fiber **t = elmx_host.timers;
    while (i > 0 && t[(i - 1) / 2]->wakes > f->wakes) {
        elmx_timer_put(t[(i - 1) / 2], i);
        i = (i - 1) / 2;
    }
    for (;;) {
        size_t k = 2 * i + 1;
        if (k + 1 < elmx_host.ntimers && t[k + 1]->wakes < t[k]->wakes) k++;
        if (k >= elmx_host.ntimers || t[k]->wakes >= f->wakes) break;
        elmx_timer_put(t[k], i);
        i = k;
    }
    elmx_timer_put(f, i);
}

static void elmx_timer_remove(elmx_fiber *f) {
    elmx_fiber *last = elmx_host.timers[--elmx_host.ntimers];
    if (last != f) elmx_timer_sift(last, f->heap);
    f->timed = 0;
}

static void elmx_timer_set(elmx_fiber *f, double ms) {
    f->wakes = elmx_clock() + ms;
    f->timed = 1;
    if (elmx_host.ntimers == elmx_host.captimers)
        elmx_host.timers = elmx_grow(elmx_host.timers, &elmx_host.captimers, sizeof *elmx_host.timers);
    elmx_timer_sift(f, elmx_host.ntimers++);
}

static int64_t elmx_host_sleep(double ms, elmx_w then) {
    if (!(ms > 0)) return elmx_host_later(then);
    elmx_wait(ELMX_SLEEPS, then);
    elmx_timer_set(elmx_host.now, ms);
    return 0;
}

/* Descriptors: at most one fiber reads one and one writes it. An operation is tried first, and
 * waits only if the system says so; one that blocks (a pipe or terminal the program was given)
 * is asked first. */

typedef struct {
    elmx_fiber *reader, *writer, *hangup;
    /* Watched by epoll; may have something to read; its other end has gone. */
    uint8_t watched, readable, gone, blocks;
    /* The last read got all it asked for. */
    uint8_t filled;
    /* Bytes given back, received before others, and a number for whoever reads it (streams.c). */
    elmx_w back;
    int64_t note;
    /* The descriptor's use this is about, 0 for none yet. */
    uint64_t use;
} elmx_file;

/* What this thread knows of each descriptor. */
ELMX_OWN elmx_file *elmx_files;
ELMX_OWN size_t elmx_nfiles;

/* What all threads know of one: its uses so far, twice, and 1 while it is open; and whether an
 * operation can block. */
typedef struct {
    _Atomic uint64_t use;
    /* The thread that has it, which alone closes it: another could close the next use of its number. */
    _Atomic(elmx_hosting *) owner;
    uint8_t blocks;
} elmx_slot;

#define ELMX_SLOTS 1024
static elmx_slot *_Atomic elmx_slots[1 << 20];

static elmx_slot *elmx_slot_of(int fd) {
    _Atomic(elmx_slot *) *at = &elmx_slots[(size_t)fd / ELMX_SLOTS];
    elmx_slot *some = atomic_load_explicit(at, memory_order_acquire);
    if (some == NULL) {
        elmx_slot *made = elmx_need(calloc(ELMX_SLOTS, sizeof *made));
        if (atomic_compare_exchange_strong(at, &some, made)) some = made;
        else free(made);
    }
    return &some[fd % ELMX_SLOTS];
}

static elmx_file *elmx_file_of(int fd) {
    if ((size_t)fd >= elmx_nfiles) {
        size_t n = elmx_nfiles ? elmx_nfiles : 64;
        while (n <= (size_t)fd) n *= 2;
        elmx_files = elmx_need(realloc(elmx_files, n * sizeof *elmx_files));
        memset(elmx_files + elmx_nfiles, 0, (n - elmx_nfiles) * sizeof *elmx_files);
        elmx_nfiles = n;
    }
    elmx_file *file = &elmx_files[fd];
    elmx_slot *slot = elmx_slot_of(fd);
    uint64_t use = atomic_load_explicit(&slot->use, memory_order_acquire);
    if (file->use != use) *file = (elmx_file){.use = use, .readable = 1, .blocks = slot->blocks};
    return file;
}

/* The low 31 bits name the descriptor, and the others say which use of it this is, so that one
 * closed is never taken for the next with its number. The three standard streams are their
 * numbers. */
static int64_t elmx_handle(int fd, uint64_t use) { return (int64_t)(use >> 1 << 31) | fd; }

static int elmx_blocks(int fd);

/* The handle of descriptor `fd`, just opened, which is the caller's; `asks` whether it may block. */
static int64_t elmx_file_open(int fd, int asks) {
    if ((size_t)fd / ELMX_SLOTS >= sizeof elmx_slots / sizeof *elmx_slots) {
        close(fd);
        return -EMFILE;
    }
    elmx_slot *slot = elmx_slot_of(fd);
    /* Skip a retired slot instead of reopening it forever. */
    while (slot->use >> 1 == UINT32_MAX) {
        int next = fcntl(fd, F_DUPFD_CLOEXEC, fd + 1);
        int error = errno;
        close(fd);
        if (next < 0) return -error;
        fd = next;
        slot = elmx_slot_of(fd);
    }
    slot->blocks = asks && elmx_blocks(fd);
    slot->owner = &elmx_host;
    uint64_t use = (slot->use | 1) + 2;
    atomic_store_explicit(&slot->use, use, memory_order_release);
    return elmx_handle(fd, use);
}

static int elmx_fd(int64_t handle) {
    if (handle < 0) return -1;
    int fd = (int)(handle & INT32_MAX);
    if ((size_t)fd / ELMX_SLOTS >= sizeof elmx_slots / sizeof *elmx_slots) return -1;
    uint64_t use = atomic_load_explicit(&elmx_slot_of(fd)->use, memory_order_acquire);
    return use & 1 && elmx_handle(fd, use) == handle ? fd : -1;
}

/* Whether an operation on `fd` can block for longer than a disk takes. */
static int elmx_blocks(int fd) {
    int flags = fcntl(fd, F_GETFL);
    struct stat s;
    return flags >= 0 && !(flags & O_NONBLOCK) && !(fstat(fd, &s) == 0 && S_ISREG(s.st_mode));
}

/* Whether epoll will tell when `fd` can be used; if not, it always can. */
static int elmx_watch(int fd) {
    elmx_file *file = elmx_file_of(fd);
    if (file->watched) return 1;
    struct epoll_event e = {.events = EPOLLIN | EPOLLOUT | EPOLLRDHUP | EPOLLET, .data.u64 = (uint64_t)elmx_handle(fd, file->use)};
    if (epoll_ctl(elmx_host.epoll, EPOLL_CTL_ADD, fd, &e) != 0) return 0;
    file->watched = 1;
    return 1;
}

static int elmx_can(int fd, short what) {
    struct pollfd p = {.fd = fd, .events = what};
    return poll(&p, 1, 0) != 0;
}

enum { ELMX_CHUNK = 1 << 16 };

enum { ELMX_RECEIVE, ELMX_ACCEPT, ELMX_SEND, ELMX_SEND_PAIR, ELMX_CONNECT, ELMX_LINE };

static elmx_w elmx_str_mend(const char *b, int64_t n);
static elmx_w elmx_bytes_slice(elmx_w s, int64_t from, int64_t to);

/* Standard input's bytes read and not used yet, by this thread: it is for one to read. */
ELMX_OWN struct {
    char *bytes;
    size_t at, len, cap;
    int ended;
} elmx_in;

/* Waits, if `fd` can be waited for. */
static int elmx_again(int fd) { return errno == EINTR ? 1 : errno == EAGAIN && elmx_watch(fd) ? 0 : -1; }

/* A large read, when the bytes are already waiting, can go straight into the result.
 * Do not allocate for bytes that a peer has only promised. */
static size_t elmx_read_size(int fd, int64_t limit) {
    if (limit <= (int64_t)ELMX_CHUNK) return (size_t)limit;
    int waiting;
    if (ioctl(fd, FIONREAD, &waiting) < 0 || waiting <= (int)ELMX_CHUNK) return ELMX_CHUNK;
    if (waiting > limit) waiting = (int)limit;
    if (waiting > (1 << 20)) waiting = 1 << 20;
    return elmx_fits((size_t)waiting + 24) ? (size_t)waiting : ELMX_CHUNK;
}

/* Where a read goes that may get little. */
ELMX_OWN char elmx_input[ELMX_CHUNK];

static void elmx_try_read(elmx_fiber *f) {
    int fd = f->fd;
    elmx_file *file = elmx_file_of(fd);
    for (;;) {
        ssize_t n = -1;
        errno = EAGAIN;
        int last = f->idle && elmx_draining;
        if (file->blocks ? elmx_can(fd, POLLIN) || !elmx_watch(fd) : file->readable || !file->watched || last) {
            if (f->op == ELMX_ACCEPT) {
                n = accept4(fd, NULL, NULL, SOCK_NONBLOCK | SOCK_CLOEXEC);
            } else {
                size_t max = elmx_read_size(fd, f->code);
                size_t len = (size_t)elmx_str_len(f->text);
                /* What gets much is read into its string. A request that gets little would
                 * have to touch, and give back, the memory of a whole chunk for it. */
                int copied = !len && file->watched && !file->filled && max <= ELMX_CHUNK;
                char *dest = elmx_input;
                elmx_w buffer = 0;
                if (copied) {
                } else if (len) {
                    buffer = f->text = elmx_str_reserve(f->text, len + max);
                    ELMX_F(buffer)[0] = len;
                    dest = (char *)(ELMX_F(buffer) + 1) + len;
                } else {
                    /* Nothing reserved while waiting. malloc can reuse a dropped chunk. */
                    buffer = elmx_str_new((int64_t)max, &dest);
                }
                n = read(fd, dest, max);
                if (n > 0) {
                    file->filled = (size_t)n == max;
                    if (copied) buffer = elmx_str_of(elmx_input, n);
                    if ((size_t)n < max && file->watched && !file->gone) file->readable = 0;
                    if (!len) {
                        elmx_drop(f->text);
                        /* A small request must not pin a whole chunk. Shrink in place
                         * where possible, keeping the allocator's charge accurate. */
                        if (!copied && ELMX_LARGE(ELMX_H(buffer)) && (size_t)n < max / 2)
                            buffer = elmx_resize_buffer(buffer, 16 + (((size_t)n + 7) & ~(size_t)7));
                    }
                    ELMX_F(buffer)[0] = len + (size_t)n;
                    elmx_answer(f, n, buffer);
                    return;
                }
                if (!len && !copied) {
                    int error = errno;
                    elmx_drop(buffer);
                    errno = error;
                }
            }
        }
        if (n < 0) {
            int next = elmx_again(fd);
            if (next > 0) continue;
            if (next == 0) {
                if (!file->gone) file->readable = 0;
                if (last) {
                    elmx_drop(f->text);
                    elmx_answer(f, f->op == ELMX_ACCEPT ? -ECANCELED : 0, elmx_no_text());
                    return;
                }
                f->waits = ELMX_READS;
                file->reader = f;
                return;
            }
            int error = errno;
            elmx_drop(f->text);
            elmx_answer(f, -(int64_t)error, elmx_no_text());
            return;
        }
        if (f->op == ELMX_ACCEPT) {
            int one = 1;
            setsockopt((int)n, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
            int64_t handle = elmx_file_open((int)n, 0);
            f->holds = handle >= 0;
            elmx_answer(f, handle, elmx_no_text());
            return;
        }
        elmx_drop(f->text);
        elmx_answer(f, n, elmx_no_text());
        return;
    }
}

static void elmx_try_write(elmx_fiber *f) {
    int fd = f->fd;
    elmx_file *file = elmx_file_of(fd);
    if (f->op == ELMX_CONNECT) {
        int error = 0;
        socklen_t size = sizeof error;
        if (!elmx_can(fd, POLLOUT)) {
            f->waits = ELMX_WRITES;
            file->writer = f;
            return;
        }
        getsockopt(fd, SOL_SOCKET, SO_ERROR, &error, &size);
        if (error) {
            f->holds = 0;
            elmx_host_close(f->code);
        }
        elmx_answer(f, error ? -(int64_t)error : f->code, elmx_no_text());
        return;
    }
    /* code counts all bytes sent, including any part of the first buffer. */
    int pair = f->op == ELMX_SEND_PAIR;
    elmx_w body = pair ? ELMX_F(f->text)[1] : f->text;
    elmx_w head = pair ? ELMX_F(f->text)[0] : 0;
    int64_t prefix = pair ? elmx_str_len(head) : 0;
    for (;;) {
        size_t left = (size_t)(prefix + elmx_str_len(body) - f->code);
        if (left == 0) break;
        ssize_t n = -1;
        errno = EAGAIN;
        if (f->code < prefix) {
            struct iovec parts[2] = {
                {(void *)(elmx_str_bytes(head) + f->code), (size_t)(prefix - f->code)},
                {(void *)elmx_str_bytes(body), (size_t)elmx_str_len(body)}
            };
            n = writev(fd, parts, 2);
        } else if (!file->blocks || elmx_can(fd, POLLOUT) || !elmx_watch(fd)) {
            /* A pipe with room has it for this much. */
            if (file->blocks && left > 4096) left = 4096;
            n = write(fd, elmx_str_bytes(body) + (f->code - prefix), left);
        }
        if (n >= 0) {
            f->code += n;
            continue;
        }
        int next = elmx_again(fd);
        if (next > 0) continue;
        if (next == 0) {
            f->waits = ELMX_WRITES;
            file->writer = f;
            return;
        }
        int64_t error = errno;
        elmx_drop(f->text);
        elmx_answer(f, -error, elmx_no_text());
        return;
    }
    elmx_drop(f->text);
    elmx_answer(f, 0, elmx_no_text());
}

/* The next line of standard input, if a whole one or the last has been read. */
static int elmx_take_line(elmx_fiber *f) {
    char *from = elmx_in.bytes + elmx_in.at;
    size_t have = elmx_in.len - elmx_in.at;
    char *end = have ? memchr(from, '\n', have) : NULL;
    if (end == NULL && !elmx_in.ended) return 0;
    if (have == 0) {
        elmx_answer(f, 0, elmx_no_text());
        return 1;
    }
    size_t n = end ? (size_t)(end - from) : have;
    elmx_in.at += n + (end != NULL);
    if (n > 0 && from[n - 1] == '\r') n--;
    elmx_answer(f, 1, elmx_str_mend(from, (int64_t)n));
    return 1;
}

static void elmx_try_line(elmx_fiber *f) {
    elmx_file *file = elmx_file_of(0);
    while (!elmx_take_line(f)) {
        if (elmx_in.at > 0) {
            memmove(elmx_in.bytes, elmx_in.bytes + elmx_in.at, elmx_in.len - elmx_in.at);
            elmx_in.len -= elmx_in.at;
            elmx_in.at = 0;
        }
        if (elmx_in.cap - elmx_in.len < ELMX_CHUNK) {
            elmx_in.cap = 2 * elmx_in.cap + ELMX_CHUNK;
            elmx_in.bytes = elmx_need(realloc(elmx_in.bytes, elmx_in.cap));
        }
        ssize_t n = -1;
        errno = EAGAIN;
        if (!file->blocks || elmx_can(0, POLLIN) || !elmx_watch(0))
            n = read(0, elmx_in.bytes + elmx_in.len, ELMX_CHUNK);
        if (n > 0) {
            elmx_in.len += (size_t)n;
            continue;
        }
        int next = n == 0 ? -1 : elmx_again(0);
        if (next == 0) {
            f->waits = ELMX_READS;
            file->reader = f;
            return;
        }
        if (next < 0) elmx_in.ended = 1;
    }
}

static void elmx_try(elmx_fiber *f) {
    if (f->op == ELMX_LINE) elmx_try_line(f);
    else if (f->op == ELMX_RECEIVE || f->op == ELMX_ACCEPT) elmx_try_read(f);
    else elmx_try_write(f);
}

/* The running fiber's step ends in operation `op` on `handle`. */
static void elmx_operate(int64_t handle, int op, int64_t code, elmx_w text, elmx_w then) {
    int fd = elmx_fd(handle);
    if (fd < 0) {
        elmx_drop(text);
        elmx_answers(then, -EBADF, elmx_no_text());
        return;
    }
    elmx_file *file = elmx_file_of(fd);
    if ((op == ELMX_SEND || op == ELMX_SEND_PAIR || op == ELMX_CONNECT ? file->writer : file->reader) != NULL) {
        elmx_drop(text);
        elmx_answers(then, -EBUSY, elmx_no_text());
        return;
    }
    elmx_wait(ELMX_READS, then);
    elmx_fiber *f = elmx_host.now;
    f->fd = fd;
    f->op = (uint8_t)op;
    f->code = code;
    f->text = text;
    elmx_try(f);
}

static int64_t elmx_host_receive(int64_t fd, int64_t max, double ms, elmx_w then) {
    if (max < 1) max = 1;
    int known = elmx_fd(fd);
    elmx_file *file = known > 2 ? elmx_file_of(known) : NULL;
    if (file && file->back) {
        elmx_w text = file->back;
        file->back = 0;
        int64_t n = elmx_str_len(text);
        if (n > max) {
            file->back = elmx_bytes_slice(text, max, n);
            elmx_w first = elmx_bytes_slice(text, 0, max);
            elmx_drop(text);
            text = first;
            n = max;
        }
        elmx_answers(then, n, text);
        return 0;
    }
    if (fd == 0 && elmx_in.len > elmx_in.at) {
        size_t n = elmx_in.len - elmx_in.at;
        if ((int64_t)n > max) n = (size_t)max;
        elmx_w text = elmx_str_of(elmx_in.bytes + elmx_in.at, (int64_t)n);
        elmx_in.at += n;
        elmx_answers(then, (int64_t)n, text);
        return 0;
    }
    elmx_operate(fd, ELMX_RECEIVE, max, elmx_no_text(), then);
    if (ms > 0 && elmx_host.now->waits == ELMX_READS) elmx_timer_set(elmx_host.now, ms);
    return 0;
}

static int64_t elmx_host_receive_into(int64_t fd, elmx_w prefix, int64_t left, double ms, elmx_w then) {
    elmx_operate(fd, ELMX_RECEIVE, left, prefix, then);
    if (ms > 0 && elmx_host.now->waits == ELMX_READS) elmx_timer_set(elmx_host.now, ms);
    return 0;
}

static int64_t elmx_host_line(elmx_w then) {
    elmx_operate(0, ELMX_LINE, 0, elmx_no_text(), then);
    return 0;
}

static int64_t elmx_host_accept(int64_t fd, elmx_w then) {
    elmx_operate(fd, ELMX_ACCEPT, 0, elmx_no_text(), then);
    return 0;
}

static int64_t elmx_host_send(int64_t fd, elmx_w bytes, elmx_w then) {
    if (fd == 1) {
        elmx_host_print(1, bytes);
        elmx_drop(bytes);
        elmx_answers(then, 0, elmx_no_text());
        return 0;
    }
    if (fd == 2) elmx_flush();
    elmx_operate(fd, ELMX_SEND, 0, bytes, then);
    return 0;
}

/* Keep both references together across partial writes, close and cancellation. */
static int64_t elmx_host_send_pair(int64_t fd, elmx_w head, elmx_w body, elmx_w then) {
    elmx_w pair = elmx_con(0, 2, 2);
    ELMX_F(pair)[0] = head;
    ELMX_F(pair)[1] = body;
    elmx_operate(fd, ELMX_SEND_PAIR, 0, pair, then);
    return 0;
}

static void elmx_transfer_leave(elmx_fiber *f);
static void elmx_transfer_end(elmx_fiber *f, int64_t code);
static void elmx_transfer_run(elmx_fiber *f);

static int64_t elmx_host_close(int64_t handle) {
    int fd = elmx_fd(handle);
    if (fd < 3) return 0;
    if (elmx_slot_of(fd)->owner != &elmx_host) return -EPERM;
    elmx_file *file = elmx_file_of(fd);
    /* Before it is closed: another thread may then have it at once. */
    elmx_slot_of(fd)->use = file->use & ~UINT64_C(1);
    elmx_fiber *waiting[2] = {file->reader, file->writer};
    if (file->hangup) elmx_answer(file->hangup, 0, elmx_no_text());
    if (file->back) elmx_drop(file->back);
    *file = (elmx_file){0};
    for (int i = 0; i < 2; i++) {
        if (!waiting[i]) continue;
        if (waiting[i]->transfer) {
            if (waiting[i]->waits == ELMX_READY) elmx_dequeue(waiting[i]);
            elmx_transfer_end(waiting[i], -EBADF - 1000 * i);
            continue;
        }
        elmx_drop(waiting[i]->text);
        elmx_answer(waiting[i], -EBADF, elmx_no_text());
    }
    return close(fd) == 0 || errno == EINTR ? 0 : -(int64_t)errno;
}

/* The address of `host`, written as numbers or `localhost`, and its length; 0 if it is a name. */
static socklen_t elmx_address(const char *host, int64_t port, struct sockaddr_storage *at) {
    memset(at, 0, sizeof *at);
    struct sockaddr_in *v4 = (struct sockaddr_in *)at;
    struct sockaddr_in6 *v6 = (struct sockaddr_in6 *)at;
    if (strcmp(host, "localhost") == 0) host = "127.0.0.1";
    if (inet_pton(AF_INET, host, &v4->sin_addr) == 1) {
        v4->sin_family = AF_INET;
        v4->sin_port = htons((uint16_t)port);
        return sizeof *v4;
    }
    if (inet_pton(AF_INET6, host, &v6->sin6_addr) == 1) {
        v6->sin6_family = AF_INET6;
        v6->sin6_port = htons((uint16_t)port);
        return sizeof *v6;
    }
    return 0;
}

/* A C string of `s`, or NULL if a zero byte would end it early. */
static char *elmx_c_string(elmx_w s) {
    size_t n = (size_t)elmx_str_len(s);
    if (n > 0 && memchr(elmx_str_bytes(s), 0, n)) return NULL;
    char *c = elmx_need(malloc(n + 1));
    memcpy(c, elmx_str_bytes(s), n);
    c[n] = 0;
    return c;
}

static int64_t elmx_listen_at(const char *host, int64_t port) {
    struct sockaddr_storage at;
    socklen_t size = port < 0 || port > 65535 ? 0 : elmx_address(host, port, &at);
    if (size == 0) return -EINVAL;
    int fd = socket(at.ss_family, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (fd < 0) return -(int64_t)errno;
    int one = 1;
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    if (bind(fd, (struct sockaddr *)&at, size) != 0 || listen(fd, 4096) != 0) {
        int64_t error = errno;
        close(fd);
        return -error;
    }
    return elmx_file_open(fd, 0);
}

static int64_t elmx_host_listen(elmx_w host, int64_t port) {
    char *name = elmx_c_string(host);
    if (name == NULL) return -EINVAL;
    int64_t fd = elmx_listen_at(name, port);
    free(name);
    return fd;
}

/* The port a listening socket has: the system chooses one for port 0. */
static int64_t elmx_host_port(int64_t fd) {
    struct sockaddr_storage at;
    socklen_t size = sizeof at;
    if (getsockname(elmx_fd(fd), (struct sockaddr *)&at, &size) != 0) return 0;
    return ntohs(at.ss_family == AF_INET6 ? ((struct sockaddr_in6 *)&at)->sin6_port
                                          : ((struct sockaddr_in *)&at)->sin_port);
}

/* The pool. */

enum { ELMX_READ_FILE, ELMX_WRITE_FILE, ELMX_APPEND_FILE, ELMX_REMOVE, ELMX_RENAME, ELMX_MAKE_DIRECTORY,
       ELMX_LIST_DIRECTORY, ELMX_INFO, ELMX_OPEN_READ, ELMX_OPEN_WRITE, ELMX_LOOKUP, ELMX_PROCESS, ELMX_SQL, ELMX_START };

struct elmx_job {
    struct elmx_child *child;
    elmx_job *next;
    elmx_fiber *fiber;
    elmx_hosting *host; /* The thread that waits for it. */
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
    void (*stopped)(elmx_job *); /* Told of `stop`, if it is not NULL. */
};

#define ELMX_POOL_THREADS 4

static struct {
    pthread_mutex_t lock;
    pthread_cond_t work;
    elmx_job *first, *last;
    int idle, threads;
} elmx_jobs = {.lock = PTHREAD_MUTEX_INITIALIZER, .work = PTHREAD_COND_INITIALIZER};

static void elmx_job_room(elmx_job *j, size_t more) {
    if (j->cap - j->len >= more) return;
    size_t cap = j->cap ? 2 * j->cap : 4096;
    while (cap - j->len < more) cap *= 2;
    j->bytes = elmx_need(realloc(j->bytes, cap));
    j->cap = cap;
}

static void elmx_job_add(elmx_job *j, const char *b, size_t n) {
    elmx_job_room(j, n);
    memcpy(j->bytes + j->len, b, n);
    j->len += n;
}

static int64_t elmx_read_file(elmx_job *j) {
    int fd = open(j->path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) return -(int64_t)errno;
    struct stat s;
    if (fstat(fd, &s) == 0 && s.st_size > 0) elmx_job_room(j, (size_t)s.st_size + 1);
    int64_t error = 0;
    for (;;) {
        elmx_job_room(j, 1);
        ssize_t n = read(fd, j->bytes + j->len, j->cap - j->len);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) error = -(int64_t)errno;
        if (n <= 0) break;
        j->len += (size_t)n;
    }
    close(fd);
    return error;
}

static int64_t elmx_write_file(elmx_job *j, int how) {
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
static int64_t elmx_make_directory(char *path) {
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

static int64_t elmx_list_directory(elmx_job *j) {
    DIR *d = opendir(j->path);
    if (d == NULL) return -(int64_t)errno;
    struct dirent *e;
    while (errno = 0, (e = readdir(d)) != NULL)
        if (strcmp(e->d_name, ".") != 0 && strcmp(e->d_name, "..") != 0)
            elmx_job_add(j, e->d_name, strlen(e->d_name) + 1);
    int64_t error = -(int64_t)errno;
    closedir(d);
    return error;
}

/* `kind size modified`: 0 a file, 1 a directory, 2 something else; bytes; milliseconds. */
static int64_t elmx_file_info(elmx_job *j) {
    struct stat s;
    if (stat(j->path, &s) != 0) return -(int64_t)errno;
    char line[96];
    int n = snprintf(line, sizeof line, "%d %lld %lld", S_ISREG(s.st_mode) ? 0 : S_ISDIR(s.st_mode) ? 1 : 2,
                     (long long)s.st_size, (long long)s.st_mtim.tv_sec * 1000 + s.st_mtim.tv_nsec / 1000000);
    elmx_job_add(j, line, (size_t)n);
    return 0;
}

/* The first address of a host, as numbers; -EHOSTUNREACH if there is none. */
static int64_t elmx_lookup(elmx_job *j) {
    struct addrinfo want = {.ai_socktype = SOCK_STREAM}, *all;
    if (getaddrinfo(j->path, NULL, &want, &all) != 0) return -EHOSTUNREACH;
    char name[NI_MAXHOST];
    int failed = getnameinfo(all->ai_addr, all->ai_addrlen, name, sizeof name, NULL, 0, NI_NUMERICHOST);
    freeaddrinfo(all);
    if (failed) return -EHOSTUNREACH;
    elmx_job_add(j, name, strlen(name));
    return 0;
}

/* Both process APIs use the same argument encoding and child environment. */
static int elmx_spawn_program(elmx_job *j, const int stdio[3], pid_t *pid, int wake) {
    if (j->size && j->data[j->size - 1]) return EINVAL;
    size_t n = 0;
    for (size_t i = 0; i < j->size; i++) n += j->data[i] == 0;
    char **argv = elmx_need(malloc((n + 2) * sizeof *argv));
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
        pthread_mutex_lock(&elmx_jobs.lock);
        error = j->stop ? ECANCELED : posix_spawnp(pid, j->path, &files, &how, argv, environ);
        if (!error && wake >= 0) j->pid = *pid, j->wake = wake;
        pthread_mutex_unlock(&elmx_jobs.lock);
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
static int64_t elmx_process(elmx_job *j) {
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
    int failed = elmx_spawn_program(j, (int[]){-1, out[1], err[1]}, &pid, wake);
    close(out[1]);
    close(err[1]);
    elmx_job errors = {0};
    struct pollfd p[3] = {
        {.fd = out[0], .events = POLLIN}, {.fd = err[0], .events = POLLIN}, {.fd = wake, .events = POLLIN}};
    for (int open = failed ? 0 : 2; open > 0;) {
        if (poll(p, 3, -1) < 0) continue;
        if (p[2].revents) break; /* Cancelled. What the process started may hold the pipes for long. */
        for (int i = 0; i < 2; i++) {
            if (p[i].fd < 0 || p[i].revents == 0) continue;
            elmx_job *to = i ? &errors : j;
            elmx_job_room(to, 1 << 14);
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
    pthread_mutex_lock(&elmx_jobs.lock);
    j->pid = 0;
    while (waitpid(pid, &status, 0) < 0 && errno == EINTR) {}
    pthread_mutex_unlock(&elmx_jobs.lock);
    close(wake);
    char line[32];
    size_t k = (size_t)snprintf(line, sizeof line, "%zu ", j->len);
    elmx_job_room(j, k + errors.len + 1);
    memmove(j->bytes + k, j->bytes, j->len);
    memcpy(j->bytes, line, k);
    j->len += k;
    if (errors.len) elmx_job_add(j, errors.bytes, errors.len);
    free(errors.bytes);
    return WIFSIGNALED(status) ? 128 + WTERMSIG(status) : WEXITSTATUS(status);
}

static int64_t elmx_spawn_interactive(elmx_job *j);
static void elmx_child_give(elmx_job *j);

static int64_t elmx_work(elmx_job *j) {
    switch (j->op) {
        case ELMX_READ_FILE: return elmx_read_file(j);
        case ELMX_WRITE_FILE: return elmx_write_file(j, O_TRUNC);
        case ELMX_APPEND_FILE: return elmx_write_file(j, O_APPEND);
        case ELMX_REMOVE: return remove(j->path) == 0 ? 0 : -(int64_t)errno;
        case ELMX_RENAME: return rename(j->path, j->data) == 0 ? 0 : -(int64_t)errno;
        case ELMX_MAKE_DIRECTORY: return elmx_make_directory(j->path);
        case ELMX_LIST_DIRECTORY: return elmx_list_directory(j);
        case ELMX_INFO: return elmx_file_info(j);
        case ELMX_LOOKUP: return elmx_lookup(j);
        case ELMX_PROCESS: return elmx_process(j);
        case ELMX_START: return elmx_spawn_interactive(j);
        default: break;
    }
    int write = j->op == ELMX_OPEN_WRITE;
    int fd = open(j->path, (write ? O_WRONLY | O_CREAT | (j->data[0] ? O_APPEND : O_TRUNC) : O_RDONLY) | O_CLOEXEC, 0666);
    return fd < 0 ? -(int64_t)errno : fd;
}

/* Gives a job back to the thread that waits for it. */
static void elmx_job_give(elmx_job *j) {
    j->next = j->host->done;
    j->host->done = j;
    elmx_wake(j->host->event);
}

static void *elmx_pool_thread(void *unused) {
    (void)unused;
    pthread_mutex_lock(&elmx_jobs.lock);
    for (;;) {
        while (elmx_jobs.first == NULL) {
            elmx_jobs.idle++;
            pthread_cond_wait(&elmx_jobs.work, &elmx_jobs.lock);
            elmx_jobs.idle--;
        }
        elmx_job *j = elmx_jobs.first;
        elmx_jobs.first = j->next;
        if (j->next == NULL) elmx_jobs.last = NULL;
        pthread_mutex_unlock(&elmx_jobs.lock);
        j->code = elmx_work(j);
        pthread_mutex_lock(&elmx_jobs.lock);
        elmx_job_give(j);
    }
    return NULL;
}

/* Starts a thread that signals leave alone: whether it runs. */
static int elmx_start_thread(void *(*run)(void *), void *with, size_t stack) {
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

static void elmx_hire(void) {
    if (elmx_start_thread(elmx_pool_thread, NULL, 1 << 18)) elmx_jobs.threads++;
    else if (elmx_jobs.threads == 0) elmx_out_of_memory();
}

static int64_t elmx_host_job(int64_t op, elmx_w path, elmx_w data, elmx_w then) {
    char *name = elmx_c_string(path);
    elmx_drop(path);
    /* Both rename arguments are paths. Only the terminator we add is allowed. */
    if (op == ELMX_RENAME) {
        if (memchr(elmx_str_bytes(data), 0, (size_t)elmx_str_len(data))) {
            free(name);
            name = NULL;
        }
        data = elmx_str_append(data, elmx_str_of("", 1));
    }
    if (name == NULL) {
        elmx_drop(data);
        elmx_answers(then, -EINVAL, elmx_no_text());
        return 0;
    }
    elmx_wait(ELMX_WORKS, then);
    elmx_fiber *f = elmx_host.now;
    f->text = data;
    elmx_job *j = elmx_need(calloc(1, sizeof *j));
    j->fiber = f;
    j->host = &elmx_host;
    j->op = (int)op;
    j->path = name;
    j->data = elmx_str_bytes(data);
    j->size = (size_t)elmx_str_len(data);
    f->code = (int64_t)(intptr_t)j;
    pthread_mutex_lock(&elmx_jobs.lock);
    if (elmx_jobs.last) elmx_jobs.last->next = j;
    else elmx_jobs.first = j;
    elmx_jobs.last = j;
    if (elmx_jobs.idle == 0 && elmx_jobs.threads < ELMX_POOL_THREADS) elmx_hire();
    pthread_cond_signal(&elmx_jobs.work);
    pthread_mutex_unlock(&elmx_jobs.lock);
    return 0;
}

static void elmx_jobs_done(void) {
    pthread_mutex_lock(&elmx_jobs.lock);
    elmx_job *j = elmx_host.done, *next;
    elmx_host.done = NULL;
    pthread_mutex_unlock(&elmx_jobs.lock);
    for (; j; j = next) {
        next = j->next;
        elmx_fiber *f = j->fiber;
        elmx_drop(f->text);
        if (j->child) elmx_child_give(j);
        if ((j->op == ELMX_OPEN_READ || j->op == ELMX_OPEN_WRITE) && j->code >= 0) {
            j->code = elmx_file_open((int)j->code, 1);
            f->holds = j->code >= 0;
        }
        elmx_answer(f, j->code, j->len == 0 ? elmx_no_text()
                              : j->op == ELMX_SQL && j->code < 0 ? elmx_str_mend(j->bytes, (int64_t)j->len)
                              : elmx_str_of(j->bytes, (int64_t)j->len));
        free(j->bytes);
        free(j->path);
        free(j);
    }
}

/* Connects to an address written as numbers. */
static int64_t elmx_host_connect(elmx_w host, int64_t port, elmx_w then) {
    char *name = elmx_c_string(host);
    elmx_drop(host);
    struct sockaddr_storage at;
    socklen_t size = name == NULL || port < 0 || port > 65535 ? 0 : elmx_address(name, port, &at);
    free(name);
    int fd = size == 0 ? -1 : socket(at.ss_family, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (fd < 0) {
        elmx_answers(then, size == 0 ? -EINVAL : -(int64_t)errno, elmx_no_text());
        return 0;
    }
    int one = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
    if (connect(fd, (struct sockaddr *)&at, size) != 0 && errno != EINPROGRESS) {
        int64_t error = errno;
        close(fd);
        elmx_answers(then, -error, elmx_no_text());
        return 0;
    }
    int64_t handle = elmx_file_open(fd, 0);
    if (handle < 0) {
        elmx_answers(then, handle, elmx_no_text());
        return 0;
    }
    elmx_watch(elmx_fd(handle));
    elmx_host.now->holds = 1;
    elmx_operate(handle, ELMX_CONNECT, handle, elmx_no_text(), then);
    return 0;
}

/* Cancelling. */

static void elmx_cancel(elmx_fiber *f) {
    if (f->cancelled) return;
    f->cancelled = 1;
    if (f->masked > 0) return;
    if (f->transfer) {
        if (f->waits == ELMX_READY) elmx_dequeue(f);
        elmx_transfer_leave(f);
    } else switch (f->waits) {
        case ELMX_RUNS: return; /* It stops at the end of its step. */
        case ELMX_WORKS: { /* It ends by itself, but for a process. */
            elmx_job *j = (elmx_job *)(intptr_t)f->code;
            pthread_mutex_lock(&elmx_jobs.lock);
            __atomic_store_n(&j->stop, 1, __ATOMIC_RELAXED);
            if (j->stopped) j->stopped(j);
            if (j->pid > 0) {
                kill(j->pid, SIGKILL);
                elmx_wake(j->wake);
            }
            pthread_mutex_unlock(&elmx_jobs.lock);
            return;
        }
        case ELMX_JOINS: elmx_group_stop(f->group, NULL); return;
        case ELMX_READY: elmx_dequeue(f); break;
        case ELMX_READS: elmx_files[f->fd].reader = NULL; break;
        case ELMX_WRITES: elmx_files[f->fd].writer = NULL; break;
        case ELMX_ROOM: f->of->acceptor = NULL; break;
        case ELMX_CHANGES: elmx_cell_leave(f); break;
        case ELMX_HANGUP: elmx_files[f->fd].hangup = NULL; break;
        case ELMX_AWAITS: elmx_latch_leave(f); break;
        default: break;
    }
    if (f->timed) elmx_timer_remove(f);
    elmx_forget(f);
    elmx_enqueue(f);
}

/* The loop. */

/* `n` fibers of a group have ended. */
static void elmx_group_left(elmx_group *g, int64_t n) {
    g->live -= n;
    elmx_fiber *a = g->acceptor;
    if (a && g->live - 1 < g->room) {
        g->acceptor = NULL;
        elmx_answer(a, 0, elmx_no_text());
    }
    elmx_group_ends(g);
}

static void elmx_fiber_ends(elmx_fiber *f) {
    elmx_group *g = f->of;
    if (g) {
        if (f->left) f->left->right = f->right;
        else g->first = f->right;
        if (f->right) f->right->left = f->left;
        elmx_group_left(g, 1);
        if (elmx_host.core) elmx_core_left(elmx_host.core, g);
    } else {
        elmx_host.root = NULL;
    }
    free(f);
}

/* After a step of `f`: it waits, or a cancelled one is to stop, or it has ended. */
static void elmx_settle_step(elmx_fiber *f) {
    if (f->waits != ELMX_RUNS) {
        if (elmx_stops(f)) {
            f->cancelled = 0; /* For elmx_cancel to go through. */
            elmx_cancel(f);
        }
        return;
    }
    if (f->group) elmx_internal("a group nobody waits for");
    if (f->cancelled && f->cleanups) {
        /* The next cleanup, which nothing interrupts. */
        f->masked = 1;
        f->then = elmx_unclean(f);
        f->text = elmx_no_text();
        f->code = 0;
        elmx_enqueue(f);
        return;
    }
    elmx_fiber_ends(f);
}

static void elmx_step(elmx_fiber *f) {
    elmx_w then = f->then;
    const elmx_w args[2] = {(elmx_w)f->code, f->text};
    int joined = f->group != NULL;
    elmx_group *g = f->group;
    f->group = NULL;
    f->waits = ELMX_RUNS;
    f->child = NULL;
    f->holds = 0;
    f->idle = 0;
    f->then = ELMX_NO_STEP;
    f->text = elmx_no_text();
    elmx_host.now = f;
    if (then != ELMX_NO_STEP) elmx_apply(then, 2, args);
    elmx_host.now = NULL;
    if (joined) elmx_group_free(g);
    elmx_settle_step(f);
}

/* Even with an empty cleanup stack a masked acquisition or release can be in flight.
 * The first signal requests cancellation and a second one terminates immediately. */
_Static_assert(ATOMIC_INT_LOCK_FREE == 2, "signals need lock-free integer atomics");
static atomic_int elmx_signal;
/* What wakes the program's first thread, the one a signal comes to. */
static int elmx_signal_event;

/* How long the servers have to end what they have begun, in ms. */
#define ELMX_DRAIN_TIME 8000
static double elmx_drain_until;
static int elmx_drained;

/* Ends what is idle on this thread, unless something has come for it. */
static void elmx_drain(void) {
    for (size_t fd = 0; fd < elmx_nfiles; fd++) {
        elmx_fiber *f = elmx_files[fd].reader;
        if (!f || !f->idle || f->transfer) continue;
        elmx_files[fd].reader = NULL;
        elmx_try(f);
    }
}

/* The signal cancels the program, but servers first end what they have begun. */
static void elmx_interrupt(void) {
    if (!elmx_signal || !elmx_host.root) return;
    if (elmx_servers > 0) {
        if (!elmx_draining) {
            elmx_drain_until = elmx_clock() + ELMX_DRAIN_TIME;
            elmx_draining = 1;
            elmx_drain();
            elmx_cores_drain();
            return;
        }
        if (elmx_clock() < elmx_drain_until) return;
    } else if (elmx_draining) {
        elmx_drained = 1;
    }
    elmx_cancel(elmx_host.root);
}

/* The next thing the running fiber waits for ends when the program is to stop. */
static int64_t elmx_host_idle(int64_t unused) {
    (void)unused;
    elmx_host.now->idle = 1;
    return 0;
}

/* Counts a server that ends what it has begun (1), or one that has (-1). */
static int64_t elmx_host_serving(int64_t more) {
    elmx_servers += (int)more;
    return 0;
}

static int64_t elmx_host_stopping(int64_t unused) {
    (void)unused;
    return elmx_bool(elmx_draining);
}

static void elmx_on_signal(int signal_) {
    int saved = errno;
    int first = 0;
    if (!atomic_compare_exchange_strong(&elmx_signal, &first, signal_)) {
        signal(signal_, SIG_DFL);
        raise(signal_);
        return;
    }
    elmx_wake(elmx_signal_event);
    errno = saved;
}

static void elmx_poll(int timeout) {
    struct epoll_event events[256];
    int n = epoll_wait(elmx_host.epoll, events, 256, timeout);
    for (int i = 0; i < n; i++) {
        uint64_t handle = events[i].data.u64;
        uint32_t what = events[i].events;
        if (handle == UINT64_MAX) {
            uint64_t count;
            if (read(elmx_host.event, &count, sizeof count) < 0) {}
            elmx_jobs_done();
            elmx_cells_heard();
            elmx_cores_heard();
            continue;
        }
        if (handle >> 63) {
            elmx_child_ready((int64_t)(handle & INT64_MAX));
            continue;
        }
        int fd = elmx_fd((int64_t)handle);
        if (fd < 0) continue;
        elmx_file *file = elmx_file_of(fd);
        if (what & (EPOLLRDHUP | EPOLLHUP | EPOLLERR)) {
            file->gone = 1;
            if (file->hangup) {
                elmx_answer(file->hangup, 0, elmx_no_text());
                file->hangup = NULL;
            }
        }
        if (what & (EPOLLIN | EPOLLRDHUP | EPOLLHUP | EPOLLERR)) {
            file->readable = 1;
            elmx_fiber *f = file->reader;
            if (f && f->transfer) {
                if (f->waits == ELMX_READS) elmx_transfer_run(f);
            } else if (f) {
                elmx_files[fd].reader = NULL;
                elmx_try(f);
            }
        }
        if (what & (EPOLLOUT | EPOLLHUP | EPOLLERR)) {
            /* Accepting a connection may have moved the file table. */
            elmx_fiber *f = elmx_files[fd].writer;
            if (f && f->transfer) {
                if (f->waits == ELMX_WRITES) elmx_transfer_run(f);
            } else if (f) {
                elmx_files[fd].writer = NULL;
                elmx_try(f);
            }
        }
    }
}

/* What a thread waits with; 0 if the system refuses. */
static int elmx_loop_make(int *epoll, int *event) {
    *epoll = epoll_create1(EPOLL_CLOEXEC);
    *event = eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC);
    struct epoll_event e = {.events = EPOLLIN, .data.u64 = UINT64_MAX};
    if (*epoll >= 0 && *event >= 0 && epoll_ctl(*epoll, EPOLL_CTL_ADD, *event, &e) == 0) return 1;
    if (*epoll >= 0) close(*epoll);
    if (*event >= 0) close(*event);
    return 0;
}

static int elmx_cores_wanted(void);

/* Before the program's first step, which runs as its top-level values are made. */
static void elmx_host_init(void) {
    elmx_cores_wanted();
    elmx_host.base = __builtin_frame_address(0);
    if (!elmx_loop_make(&elmx_host.epoll, &elmx_host.event)) elmx_internal("epoll");
    elmx_signal_event = elmx_host.event;
    for (int fd = 0; fd < 3; fd++) {
        elmx_slot_of(fd)->use = 1;
        elmx_slot_of(fd)->blocks = (uint8_t)elmx_blocks(fd);
    }
    signal(SIGPIPE, SIG_IGN);
    struct sigaction action = {.sa_handler = elmx_on_signal, .sa_flags = SA_NODEFER | SA_ONSTACK};
    sigemptyset(&action.sa_mask);
    sigaction(SIGINT, &action, NULL);
    sigaction(SIGTERM, &action, NULL);
    elmx_host.root = elmx_fiber_new(NULL, ELMX_NO_STEP);
    elmx_host.now = elmx_host.root;
}

/* Runs the steps that are ready now. */
static void elmx_run_ready(void) {
    for (int64_t n = elmx_host.ready; n > 0 && elmx_host.first; n--) {
        elmx_interrupt();
        elmx_fiber *f = elmx_host.first;
        elmx_dequeue(f);
        if (f->transfer) elmx_transfer_run(f);
        else elmx_step(f);
    }
    elmx_interrupt();
}

/* Waits for something to happen, if nothing is ready, and says so to who waits for it. */
static void elmx_wait_more(void) {
    double left = -1;
    if (elmx_host.first) {
        left = 0;
    } else {
        if (elmx_nfiles <= 1 || !elmx_files[1].writer || !elmx_files[1].writer->transfer) elmx_flush();
        elmx_pool_rest();
        if (elmx_host.ntimers) {
            left = elmx_host.timers[0]->wakes - elmx_clock();
            left = left < 0 ? 0 : left > 1e9 ? 1e9 : ceil(left);
        }
    }
    if (elmx_draining && elmx_host.root && elmx_servers > 0) {
        double end = elmx_drain_until - elmx_clock();
        end = end < 0 ? 0 : ceil(end);
        if (left < 0 || end < left) left = end;
    }
    elmx_poll((int)left);
    if (elmx_host.ntimers) {
        double now = elmx_clock();
        while (elmx_host.ntimers && elmx_host.timers[0]->wakes <= now) {
            elmx_fiber *f = elmx_host.timers[0];
            int reads = f->waits == ELMX_READS;
            if (reads) {
                elmx_files[f->fd].reader = NULL;
                elmx_drop(f->text);
            }
            elmx_answer(f, reads ? -ETIMEDOUT : 0, elmx_no_text());
        }
    }
}

/* What this thread waited with, but its event: others may be about to wake it. */
static void elmx_loop_end(void) {
    elmx_children_end();
    close(elmx_host.epoll);
    free(elmx_files);
    free(elmx_host.timers);
    free(elmx_in.bytes);
}

/* Runs the program to its end, its first step done. */
static void elmx_host_run(void) {
    elmx_fiber *first = elmx_host.now;
    elmx_host.now = NULL;
    elmx_settle_step(first);
    while (elmx_host.root) {
        elmx_run_ready();
        if (elmx_host.root) elmx_wait_more();
    }
    elmx_children_end();
    elmx_flush();
#ifndef ELMX_CHECK /* It ends as any other, to be checked. */
    if (elmx_signal && !elmx_drained) {
        signal(elmx_signal, SIG_DFL);
        raise(elmx_signal);
    }
#else
    elmx_loop_end();
    close(elmx_host.event);
#endif
}

/* What the program was started with, and other calls answered at once. */

/* The arguments, the program's name left out; bytes that are not UTF-8 are replaced. */
static elmx_list elmx_host_arguments(int64_t unused) {
    (void)unused;
    if (elmx_argc < 2) return ELMX_NO_LIST;
    elmx_w list = elmx_list_block((size_t)elmx_argc - 1, 0, 1, 1);
    for (int i = 1; i < elmx_argc; i++) {
        elmx_w arg = elmx_str_mend(elmx_argv[i], (int64_t)strlen(elmx_argv[i]));
        list = elmx_list_add(list, &arg, 1, 1);
    }
    return elmx_list_end(list, ELMX_NO_LIST);
}

static elmx_w elmx_host_variable(elmx_w name) {
    char *c = elmx_c_string(name);
    const char *value = c ? getenv(c) : NULL;
    free(c);
    if (value == NULL) return ELMX_NOTHING_WORD;
    elmx_w just = elmx_con(ELMX_JUST, 1, 1);
    ELMX_F(just)[0] = elmx_str_mend(value, (int64_t)strlen(value));
    return just;
}

static elmx_w elmx_host_directory(int64_t unused) {
    (void)unused;
    char *path = getcwd(NULL, 0);
    elmx_w s = path ? elmx_str_mend(path, (int64_t)strlen(path)) : elmx_no_text();
    free(path);
    return s;
}

static int64_t elmx_host_now(int64_t unused) {
    (void)unused;
    elmx_turn();
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    return (int64_t)t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

/* A use of `value` that the C compiler cannot see through. */
static int64_t elmx_host_use(elmx_w value) {
    __asm__ volatile("" : : "r"(value) : "memory");
    return 0;
}

static double elmx_host_elapsed(int64_t unused) {
    (void)unused;
    elmx_turn();
    return elmx_clock();
}

/* `n` random bytes fit for secrets. */
static elmx_w elmx_host_random(int64_t n) {
    char *b;
    elmx_turn();
    if (n < 0) n = 0;
    elmx_w s = elmx_str_new(n, &b);
    for (int64_t at = 0; at < n;) {
        ssize_t k = getrandom(b + at, (size_t)(n - at), 0);
        if (k < 0 && errno != EINTR) elmx_internal("getrandom");
        if (k > 0) at += k;
    }
    return s;
}

/* A random Int, from a buffer the system fills. */
static int64_t elmx_host_random_int(int64_t unused) {
    (void)unused;
    elmx_turn();
    ELMX_OWN int64_t some[32];
    ELMX_OWN size_t left;
    if (left == 0) {
        while (getrandom(some, sizeof some, 0) != (ssize_t)sizeof some) {}
        left = 32;
    }
    return some[--left];
}

static elmx_w elmx_host_message(int64_t error) {
    const char *why = strerror((int)error);
    return elmx_str_of(why, (int64_t)strlen(why));
}

/* Bytes: a string's, whatever they are. */

static int64_t elmx_byte_at(elmx_w s, int64_t i) {
    return i < 0 || i >= elmx_str_len(s) ? -1 : (int64_t)(unsigned char)elmx_str_bytes(s)[i];
}

static elmx_w elmx_bytes_slice(elmx_w s, int64_t from, int64_t to) {
    int64_t n = elmx_str_len(s);
    if (from < 0) from = 0;
    if (to > n) to = n;
    return from >= to ? elmx_no_text() : elmx_str_piece(s, from, to);
}

/* Where `sub` first is in `s` at `from` or after, or -1. */
static int64_t elmx_bytes_find(elmx_w sub, elmx_w s, int64_t from) {
    int64_t n = elmx_str_len(s);
    if (from < 0) from = 0;
    if (from > n) return -1;
    const char *b = elmx_str_bytes(s);
    const char *at = memmem(b + from, (size_t)(n - from), elmx_str_bytes(sub), (size_t)elmx_str_len(sub));
    return at ? at - b : -1;
}

/* The length of the character at `b`, of `n` bytes; 0 if they are not UTF-8. */
static int64_t elmx_utf8_width(const unsigned char *b, int64_t n) {
    if (b[0] < 0x80) return 1;
    int64_t w = b[0] >= 0xC2 && b[0] <= 0xDF ? 2 : (b[0] & 0xF0) == 0xE0 ? 3 : b[0] >= 0xF0 && b[0] <= 0xF4 ? 4 : 0;
    if (w == 0 || w > n) return 0;
    for (int64_t i = 1; i < w; i++)
        if ((b[i] & 0xC0) != 0x80) return 0;
    if (b[0] == 0xE0 && b[1] < 0xA0) return 0;
    if (b[0] == 0xED && b[1] > 0x9F) return 0;
    if (b[0] == 0xF0 && b[1] < 0x90) return 0;
    if (b[0] == 0xF4 && b[1] > 0x8F) return 0;
    return w;
}

/* The bytes before the first that are not UTF-8. */
static int64_t elmx_utf8_valid(const char *b, int64_t n) {
    int64_t i = 0;
    while (i < n) {
        uint64_t w;
        if (i + 8 <= n && (memcpy(&w, b + i, 8), (w & UINT64_C(0x8080808080808080)) == 0)) {
            i += 8;
            continue;
        }
        int64_t k = elmx_utf8_width((const unsigned char *)b + i, n - i);
        if (k == 0) break;
        i += k;
    }
    return i;
}

static int64_t elmx_bytes_valid(elmx_w s) { return elmx_utf8_valid(elmx_str_bytes(s), elmx_str_len(s)); }

/* A copy of `n` bytes at `b` in which U+FFFD stands for each that is not part of UTF-8. */
static elmx_w elmx_str_mend(const char *b, int64_t n) {
    int64_t bad = 0;
    for (int64_t i = 0; (i += elmx_utf8_valid(b + i, n - i)) < n; i++) bad++;
    char *to;
    elmx_w s = elmx_str_new(n + 2 * bad, &to);
    for (int64_t i = 0;;) {
        int64_t k = elmx_utf8_valid(b + i, n - i);
        memcpy(to, b + i, (size_t)k);
        to += k;
        if ((i += k) == n) return s;
        memcpy(to, "\xEF\xBF\xBD", 3);
        to += 3;
        i++;
    }
}

static elmx_w elmx_bytes_mend(elmx_w s) {
    if (elmx_bytes_valid(s) == elmx_str_len(s)) {
        elmx_dup(s);
        return s;
    }
    return elmx_str_mend(elmx_str_bytes(s), elmx_str_len(s));
}

/* `bytes`, consumed, and one more. */
static elmx_w elmx_bytes_push(elmx_w s, int64_t byte) {
    char b[1] = {(char)byte};
    return elmx_str_append(s, elmx_str_of(b, 1));
}

static int64_t elmx_host_last_byte(elmx_w s, int64_t byte) {
    const char *b = elmx_str_bytes(s);
    const char *at = byte < 0 || byte > 255 ? NULL : memrchr(b, (int)byte, (size_t)elmx_str_len(s));
    return at ? at - b : -1;
}
