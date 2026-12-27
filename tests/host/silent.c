/* Runs a program among servers that never answer, for tests/host/Silent.nuni: `silent PROGRAM SOCKET` gives it a
 * port of 127.0.0.1 and the path of a socket, both with no room for one more connection, and a port nobody has. Compiled with NAMES it is
 * a library instead, with which looking up a name takes a second. */

#define _GNU_SOURCE
#include <arpa/inet.h>
#include <fcntl.h>
#include <netdb.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#ifdef NAMES
int getaddrinfo(const char *name, const char *service, const struct addrinfo *want, struct addrinfo **all) {
    (void)name, (void)service, (void)want, (void)all;
    usleep(1000000);
    return EAI_NONAME;
}
#else
static void fill(int family, const void *at, socklen_t size) {
    for (int i = 0; i < 4; i++) {
        int fd = socket(family, SOCK_STREAM | SOCK_NONBLOCK, 0);
        connect(fd, at, size);
    }
}

int main(int count, char **arguments) {
    if (count != 3) return 2;
    struct sockaddr_in port = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    struct sockaddr_un file = {.sun_family = AF_UNIX};
    socklen_t size = sizeof port;
    snprintf(file.sun_path, sizeof file.sun_path, "%s", arguments[2]);
    unlink(file.sun_path);
    int tcp = socket(AF_INET, SOCK_STREAM, 0), here = socket(AF_UNIX, SOCK_STREAM, 0);
    if (bind(tcp, (void *)&port, size) || listen(tcp, 0) || getsockname(tcp, (void *)&port, &size)) return 3;
    if (bind(here, (void *)&file, sizeof file) || listen(here, 0)) return 4;
    fill(AF_INET, &port, size);
    fill(AF_UNIX, &file, sizeof file);
    char number[16], other[16];
    snprintf(number, sizeof number, "%d", ntohs(port.sin_port));
    int unused = socket(AF_INET, SOCK_STREAM, 0);
    port.sin_port = 0;
    if (bind(unused, (void *)&port, size) || getsockname(unused, (void *)&port, &size)) return 5;
    close(unused);
    snprintf(other, sizeof other, "%d", ntohs(port.sin_port));
    execl(arguments[1], arguments[1], number, file.sun_path, other, (char *)NULL);
    return 6;
}
#endif
