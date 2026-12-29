/* Interactive children belong to the loop that started them. The pool only
 * spawns. The loop reaps on pidfd readiness even if nobody is waiting yet.
 * Keep the status until the child is forgotten. */
#include <sys/syscall.h>

typedef struct nuni_child {
    struct nuni_child *next;
    nuni_fiber *waiter;
    int64_t number, streams[3];
    int pidfd, status;
    pid_t pid;
} nuni_child;

NUNI_OWN nuni_child *nuni_children;
static _Atomic int64_t nuni_child_number;
#define NUNI_CHILD_EVENT (UINT64_C(1) << 63)

static nuni_child *nuni_find_child(int64_t number) {
    for (nuni_child *c = nuni_children; c; c = c->next)
        if (c->number == number) return c;
    return NULL;
}

static void nuni_remove_child(nuni_child *c) {
    nuni_child **p = &nuni_children;
    while (*p != c) p = &(*p)->next;
    *p = c->next;
    free(c);
}

/* Only before delivery or when the loop ends. The pid belongs to us until waitpid. */
static void nuni_child_stop(nuni_child *c) {
    if (c->pid <= 0) return;
    kill(c->pid, SIGKILL);
    while (waitpid(c->pid, NULL, 0) < 0 && errno == EINTR) {}
    if (c->pidfd >= 0) close(c->pidfd);
}

static void nuni_children_end(void) {
    while (nuni_children) {
        nuni_child_stop(nuni_children);
        nuni_remove_child(nuni_children);
    }
}

static void nuni_child_cancel(nuni_fiber *f) {
    nuni_child *c = f->child;
    f->child = NULL;
    if (c->waiter) {
        nuni_fiber **at = &c->waiter;
        while (*at != f) at = &(*at)->next_waiter;
        *at = f->next_waiter;
        f->next_waiter = NULL;
    } else {
        /* Start succeeded but the callback never received its resources. */
        for (int i = 0; i < 3; i++) nuni_host_close(c->streams[i]);
        nuni_child_stop(c);
        nuni_remove_child(c);
    }
}

static void nuni_child_done(nuni_child *c) {
    while (c->waiter) {
        nuni_fiber *f = c->waiter;
        c->waiter = f->next_waiter;
        f->next_waiter = NULL;
        f->child = NULL;
        nuni_answer(f, c->status, nuni_no_text());
    }
}

static void nuni_child_ready(int64_t number) {
    nuni_child *c = nuni_find_child(number);
    if (!c || c->pidfd < 0) return;
    int status;
    pid_t got;
    do got = waitpid(c->pid, &status, WNOHANG); while (got < 0 && errno == EINTR);
    if (!got) return;
    c->status = got < 0 ? -errno : WIFSIGNALED(status) ? 256 + WTERMSIG(status) : WEXITSTATUS(status);
    close(c->pidfd);
    c->pidfd = -1;
    c->pid = 0;
    nuni_child_done(c);
}

static int64_t nuni_host_exited(int64_t number, nuni_w then) {
    nuni_child *c = nuni_find_child(number);
    if (!c) {
        nuni_answers(then, -ECHILD, nuni_no_text());
    } else {
        nuni_wait(NUNI_EXITS, then);
        nuni_host.now->next_waiter = c->waiter;
        c->waiter = nuni_host.now;
        c->waiter->child = c;
        if (c->pidfd < 0) nuni_child_done(c);
    }
    return 0;
}

/* Forgets a child that has ended: its number means nothing any more. */
static int64_t nuni_host_forget(int64_t number) {
    nuni_child *c = nuni_find_child(number);
    if (c && c->pidfd < 0 && !c->waiter) nuni_remove_child(c);
    return 0;
}

static int64_t nuni_host_signal(int64_t number, int64_t sig) {
    nuni_child *c = nuni_find_child(number);
    if (!c || c->pidfd < 0) return 0;
    if (sig < 0 || sig >= NSIG) return -EINVAL;
    if (syscall(SYS_pidfd_send_signal, c->pidfd, (int)sig, NULL, 0) < 0 && errno != ESRCH)
        return -errno;
    return 0;
}

