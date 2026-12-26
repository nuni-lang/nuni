/* Udp (library/core/src/Udp.nuni): datagrams, many with one call.
 *
 * Some packets are one string on their way in and out: for each a header, then its content. */

typedef struct {
    /* An IPv4 address is one of IPv6 (::ffff:1.2.3.4), so there is one form. */
    unsigned char address[16];
    uint32_t scope, size;
    uint16_t port, unused;
} nuni_packet;

enum { NUNI_PACKETS = 32, NUNI_PACKET_MOST = 1 << 16 };

/* Where they arrive: most of it is never touched, as packets are small. */
NUNI_OWN char *nuni_arriving;

static void nuni_packets_end(void) { free(nuni_arriving); }

static int64_t nuni_host_bind(nuni_w host, int64_t port) {
    char *name = nuni_c_string(host);
    struct sockaddr_storage at;
    socklen_t size = name == NULL || port < 0 || port > 65535 ? 0 : nuni_address(name, port, &at);
    free(name);
    if (size == 0) return -EINVAL;
    int fd = socket(at.ss_family, SOCK_DGRAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (fd < 0) return -(int64_t)errno;
    int one = 1, none = 0;
    setsockopt(fd, SOL_SOCKET, SO_BROADCAST, &one, sizeof one);
    if (at.ss_family == AF_INET6) setsockopt(fd, IPPROTO_IPV6, IPV6_V6ONLY, &none, sizeof none);
    if (bind(fd, (struct sockaddr *)&at, size) != 0) {
        int64_t error = errno;
        close(fd);
        return -error;
    }
    return nuni_file_open(fd, 0);
}

static void nuni_packet_from(nuni_packet *p, const struct sockaddr_storage *at) {
    memset(p, 0, sizeof *p);
    if (at->ss_family == AF_INET6) {
        const struct sockaddr_in6 *v6 = (const struct sockaddr_in6 *)at;
        memcpy(p->address, &v6->sin6_addr, 16);
        p->scope = v6->sin6_scope_id;
        p->port = ntohs(v6->sin6_port);
    } else {
        const struct sockaddr_in *v4 = (const struct sockaddr_in *)at;
        memset(p->address + 10, 0xFF, 2);
        memcpy(p->address + 12, &v4->sin_addr, 4);
        p->port = ntohs(v4->sin_port);
    }
}

/* The address of `p` for a socket of a family. One of IPv6 is left as it is, and the system refuses it. */
static socklen_t nuni_packet_to(const nuni_packet *p, int family, struct sockaddr_storage *at) {
    memset(at, 0, sizeof *at);
    if (family == AF_INET && IN6_IS_ADDR_V4MAPPED((const struct in6_addr *)p->address)) {
        struct sockaddr_in *v4 = (struct sockaddr_in *)at;
        v4->sin_family = AF_INET;
        v4->sin_port = htons(p->port);
        memcpy(&v4->sin_addr, p->address + 12, 4);
        return sizeof *v4;
    }
    struct sockaddr_in6 *v6 = (struct sockaddr_in6 *)at;
    v6->sin6_family = AF_INET6;
    v6->sin6_port = htons(p->port);
    v6->sin6_scope_id = p->scope;
    memcpy(&v6->sin6_addr, p->address, 16);
    return sizeof *v6;
}

static void nuni_packets_in(nuni_fiber *f) {
    int fd = f->fd, n = -1;
    nuni_file *file = nuni_file_of(fd);
    if (!nuni_arriving) nuni_arriving = nuni_need(malloc((size_t)NUNI_PACKETS * NUNI_PACKET_MOST));
    struct mmsghdr all[NUNI_PACKETS];
    struct iovec parts[NUNI_PACKETS];
    struct sockaddr_storage from[NUNI_PACKETS];
    do {
        errno = EAGAIN;
        if (!file->readable && file->watched) continue;
        for (int i = 0; i < NUNI_PACKETS; i++) {
            parts[i] = (struct iovec){nuni_arriving + (size_t)i * NUNI_PACKET_MOST, NUNI_PACKET_MOST};
            all[i] = (struct mmsghdr){.msg_hdr = {.msg_name = &from[i], .msg_namelen = sizeof from[i],
                                                  .msg_iov = &parts[i], .msg_iovlen = 1}};
        }
        n = recvmmsg(fd, all, NUNI_PACKETS, 0, NULL);
    } while (n < 0 && nuni_again(fd) > 0);
    if (n < 0 && errno == EAGAIN && file->watched) {
        file->readable = 0;
        f->waits = NUNI_READS;
        file->reader = f;
        return;
    }
    if (n < 0) {
        nuni_answer(f, -(int64_t)errno, nuni_no_text());
        return;
    }
    /* That was all: do not ask once more before waiting. */
    if (n < NUNI_PACKETS && file->watched) file->readable = 0;
    size_t size = 0;
    for (int i = 0; i < n; i++) size += sizeof(nuni_packet) + all[i].msg_len;
    char *to;
    nuni_w text = nuni_str_new((int64_t)size, &to);
    for (int i = 0; i < n; i++) {
        nuni_packet p;
        nuni_packet_from(&p, &from[i]);
        p.size = all[i].msg_len;
        memcpy(to, &p, sizeof p);
        memcpy(to + sizeof p, parts[i].iov_base, p.size);
        to += sizeof p + p.size;
    }
    nuni_answer(f, n, text);
}

/* `code` is where the first packet not sent yet begins. */
static void nuni_packets_out(nuni_fiber *f) {
    int fd = f->fd, family = AF_INET;
    socklen_t length = sizeof family;
    getsockopt(fd, SOL_SOCKET, SO_DOMAIN, &family, &length);
    const char *b = nuni_str_bytes(f->text);
    int64_t end = nuni_str_len(f->text), error = 0;
    while (f->code < end) {
        struct mmsghdr all[NUNI_PACKETS];
        struct iovec parts[NUNI_PACKETS];
        struct sockaddr_storage to[NUNI_PACKETS];
        unsigned count = 0;
        for (int64_t at = f->code; at < end && count < NUNI_PACKETS; count++) {
            nuni_packet p;
            memcpy(&p, b + at, sizeof p);
            parts[count] = (struct iovec){(char *)b + at + sizeof p, p.size};
            all[count] = (struct mmsghdr){.msg_hdr = {.msg_name = &to[count], .msg_namelen = nuni_packet_to(&p, family, &to[count]),
                                                      .msg_iov = &parts[count], .msg_iovlen = 1}};
            at += (int64_t)(sizeof p + p.size);
        }
        int n = sendmmsg(fd, all, count, MSG_NOSIGNAL);
        for (int i = 0; i < n; i++) f->code += (int64_t)(sizeof(nuni_packet) + parts[i].iov_len);
        if (n >= 0) continue;
        int next = nuni_again(fd);
        if (next > 0) continue;
        if (next == 0) {
            f->waits = NUNI_WRITES;
            nuni_file_of(fd)->writer = f;
            return;
        }
        error = errno;
        break;
    }
    nuni_drop(f->text);
    nuni_answer(f, -error, nuni_no_text());
}

/* The next packets: how many, and they. */
static int64_t nuni_host_packets(int64_t fd, nuni_w then) {
    nuni_operate(fd, NUNI_PACKETS_IN, 0, nuni_no_text(), then);
    return 0;
}

static int64_t nuni_host_packets_send(int64_t fd, nuni_w packets, nuni_w then) {
    nuni_operate(fd, NUNI_PACKETS_OUT, 0, packets, then);
    return 0;
}

/* The packets and one more, or as they were if `host` is no address but a name. */
static nuni_w nuni_host_packet_add(nuni_w packets, nuni_w host, int64_t port, nuni_w content) {
    char name[INET6_ADDRSTRLEN + IF_NAMESIZE + 2];
    size_t n = (size_t)nuni_str_len(host);
    struct sockaddr_storage at;
    int known = 0;
    if (n < sizeof name && memchr(nuni_str_bytes(host), 0, n) == NULL) {
        memcpy(name, nuni_str_bytes(host), n);
        name[n] = 0;
        known = nuni_address(name, port, &at) != 0;
    }
    nuni_drop(host);
    size_t before = (size_t)nuni_str_len(packets), size = (size_t)nuni_str_len(content);
    /* None is as large; the system says so for all from 65,508 bytes on. */
    if (size > NUNI_PACKET_MOST) size = NUNI_PACKET_MOST;
    if (known) {
        nuni_packet p;
        nuni_packet_from(&p, &at);
        p.size = (uint32_t)size;
        packets = nuni_str_reserve(packets, before + sizeof p + size);
        char *to = (char *)(NUNI_F(packets) + 1) + before;
        memcpy(to, &p, sizeof p);
        memcpy(to + sizeof p, nuni_str_bytes(content), size);
        NUNI_F(packets)[0] = before + sizeof p + size;
    }
    nuni_drop(content);
    return packets;
}

/* Of the packet that begins at a byte: how large its content is, where it came from, and the port there. */
static nuni_packet nuni_packet_at(nuni_w packets, int64_t at) {
    nuni_packet p;
    memcpy(&p, nuni_str_bytes(packets) + at, sizeof p);
    return p;
}

static int64_t nuni_host_packet_size(nuni_w packets, int64_t at) { return nuni_packet_at(packets, at).size; }
static int64_t nuni_host_packet_port(nuni_w packets, int64_t at) { return nuni_packet_at(packets, at).port; }

static nuni_w nuni_host_packet_host(nuni_w packets, int64_t at) {
    nuni_packet p = nuni_packet_at(packets, at);
    char text[INET6_ADDRSTRLEN + 12];
    if (IN6_IS_ADDR_V4MAPPED((struct in6_addr *)p.address)) inet_ntop(AF_INET, p.address + 12, text, sizeof text);
    else inet_ntop(AF_INET6, p.address, text, sizeof text);
    size_t n = strlen(text);
    if (p.scope) n += (size_t)snprintf(text + n, sizeof text - n, "%%%u", p.scope);
    return nuni_str_of(text, (int64_t)n);
}
