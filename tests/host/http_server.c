/* The server `Client.nuni` talks to, for `crates/nuni_suite/tests/host.rs`: says its port in a line, and serves until
 * its standard input ends. The path says what to do, much of it wrong. */

#include <arpa/inet.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <unistd.h>

static int listener, port;
static _Atomic int connections;

typedef struct {
    int fd, number, requests, trapped;
    char in[1 << 16];
    size_t at, len;
} conn;

static int byte(conn *c) {
    if (c->at == c->len) {
        ssize_t n = read(c->fd, c->in, sizeof c->in);
        if (n <= 0) return -1;
        c->at = 0;
        c->len = (size_t)n;
    }
    return (unsigned char)c->in[c->at++];
}

static int line(conn *c, char *to, int max) {
    int n = 0, b;
    while ((b = byte(c)) >= 0 && b != '\n')
        if (b != '\r' && n < max - 1) to[n++] = (char)b;
    to[n] = 0;
    return b < 0 ? -1 : n;
}

static void put(conn *c, const char *bytes, size_t n) {
    while (n > 0) {
        ssize_t some = write(c->fd, bytes, n);
        if (some <= 0) return;
        bytes += some;
        n -= (size_t)some;
    }
}

static void say(conn *c, const char *format, ...) {
    char text[70000];
    va_list args;
    va_start(args, format);
    int n = vsnprintf(text, sizeof text, format, args);
    va_end(args);
    put(c, text, (size_t)n);
}

static void whole(conn *c, const char *status, const char *body) {
    say(c, "HTTP/1.1 %s\r\nContent-Length: %zu\r\n\r\n%s", status, strlen(body), body);
}

static void many(conn *c, long n) {
    char some[4096];
    memset(some, 'x', sizeof some);
    for (; n > 0; n -= (long)sizeof some) put(c, some, n < (long)sizeof some ? (size_t)n : sizeof some);
}

/* Until the other side ends. */
static void hang(conn *c) {
    while (byte(c) >= 0) {}
}