/* This process goes on as another program. `args` and `more` have their texts one after the other,
 * each with a zero byte behind it; `more` are variables, `NAME=value`, that it gets besides ours or in
 * their place. Returns only if there is no such program. All our descriptors but the first three close
 * by themselves. */
static int64_t nuni_host_become(nuni_w path, nuni_w args, nuni_w more) {
    const char *from[2] = {nuni_str_bytes(args), nuni_str_bytes(more)};
    size_t len[2] = {(size_t)nuni_str_len(args), (size_t)nuni_str_len(more)}, count[2] = {0, 0}, old = 0;
    if (memchr(nuni_str_bytes(path), 0, (size_t)nuni_str_len(path))) return -EINVAL;
    for (int i = 0; i < 2; i++)
        for (size_t k = 0; k < len[i]; k++) count[i] += from[i][k] == 0;
    while (environ[old]) old++;
    char *name = nuni_need(strndup(nuni_str_bytes(path), (size_t)nuni_str_len(path)));
    char **argv = nuni_need(malloc((count[0] + 2) * sizeof *argv));
    char **envp = nuni_need(malloc((old + count[1] + 1) * sizeof *envp));
    argv[0] = name;
    const char *at = from[0];
    for (size_t i = 1; i <= count[0]; i++, at += strlen(at) + 1) argv[i] = (char *)at;
    argv[count[0] + 1] = NULL;
    size_t n = 0;
    at = from[1];
    for (size_t i = 0; i < count[1]; i++, at += strlen(at) + 1) envp[n++] = (char *)at;
    for (size_t i = 0; i < old; i++) {
        size_t until = strcspn(environ[i], "=") + 1, k = 0;
        while (k < count[1] && strncmp(envp[k], environ[i], until) != 0) k++;
        if (k == count[1]) envp[n++] = environ[i];
    }
    envp[n] = NULL;
    nuni_turn();
    nuni_leave();
    nuni_flush();
    sigset_t none, before;
    sigemptyset(&none);
    pthread_sigmask(SIG_SETMASK, &none, &before);
    void (*pipes)(int) = signal(SIGPIPE, SIG_DFL);
    execvpe(name, argv, envp);
    int error = errno;
    signal(SIGPIPE, pipes);
    pthread_sigmask(SIG_SETMASK, &before, NULL);
    nuni_stay();
    free(name), free(argv), free(envp);
    return -(int64_t)error;
}

static int64_t nuni_host_start(nuni_w path, nuni_w args, nuni_w then) {
    return nuni_host_job(NUNI_START, path, args, then);
}

/* On the pool. Only the parent's ends are nonblocking. */
static int64_t nuni_spawn_interactive(nuni_job *j) {
    nuni_child *c = nuni_need(calloc(1, sizeof *c));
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
    if (!error) error = nuni_spawn_program(j, child, &c->pid, -1);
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
        nuni_child_stop(c);
        free(c);
        return -error;
    }
    j->child = c;
    return 0;
}

/* Back on the owner loop. Turn raw descriptors into generation-checked handles. */
static void nuni_child_give(nuni_job *j) {
    nuni_child *c = j->child;
    c->number = atomic_fetch_add(&nuni_child_number, 1) + 1;
    struct epoll_event e = {.events = EPOLLIN, .data.u64 = NUNI_CHILD_EVENT | (uint64_t)c->number};
    int64_t error = epoll_ctl(nuni_host.epoll, EPOLL_CTL_ADD, c->pidfd, &e) ? -errno : 0;
    for (int i = 0; i < 3; i++) {
        c->streams[i] = nuni_file_open((int)c->streams[i], 0);
        if (c->streams[i] < 0) error = c->streams[i];
    }
    if (error) {
        for (int i = 0; i < 3; i++) nuni_host_close(c->streams[i]);
        nuni_child_stop(c);
        free(c);
        j->code = error;
        return;
    }
    c->next = nuni_children;
    nuni_children = c;
    j->fiber->child = c;
    j->code = c->number;
    char text[64];
    int n = snprintf(text, sizeof text, "%lld %lld %lld", (long long)c->streams[0],
                     (long long)c->streams[1], (long long)c->streams[2]);
    nuni_job_add(j, text, (size_t)n);
}
