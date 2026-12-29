/* Runs a program at a terminal of 20 columns, in a session of its own, and does there what a person would. Writes all that the terminal gets, with what cannot be
 * seen as `\x1b`, and how the terminal is set when it is asked.
 * Usage: keys PROGRAM HOW [FOR DO]...: once the terminal got FOR, DO is typed, or is one of `@term` and `@hup` (signals), `@stop` (Ctrl-Z; how the terminal is then, and on it
 * goes) and `@how`. If HOW is `background`, the program is in the background of the shell, and if it is `aside`, its standard output is no terminal. With NUNI_ALONE no
 * shell waits for the program, as in a window of its own. */
#define _GNU_SOURCE
#include <poll.h>
#include <pty.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <termios.h>
#include <unistd.h>
#include <utmp.h>

static int far, near;
static char all[1 << 18];
static size_t len;

static const char *how(void) {
    struct termios t;
    if (tcgetattr(near, &t) != 0) return "gone";
    return !(t.c_lflag & ICANON) ? "keys" : t.c_lflag & ECHO ? "lines" : "secret";
}

static void show(const char *b, size_t n) {
    for (size_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)b[i];
        if (c == '\n') printf("\n");
        else if (c >= ' ' && c < 127) putchar(c);
        else printf("\\x%02x", c);
    }
}

/* Reads what is there for up to `ms`, and less if `wanted` comes. */
static void hear(const char *wanted, size_t from, int ms) {
    for (; ms > 0; ms -= 10) {
        struct pollfd p = {far, POLLIN, 0};
        while (poll(&p, 1, 0) > 0 && len + 1 < sizeof all) {
            ssize_t k = read(far, all + len, sizeof all - 1 - len);
            if (k <= 0) break;
            len += (size_t)k;
        }
        all[len] = 0;
        if (wanted && strstr(all + from, wanted)) return;
        usleep(10000);
    }
}

int main(int argc, char **argv) {
    struct winsize size = {.ws_col = 20, .ws_row = 10};
    if (argc < 3 || openpty(&far, &near, NULL, NULL, &size) != 0) return 2;
    int turn[2], status;
    if (pipe(turn) != 0) return 2;
    /* The session is led by one that is not the program, as a shell does: only then can that be stopped. */
    pid_t shell = fork();
    if (shell == 0) {
        /* 1 is what keeps the system from writing a core, wherever it goes. */
        setrlimit(RLIMIT_CORE, &(struct rlimit){1, 1});
        login_tty(near);
        signal(SIGTTOU, SIG_IGN);
        int alone = getenv("NUNI_ALONE") != NULL;
        pid_t own = alone ? getpid() : fork();
        if (alone && write(turn[1], &own, sizeof own) < 0) _exit(1);
        if (alone || own == 0) {
            if (!alone) setpgid(0, 0);
            if (strcmp(argv[2], "background") != 0) tcsetpgrp(0, getpid());
            signal(SIGTTOU, SIG_DFL);
            if (strcmp(argv[2], "aside") == 0 && !freopen("/dev/null", "w", stdout)) _exit(126);
            setenv("TERM", "xterm", 1);
            execl(argv[1], argv[1], argv[2], (char *)NULL);
            _exit(127);
        }
        if (write(turn[1], &own, sizeof own) < 0) _exit(1);
        waitpid(own, &status, 0);
        if (WIFSIGNALED(status)) _exit(100 + WTERMSIG(status));
        _exit(WEXITSTATUS(status));
    }
    pid_t own;
    if (read(turn[0], &own, sizeof own) != sizeof own) return 2;
    size_t from = 0;
    for (int i = 3; i + 1 < argc; i += 2) {
        const char *act = argv[i + 1];
        hear(argv[i], from, 3000);
        char *at = strstr(all + from, argv[i]);
        if (!at) printf("[never got %s]\n", argv[i]);
        else from = (size_t)(at - all) + strlen(argv[i]);
        /* Its settings may come a moment after what it wrote. */
        usleep(30000);
        if (strcmp(act, "@how") == 0) printf("[%s]\n", how());
        else if (strcmp(act, "@term") == 0) kill(own, SIGTERM);
        else if (strcmp(act, "@hup") == 0) kill(own, SIGHUP);
        else if (strcmp(act, "@stop") == 0) {
            printf("[%s, ", how());
            fflush(stdout);
            if (write(far, "\x1a", 1) < 0) return 2;
            usleep(100000);
            char path[64], state = '?';
            snprintf(path, sizeof path, "/proc/%d/stat", own);
            FILE *f = fopen(path, "r");
            if (f) {
                if (fscanf(f, "%*d (%*[^)]) %c", &state) != 1) state = '?';
                fclose(f);
            }
            printf("stopped %c: %s, ", state, how());
            kill(own, SIGCONT);
            usleep(100000);
            printf("on: %s]\n", how());
        } else if (write(far, act, strlen(act)) < 0) return 2;
    }
    int ended = 0;
    for (int i = 0; i < 500 && !(ended = waitpid(shell, &status, WNOHANG) == shell); i++) hear(NULL, 0, 10);
    if (!ended) {
        kill(own, SIGKILL);
        waitpid(shell, &status, 0);
        printf("[it did not end]\n");
    }
    hear(NULL, 0, 30);
    show(all, len);
    printf("[%s, exit %d]\n", how(), WIFEXITED(status) ? WEXITSTATUS(status) : -1);
    return 0;
}