/* Answers one request; whether another may come. */
static int answer(conn *c) {
    static _Thread_local char seen[60000];
    char first[4000], header[4000], method[20], path[3000];
    if (line(c, first, sizeof first) < 0) return 0;
    if (sscanf(first, "%19s %2999s", method, path) != 2) return 0;
    int is_get = strcmp(method, "GET") == 0;
    size_t n = (size_t)snprintf(seen, sizeof seen, "%s\n", first);
    long length = 0;
    int chunked = 0;
    while (line(c, header, sizeof header) > 0) {
        n += (size_t)snprintf(seen + n, sizeof seen - n - 4100, "%s\n", header);
        if (strncasecmp(header, "content-length:", 15) == 0) length = atol(header + 15);
        if (strncasecmp(header, "transfer-encoding:", 18) == 0) chunked = 1;
    }
    c->requests++;
    if (strcmp(path, "/early") == 0) {
        say(c, "HTTP/1.1 413 Too Large\r\nContent-Length: 3\r\n\r\nno\n");
        shutdown(c->fd, SHUT_WR);
        hang(c);
        return 0;
    }
    if (c->trapped) return 0;
    /* How much came, and its start. */
    long total = 0;
    char start[41] = "";
    for (;;) {
        if (chunked) {
            if (line(c, header, sizeof header) < 0) return 0;
            length = strtol(header, NULL, 16);
        }
        for (long i = 0; i < length; i++) {
            int b = byte(c);
            if (b < 0) return 0;
            if (total < 40) start[total] = (char)b;
            total++;
        }
        if (!chunked) break;
        line(c, header, sizeof header);
        if (length == 0) break;
    }
    long number = atol(path + strcspn(path, "0123456789"));
    if (strncmp(path, "/echo", 5) == 0) {
        snprintf(seen + n, sizeof seen - n, "%ld bytes: %.40s", total, start);
        whole(c, "200 OK", seen);
    } else if (strcmp(path, "/which") == 0) {
        snprintf(seen, sizeof seen, "%d.%d", c->number, c->requests);
        whole(c, "200 OK", seen);
    } else if (strcmp(path, "/chunks") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: Chunked\r\n\r\n4;a=b\r\nWiki\r\nA\r\npedia in c\r\n");
        usleep(20000);
        say(c, "6\r\nhu");
        usleep(20000);
        say(c, "nks\n\r\n0\r\nTrailer: yes\r\n\r\n");
    } else if (strcmp(path, "/once") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nhi");
        return 0;
    } else if (strcmp(path, "/old") == 0) {
        say(c, "HTTP/1.0 200 OK\r\n\r\nuntil it ends");
        return 0;
    } else if (strcmp(path, "/short") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n0123456789");
        return 0;
    } else if (strcmp(path, "/shortchunk") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nA\r\n01234");
        return 0;
    } else if (strcmp(path, "/badchunk") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n01234\r\n");
    } else if (strcmp(path, "/garbage") == 0) {
        say(c, "hello there\r\n\r\n");
    } else if (strcmp(path, "/lengths") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Length: 3\r\n\r\nabc");
    } else if (strcmp(path, "/minus") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nContent-Length: -2\r\n\r\nabc");
    } else if (strcmp(path, "/head") == 0) {
        for (int i = 0; i < 10000; i++) say(c, i == 0 ? "HTTP/1.1 200 OK\r\n" : "Header-%d: some value to fill it\r\n", i);
        say(c, "\r\n");
    } else if (strcmp(path, "/nothing") == 0) {
        return 0;
    } else if (strcmp(path, "/trap") == 0) {
        whole(c, "200 OK", "come again");
        c->trapped = 1;
    } else if (strcmp(path, "/more") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhiHTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nevil");
    } else if (strcmp(path, "/close") == 0) {
        whole(c, "200 OK", "bye");
        return 0;
    } else if (strncmp(path, "/to/", 4) == 0) {
        say(c, "HTTP/1.1 %ld Go\r\nLocation: ../echo?from=%ld\r\nContent-Length: 5\r\n\r\nthere", number, number);
    } else if (strcmp(path, "/away") == 0) {
        say(c, "HTTP/1.1 302 Go\r\nLocation: http://localhost:%d/echo\r\nContent-Length: 0\r\n\r\n", port);
    } else if (strcmp(path, "/file") == 0) {
        say(c, "HTTP/1.1 302 Go\r\nLocation: file:///etc/passwd\r\nContent-Length: 0\r\n\r\n");
    } else if (strcmp(path, "/loop") == 0) {
        say(c, "HTTP/1.1 302 Go\r\nLocation: /loop\r\nContent-Length: 0\r\n\r\n");
    } else if (strcmp(path, "/hang") == 0) {
        hang(c);
    } else if (strcmp(path, "/stall") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nhalf ");
        hang(c);
    } else if (strcmp(path, "/slow") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n");
        for (int i = 0; i < 8; i++) {
            usleep(60000);
            say(c, "%d", i);
        }
    } else if (strncmp(path, "/big/", 5) == 0) {
        say(c, "HTTP/1.1 200 OK\r\nContent-Length: %ld\r\n\r\n", number);
        if (is_get) many(c, number);
    } else if (strcmp(path, "/forever") == 0) {
        say(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
        // Pieces of 1,000 bytes: with ones of 16, a slow machine needs longer than a client waits.
        char piece[1007];
        memcpy(piece, "3e8\r\n", 5);
        memset(piece + 5, 'x', 1000);
        memcpy(piece + 1005, "\r\n", 2);
        while (write(c->fd, piece, sizeof piece) == sizeof piece) {}
        return 0;
    } else if (strcmp(path, "/continue") == 0) {
        say(c, "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 103 Early Hints\r\nLink: x\r\n\r\n");
        whole(c, "200 OK", "at last");
    } else if (strcmp(path, "/error") == 0) {
        say(c, "HTTP/1.1 500 No\r\nX-Why: tea\r\nContent-Length: 100000\r\n\r\n");
        many(c, 100000);
    } else if (strcmp(path, "/empty") == 0) {
        say(c, "HTTP/1.1 204 None\r\n\r\n");
    } else if (strcmp(path, "/json") == 0) {
        whole(c, "200 OK", "{\"id\":7,\"name\":\"Ada\"}");
    } else if (strcmp(path, "/latin") == 0) {
        whole(c, "200 OK", "caf\xe9");
    } else {
        whole(c, "404 Not Found", is_get ? "no such thing" : "");
    }
    return 1;
}

static void *serve(void *arg) {
    conn *c = arg;
    while (answer(c)) {}
    shutdown(c->fd, SHUT_WR);
    hang(c);
    close(c->fd);
    free(c);
    return NULL;
}

static void *listening(void *arg) {
    (void)arg;
    for (;;) {
        int fd = accept(listener, NULL, NULL);
        if (fd < 0) return NULL;
        int yes = 1;
        setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof yes);
        conn *c = calloc(1, sizeof *c);
        c->fd = fd;
        c->number = ++connections;
        pthread_t thread;
        pthread_create(&thread, NULL, serve, c);
        pthread_detach(thread);
    }
}

int main(void) {
    signal(SIGPIPE, SIG_IGN);
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    socklen_t size = sizeof at;
    listener = socket(AF_INET, SOCK_STREAM, 0);
    if (bind(listener, (struct sockaddr *)&at, sizeof at) != 0 || listen(listener, 100) != 0) return 1;
    getsockname(listener, (struct sockaddr *)&at, &size);
    port = ntohs(at.sin_port);
    printf("%d\n", port);
    fflush(stdout);
    pthread_t thread;
    pthread_create(&thread, NULL, listening, NULL);
    char c;
    while (read(0, &c, 1) == 1) {}
    _exit(0);
}
