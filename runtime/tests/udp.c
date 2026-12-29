/* Datagrams: many with one call, each with where it is from, over both kinds of addresses. */

static nuni_fiber f, g;

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static nuni_w text(const char *s) { return nuni_str_of(s, (int64_t)strlen(s)); }

static int64_t bound(const char *host) {
    nuni_w name = text(host);
    int64_t fd = nuni_host_bind(name, 0);
    nuni_drop(name);
    return fd;
}

static int port_of(int64_t handle) {
    struct sockaddr_storage at;
    socklen_t size = sizeof at;
    expect(!getsockname(nuni_fd(handle), (void *)&at, &size), "its own port");
    return ntohs(at.ss_family == AF_INET ? ((struct sockaddr_in *)&at)->sin_port : ((struct sockaddr_in6 *)&at)->sin6_port);
}

static int64_t answer(nuni_fiber *who) {
    for (int i = 0; i < 500 && who->waits != NUNI_READY; i++) nuni_poll(20);
    expect(who->waits == NUNI_READY, "no answer");
    nuni_dequeue(who);
    who->waits = NUNI_RUNS;
    return who->code;
}

static void done(nuni_fiber *who) {
    nuni_drop(who->text);
    who->text = nuni_no_text();
}

static int64_t send_all(int64_t from, nuni_w packets) {
    nuni_host.now = &f;
    nuni_host_packets_send(from, packets, NUNI_NO_STEP);
    int64_t code = answer(&f);
    done(&f);
    return code;
}

/* Sizes at every edge: nothing, one byte, and as much as there can be. */
static size_t size_of(int i) { return i == 0 ? 0 : i == 1 ? 1 : i == 2 ? 65507 : (size_t)(i * 37 % 900); }
static char byte_of(int i, size_t k) { return (char)(i * 31 + (int)(k % 251)); }

static void between(const char *from, const char *to, const char *seen_as) {
    int64_t a = bound(from), b = bound(to);
    expect(a >= 0 && b >= 0, "bind");
    int port = port_of(b), n = 80; /* The last 70 are more than go with one call. */
    static char bytes[65536];
    int got = 0;
    for (int first = 0, some; first < n; first += some) {
        some = first < 10 ? 10 : n - first;
        nuni_w packets = nuni_str_of("", 0);
        for (int i = first; i < first + some; i++) {
            for (size_t k = 0; k < size_of(i); k++) bytes[k] = byte_of(i, k);
            packets = nuni_host_packet_add(packets, text(to), port, nuni_str_of(bytes, (int64_t)size_of(i)));
        }
        expect(send_all(a, packets) == 0, "send");
        while (got < first + some) {
            nuni_host.now = &g;
            nuni_host_packets(b, NUNI_NO_STEP);
            int64_t count = answer(&g), at = 0;
            expect(count > 0, "receive");
            for (int64_t i = 0; i < count; i++, got++) {
                int64_t size = nuni_host_packet_size(g.text, at);
                nuni_w host = nuni_host_packet_host(g.text, at);
                expect(size == (int64_t)size_of(got) && nuni_host_packet_port(g.text, at) == port_of(a), "another size or port");
                expect(nuni_str_len(host) == (int64_t)strlen(seen_as) && !memcmp(nuni_str_bytes(host), seen_as, strlen(seen_as)), "another address");
                nuni_drop(host);
                at += (int64_t)sizeof(nuni_packet);
                for (size_t k = 0; k < (size_t)size; k++) expect(nuni_str_bytes(g.text)[at + (int64_t)k] == byte_of(got, k), "another byte");
                at += size;
            }
            expect(at == nuni_str_len(g.text), "more than the packets");
            done(&g);
        }
    }
    nuni_host_close(a);
    nuni_host_close(b);
    printf("%s to %s: %d\n", from, to, got);
}

static void nuni_program(void) {
    f.text = g.text = nuni_no_text();
    nuni_host.now = &f;
    expect(nuni_loop_make(&nuni_host.epoll, &nuni_host.event), "event loop");
    between("127.0.0.1", "127.0.0.1", "127.0.0.1");

    /* A name is no address, and one that is none leaves the packets as they were. */
    nuni_w packets = nuni_host_packet_add(nuni_str_of("", 0), text("127.0.0.1"), 9, text("x"));
    int64_t size = nuni_str_len(packets);
    static const char *const none[] = {"example.org", "", "1.2.3", "1.2.3.4.5", "::1%", "fe80::1%nowhere", "::1%0", "11111111111111111111111111111111111111111111111111111111111111111111111111111111"};
    for (size_t i = 0; i < sizeof none / sizeof *none; i++) packets = nuni_host_packet_add(packets, text(none[i]), 9, text("y"));
    packets = nuni_host_packet_add(packets, nuni_str_of("1.2.3.4\0x", 9), 9, text("y"));
    expect(nuni_str_len(packets) == size, "no address, but a packet");
    /* Those of IPv6, also with a place it counts at, and as they are written shortest. */
    packets = nuni_host_packet_add(packets, text("2001:DB8:0:0::1"), 65535, text(""));
    packets = nuni_host_packet_add(packets, text("fe80::2%7"), 1, text("zz"));
    int64_t at = 0;
    for (int i = 0; i < 3; i++) {
        nuni_w host = nuni_host_packet_host(packets, at);
        printf("%.*s port %ld, %ld bytes\n", (int)nuni_str_len(host), nuni_str_bytes(host), (long)nuni_host_packet_port(packets, at), (long)nuni_host_packet_size(packets, at));
        at += (int64_t)sizeof(nuni_packet) + nuni_host_packet_size(packets, at);
        nuni_drop(host);
    }
    nuni_drop(packets);

    /* What the system refuses is said: too large, and an address of the other kind. */
    int64_t a = bound("127.0.0.1");
    char *large = calloc(1, 70000);
    packets = nuni_host_packet_add(nuni_str_of("", 0), text("127.0.0.1"), port_of(a), nuni_str_of(large, 70000));
    free(large);
    printf("too large: %s\n", strerror((int)-send_all(a, packets)));
    packets = nuni_host_packet_add(nuni_str_of("", 0), text("2001:db8::1"), 9, text("x"));
    expect(send_all(a, packets) < 0, "to an address of the other kind");
    expect(bound("nowhere") == -EINVAL, "bound to a name");

    /* Who waits for packets hears that the socket is closed. */
    nuni_host.now = &g;
    nuni_host_packets(a, NUNI_NO_STEP);
    expect(g.waits == NUNI_READS, "packets from nowhere");
    nuni_host_close(a);
    printf("closed: %s\n", strerror((int)-answer(&g)));
    done(&g);
    printf("%zu left\n", nuni_live_objects());
    nuni_loop_end();
    close(nuni_host.event);
}
