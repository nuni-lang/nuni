/* The terminal: who reads its keys, the line below all that is printed, and how it is given back.
 *
 * It is shared by all threads, by what is printed and by the shell that waits for the program's end. So whatever is changed is given back however the
 * program ends, but for SIGKILL: `nuni_leave` may be called by a signal handler and in any state. */
#include <poll.h>
#include <sys/ioctl.h>
#include <termios.h>

/* Who has its settings changed: nobody, `Console.readSecret` or `Console.withKeys`. */
enum { NUNI_NOBODY, NUNI_SECRET, NUNI_KEYS };

static struct {
    struct termios before, changed;
    int fd;
    atomic_int owner;
    /* Whether they are changed now. They are not while the program is stopped or in the background. */
    atomic_int applied;
    struct sigaction stop, go_on;
} nuni_tty;

/* The line at the bottom, whose owner is a number that no other one gets. `lock` also keeps what threads write to standard error apart. */
static struct {
    pthread_mutex_t lock;
    atomic_llong owner;
    int64_t last;
    size_t len;
    atomic_int shown;
    atomic_int open;
    int away;
    char text[4096];
} nuni_status = {.lock = PTHREAD_MUTEX_INITIALIZER};

/* The program ends: nobody waits for a lock any more, and no line comes back. */
static atomic_int nuni_leaving;

static int nuni_in_front(int fd) { return tcgetpgrp(fd) == getpgrp(); }

/* Gives the settings back as they were. What was typed for a secret and not read is thrown away, so that no shell gets it. */
static void nuni_tty_give(void) {
    if (atomic_exchange(&nuni_tty.applied, 0))
        tcsetattr(nuni_tty.fd, nuni_tty.owner == NUNI_SECRET ? TCSAFLUSH : TCSANOW, &nuni_tty.before);
}

/* Changes them. In the background the system would stop the program for that; it is done once it is in front again. */
static int nuni_tty_take(void) {
    if (nuni_tty.owner == NUNI_KEYS && !nuni_in_front(nuni_tty.fd)) return 0;
    nuni_tty.applied = 1;
    if (tcsetattr(nuni_tty.fd, nuni_tty.owner == NUNI_SECRET ? TCSAFLUSH : TCSANOW, &nuni_tty.changed) == 0) return 1;
    nuni_tty.applied = 0;
    return 0;
}

/* Writes all of it, and waits if there is no room. Returns 0, or why not. */
static int nuni_write_all(int fd, struct iovec *part, int count) {
    while (count > 0) {
        ssize_t k = writev(fd, part, count);
        if (k < 0 && errno == EINTR) continue;
        if (k < 0 && errno == EAGAIN) {
            struct pollfd p = {.fd = fd, .events = POLLOUT};
            poll(&p, 1, -1);
            continue;
        }
        if (k < 0) return errno;
        for (; count > 0 && (size_t)k >= part->iov_len; count--) k -= (ssize_t)(part++)->iov_len;
        if (count == 0) return 0;
        part->iov_base = (char *)part->iov_base + k;
        part->iov_len -= (size_t)k;
    }
    return 0;
}

static void nuni_status_hide(void) {
    if (atomic_exchange(&nuni_status.shown, 0)) nuni_write(2, "\r\033[K", 4);
}

/* Shows it, unless a line that is not ended or a question is in its place. The terminal cuts what is too long, as it is told not to go on below. */
static void nuni_status_show(void) {
    if (!nuni_status.owner || nuni_status.len == 0 || nuni_status.away || nuni_status.open || nuni_leaving) return;
    struct iovec line[] = {{"\r\033[K\033[?7l", 9}, {nuni_status.text, nuni_status.len}, {"\033[0m\033[?7h", 9}};
    nuni_status.shown = 1;
    nuni_write_all(2, line, 3);
}

/* Writes parts to the terminal, or whatever standard error (2) or output (1) is, with nothing of others between and the status below. */
static int nuni_write_above(int fd, struct iovec *part, int count) {
    int locks = !nuni_leaving, last = -1;
    for (int i = 0; i < count; i++)
        if (part[i].iov_len > 0) last = ((const char *)part[i].iov_base)[part[i].iov_len - 1];
    if (last < 0) return 0;
    if (locks) {
        pthread_mutex_lock(&nuni_status.lock);
        nuni_status_hide();
    }
    int error = nuni_write_all(fd, part, count);
    if (locks) {
        nuni_status.open = last != '\n';
        nuni_status_show();
        pthread_mutex_unlock(&nuni_status.lock);
    }
    return error;
}

