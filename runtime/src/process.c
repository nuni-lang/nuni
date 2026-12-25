/* Interactive children belong to the loop that started them. The pool only
 * spawns. The loop reaps on pidfd readiness even if nobody is waiting yet.
 * Keep the status until the child is forgotten. */
#include <sys/syscall.h>

typedef struct elmx_child {
    struct elmx_child *next;
    elmx_fiber *waiter;
    int64_t number, streams[3];
    int pidfd, status;
    pid_t pid;
} elmx_child;

ELMX_OWN elmx_child *elmx_children;
static _Atomic int64_t elmx_child_number;
#define ELMX_CHILD_EVENT (UINT64_C(1) << 63)

static elmx_child *elmx_find_child(int64_t number) {
    for (elmx_child *c = elmx_children; c; c = c->next)
        if (c->number == number) return c;
    return NULL;
}

static void elmx_remove_child(elmx_child *c) {
    elmx_child **p = &elmx_children;
    while (*p != c) p = &(*p)->next;
    *p = c->next;
    free(c);
}

/* Only before delivery or when the loop ends. The pid belongs to us until waitpid. */
static void elmx_child_stop(elmx_child *c) {
    if (c->pid <= 0) return;
    kill(c->pid, SIGKILL);
    while (waitpid(c->pid, NULL, 0) < 0 && errno == EINTR) {}
    if (c->pidfd >= 0) close(c->pidfd);
}

static void elmx_children_end(void) {
    while (elmx_children) {
        elmx_child_stop(elmx_children);
        elmx_remove_child(elmx_children);
    }
}

static void elmx_child_cancel(elmx_fiber *f) {
    elmx_child *c = f->child;
    f->child = NULL;
    if (c->waiter) {
        elmx_fiber **at = &c->waiter;
        while (*at != f) at = &(*at)->next_waiter;
        *at = f->next_waiter;
        f->next_waiter = NULL;
    } else {
        /* Start succeeded but the callback never received its resources. */
        for (int i = 0; i < 3; i++) elmx_host_close(c->streams[i]);
        elmx_child_stop(c);
        elmx_remove_child(c);
    }
}

static void elmx_child_done(elmx_child *c) {
    while (c->waiter) {
        elmx_fiber *f = c->waiter;
        c->waiter = f->next_waiter;
        f->next_waiter = NULL;
        f->child = NULL;
        elmx_answer(f, c->status, elmx_no_text());
    }
}

static void elmx_child_ready(int64_t number) {
    elmx_child *c = elmx_find_child(number);
    if (!c || c->pidfd < 0) return;
    int status;
    pid_t got;
    do got = waitpid(c->pid, &status, WNOHANG); while (got < 0 && errno == EINTR);
    if (!got) return;
    c->status = got < 0 ? -errno : WIFSIGNALED(status) ? 128 + WTERMSIG(status) : WEXITSTATUS(status);
    close(c->pidfd);
    c->pidfd = -1;
    c->pid = 0;
    elmx_child_done(c);
}

static int64_t elmx_host_exited(int64_t number, elmx_w then) {
    elmx_child *c = elmx_find_child(number);
    if (!c) {
        elmx_answers(then, -ECHILD, elmx_no_text());
    } else {
        elmx_wait(ELMX_EXITS, then);
        elmx_host.now->next_waiter = c->waiter;
        c->waiter = elmx_host.now;
        c->waiter->child = c;
        if (c->pidfd < 0) elmx_child_done(c);
    }
    return 0;
}

/* Forgets a child that has ended: its number means nothing any more. */
static int64_t elmx_host_forget(int64_t number) {
    elmx_child *c = elmx_find_child(number);
    if (c && c->pidfd < 0 && !c->waiter) elmx_remove_child(c);
    return 0;
}

static int64_t elmx_host_signal(int64_t number, int64_t sig) {
    elmx_child *c = elmx_find_child(number);
    if (!c || c->pidfd < 0) return 0;
    if (sig < 0 || sig >= NSIG) return -EINVAL;
    if (syscall(SYS_pidfd_send_signal, c->pidfd, (int)sig, NULL, 0) < 0 && errno != ESRCH)
        return -errno;
    return 0;
}

static int64_t elmx_host_start(elmx_w path, elmx_w args, elmx_w then) {
    return elmx_host_job(ELMX_START, path, args, then);
}

/* On the pool. Only the parent's ends are nonblocking. */
static int64_t elmx_spawn_interactive(elmx_job *j) {
    elmx_child *c = elmx_need(calloc(1, sizeof *c));
    int parent[3] = {-1, -1, -1}, child[3] = {-1, -1, -1};
    int error = 0;
    c->pidfd = -1;
    for (int i = 0; i < 3; i++) {
        int p[2];
        if (pipe2(p, O_CLOEXEC)) {
            error = errno;
            break;
        }
        parent[i] = p[i == 0];
        child[i] = p[i != 0];
        if (fcntl(parent[i], F_SETFL, O_NONBLOCK) < 0) {
            error = errno;
            break;
        }
    }
    if (!error) error = elmx_spawn_program(j, child, &c->pid, -1);
    if (!error) {
        c->pidfd = (int)syscall(SYS_pidfd_open, c->pid, 0);
        if (c->pidfd < 0) error = errno;
    }
    for (int i = 0; i < 3; i++) {
        if (child[i] >= 0) close(child[i]);
        if (error && parent[i] >= 0) close(parent[i]);
        c->streams[i] = parent[i];
    }
    if (error) {
        elmx_child_stop(c);
        free(c);
        return -error;
    }
    j->child = c;
    return 0;
}

/* Back on the owner loop. Turn raw descriptors into generation-checked handles. */
static void elmx_child_give(elmx_job *j) {
    elmx_child *c = j->child;
    c->number = atomic_fetch_add(&elmx_child_number, 1) + 1;
    struct epoll_event e = {.events = EPOLLIN, .data.u64 = ELMX_CHILD_EVENT | (uint64_t)c->number};
    int64_t error = epoll_ctl(elmx_host.epoll, EPOLL_CTL_ADD, c->pidfd, &e) ? -errno : 0;
    for (int i = 0; i < 3; i++) {
        c->streams[i] = elmx_file_open((int)c->streams[i], 0);
        if (c->streams[i] < 0) error = c->streams[i];
    }
    if (error) {
        for (int i = 0; i < 3; i++) elmx_host_close(c->streams[i]);
        elmx_child_stop(c);
        free(c);
        j->code = error;
        return;
    }
    c->next = elmx_children;
    elmx_children = c;
    j->fiber->child = c;
    j->code = c->number;
    char text[64];
    int n = snprintf(text, sizeof text, "%lld %lld %lld", (long long)c->streams[0],
                     (long long)c->streams[1], (long long)c->streams[2]);
    elmx_job_add(j, text, (size_t)n);
}
