/* Runs a program in a terminal of 91 columns and 33 rows, as a person at one would. Writes what the terminal shows, and
 * whether it shows what is typed while the program waits and after its end.
 * Usage: terminal TYPED PROGRAM [ARGUMENT...]. */
#define _GNU_SOURCE
#include <poll.h>
#include <pty.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <termios.h>
#include <unistd.h>
#include <utmp.h>

static const char *echoes(int fd) {
    struct termios t;
    tcgetattr(fd, &t);
    return t.c_lflag & ECHO ? "shown" : "hidden";
}

int main(int argc, char **argv) {
    struct winsize size = {.ws_col = 91, .ws_row = 33};
    int far, near;
    if (argc < 3 || openpty(&far, &near, NULL, NULL, &size) != 0) return 2;
    pid_t child = fork();
    if (child == 0) {
        login_tty(near);
        execv(argv[2], argv + 2);
        _exit(127);
    }
    char all[4096], *asked = NULL;
    size_t n = 0;
    int typed = 0, status;
    /* This side holds the terminal open, so its end is not told: the program's is. */
    for (int over = 0; !over;) {
        over = waitpid(child, &status, WNOHANG) == child;
        struct pollfd p = {far, POLLIN, 0};
        while (poll(&p, 1, 20) > 0 && n + 1 < sizeof all) {
            ssize_t k = read(far, all + n, sizeof all - 1 - n);
            if (k <= 0) break;
            n += (size_t)k;
        }
        all[n] = 0;
        if (!typed && (asked = strstr(all, "Password: "))) {
            /* Once it waits: the attribute may come after the text. */
            for (int i = 0; i < 100 && strcmp(echoes(near), "shown") == 0; i++) usleep(10000);
            printf("typing is %s\n", echoes(near));
            if (write(far, argv[1], strlen(argv[1])) < 0) return 2;
            typed = 1;
        }
    }
    printf("%s", all);
    printf("then it is %s\n", echoes(near));
    if (WIFSIGNALED(status)) printf("signal %d\n", WTERMSIG(status));
    else printf("exit %d\n", WEXITSTATUS(status));
    return 0;
}