static void nuni_write_line(int fd, struct iovec *part, int count) { nuni_write_above(fd, part, count); }

/* Gives the terminal back, as the program ends or becomes another one. */
static void nuni_leave(void) {
    nuni_leaving = 1;
    nuni_tty_give();
    nuni_status_hide();
}

/* It did not become another one. */
static void nuni_stay(void) {
    nuni_leaving = 0;
    if (nuni_tty.owner != NUNI_NOBODY) nuni_tty_take();
    pthread_mutex_lock(&nuni_status.lock);
    nuni_status_show();
    pthread_mutex_unlock(&nuni_status.lock);
}

/* `Console.readSecret`: hides what is typed (1), but for the end of the line, or shows it again (0). Returns 1 if it has to be shown again, 0 if standard
 * input is no terminal, and -1 if others read from it. */
static int64_t nuni_host_hide(int64_t hides) {
    int nobody = NUNI_NOBODY;
    if (!hides) {
        nuni_tty_give();
        nuni_tty.owner = NUNI_NOBODY;
        return 0;
    }
    struct termios before;
    if (tcgetattr(0, &before) != 0) return 0;
    if (!atomic_compare_exchange_strong(&nuni_tty.owner, &nobody, NUNI_SECRET)) return -1;
    nuni_tty.fd = 0;
    nuni_tty.before = nuni_tty.changed = before;
    nuni_tty.changed.c_lflag &= ~(tcflag_t)ECHO;
    nuni_tty.changed.c_lflag |= ECHONL;
    nuni_tty_take();
    return 1;
}

/* Ctrl-Z: the shell gets the terminal as it was. */
static void nuni_on_stop(int signal_) {
    int saved = errno;
    nuni_tty_give();
    nuni_status_hide();
    struct sigaction own;
    sigaction(SIGTSTP, &(struct sigaction){.sa_handler = SIG_DFL}, &own);
    raise(signal_);
    /* Here it goes on. */
    sigaction(SIGTSTP, &own, NULL);
    errno = saved;
}

static void nuni_on_go_on(int signal_) {
    (void)signal_;
    int saved = errno;
    if (nuni_tty.owner == NUNI_KEYS && !nuni_leaving) nuni_tty_take();
    errno = saved;
}

static int64_t nuni_str_len(nuni_w s);
static inline const char *nuni_str_bytes(nuni_w s);
static int64_t nuni_file_open(int fd, int asks);
static int64_t nuni_host_close(int64_t handle);

/* `Console.withKeys`: a descriptor for the keys of the terminal, or below 0 why there is none (0); or gives such a one back. */
static int64_t nuni_host_keys(int64_t handle) {
    if (handle) {
        sigaction(SIGTSTP, &nuni_tty.stop, NULL);
        sigaction(SIGCONT, &nuni_tty.go_on, NULL);
        nuni_tty_give();
        nuni_tty.owner = NUNI_NOBODY;
        nuni_host_close(handle);
        pthread_mutex_lock(&nuni_status.lock);
        nuni_status.away = 0;
        nuni_status_show();
        pthread_mutex_unlock(&nuni_status.lock);
        return 0;
    }
    int nobody = NUNI_NOBODY;
    int fd = open("/dev/tty", O_RDWR | O_NOCTTY | O_CLOEXEC | O_NONBLOCK);
    if (fd < 0) return errno == EMFILE || errno == ENFILE ? -(int64_t)errno : -ENOTTY;
    struct termios before;
    if (!nuni_in_front(fd) || tcgetattr(fd, &before) != 0) {
        close(fd);
        return -ENOTTY;
    }
    if (!atomic_compare_exchange_strong(&nuni_tty.owner, &nobody, NUNI_KEYS)) {
        close(fd);
        return -EBUSY;
    }
    int64_t file = nuni_file_open(fd, 0);
    if (file < 0) {
        nuni_tty.owner = NUNI_NOBODY;
        return file;
    }
    nuni_tty.fd = (int)(file & 0x7FFFFFFF);
    nuni_tty.before = nuni_tty.changed = before;
    /* Each key at once and as it is, Enter as `\r`; but Ctrl-C, Ctrl-\ and Ctrl-Z do what they always do. */
    nuni_tty.changed.c_lflag &= ~(tcflag_t)(ICANON | ECHO | IEXTEN);
    nuni_tty.changed.c_iflag &= ~(tcflag_t)(ICRNL | INLCR | IGNCR | IXON | ISTRIP);
    nuni_tty.changed.c_cc[VMIN] = 1;
    nuni_tty.changed.c_cc[VTIME] = 0;
    pthread_mutex_lock(&nuni_status.lock);
    nuni_status_hide();
    nuni_status.away = 1;
    pthread_mutex_unlock(&nuni_status.lock);
    struct sigaction action = {.sa_handler = nuni_on_go_on, .sa_flags = SA_RESTART | SA_ONSTACK};
    sigemptyset(&action.sa_mask);
    sigaction(SIGCONT, &action, &nuni_tty.go_on);
    sigaction(SIGTSTP, NULL, &nuni_tty.stop);
    action.sa_handler = nuni_on_stop;
    action.sa_flags |= SA_NODEFER;
    /* Who started the program may want it not to be stopped. */
    if (nuni_tty.stop.sa_handler != SIG_IGN) sigaction(SIGTSTP, &action, NULL);
    nuni_tty_take();
    return file;
}

/* How much of the text at `at` is a command for colors and the like, as `\e[1;31m`: 0 if it is none. */
static size_t nuni_style(const char *at, size_t left) {
    if (left < 3 || at[0] != '\033' || at[1] != '[') return 0;
    size_t n = 2;
    while (n < left && ((at[n] >= '0' && at[n] <= '9') || at[n] == ';')) n++;
    return n < left && at[n] == 'm' ? n + 1 : 0;
}

/* Keeps a line, without what would move the cursor. */
static void nuni_status_set(const char *b, size_t n) {
    size_t to = 0;
    for (size_t i = 0, k; i < n && to < sizeof nuni_status.text; i += k) {
        unsigned char c = (unsigned char)b[i];
        int hidden = c == 0xC2 && i + 1 < n && (unsigned char)b[i + 1] < 0xA0;
        k = c == '\033' ? nuni_style(b + i, n - i) : hidden ? 2 : c < 0x80 ? 1 : c < 0xE0 ? 2 : c < 0xF0 ? 3 : 4;
        int bad = hidden || k == 0 || (k == 1 && (c < ' ' || c == 0x7F));
        if (k == 0) k = 1;
        if (to + (bad ? 1 : k) > sizeof nuni_status.text) break;
        if (bad) nuni_status.text[to++] = '?';
        else memcpy(nuni_status.text + to, b + i, k), to += k;
    }
    nuni_status.len = to;
}

/* `Console.withStatusLine`: a number for one who wants it (0), 0 if there is no place for it or another has it; the line of that number; or its end (the
 * number below 0). One whose time is over changes nothing. */
static int64_t nuni_host_status(int64_t who, nuni_w text) {
    int64_t got = 0;
    if (who == 0) {
        struct winsize size;
        const char *kind = getenv("TERM");
        if (ioctl(2, TIOCGWINSZ, &size) != 0 || size.ws_col == 0 || !nuni_in_front(2) || !kind || !*kind || strcmp(kind, "dumb") == 0) return 0;
    }
    pthread_mutex_lock(&nuni_status.lock);
    if (who == 0) {
        if (!nuni_status.owner) {
            nuni_status.owner = got = ++nuni_status.last;
            nuni_status.len = 0;
        }
    } else if (who == nuni_status.owner) {
        nuni_status_set(nuni_str_bytes(text), (size_t)nuni_str_len(text));
        if (nuni_status.len == 0) nuni_status_hide();
        nuni_status_show();
    } else if (-who == nuni_status.owner) {
        nuni_status_hide();
        nuni_status.owner = 0;
    }
    pthread_mutex_unlock(&nuni_status.lock);
    return got;
}

/* The columns of the terminal at standard output, or at error (2), times 65,536, and its rows; 0 if it is none. */
static int64_t nuni_host_terminal(int64_t fd) {
    struct winsize size;
    if (ioctl(fd == 2 ? 2 : 1, TIOCGWINSZ, &size) != 0 || size.ws_col == 0 || size.ws_row == 0) return 0;
    return (int64_t)size.ws_col << 16 | size.ws_row;
}
