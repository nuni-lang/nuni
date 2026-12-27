/* The servers `Tls.nuni` talks to, for `crates/nuni_suite/tests/host.rs`: `tls_server FILE` writes the certificate
 * to trust to FILE, says its ports in a line, and serves until its standard input ends.
 *
 * The ports: with a good certificate; one too old; one of another host; one of nobody known; TLS 1.1 only; no TLS;
 * TLS after a line without it; the same, but with more said before TLS. With TLS, the first line says what to do. */

#include <arpa/inet.h>
#include <openssl/ssl.h>
#include <openssl/x509v3.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

enum { GOOD, EXPIRED, OTHER, NOBODY, OLD, PLAIN, LATER, EARLY, PORTS };

static SSL_CTX *contexts[PORTS];
static int listeners[PORTS];

static void need(int ok, const char *what) {
    if (ok) return;
    fprintf(stderr, "tls_server: %s\n", what);
    exit(1);
}

/* A certificate for `name`, signed by `by`, or by itself if there is none. It ends in `seconds`. */
static X509 *certificate(EVP_PKEY *key, const char *name, long seconds, X509 *by, EVP_PKEY *with) {
    static long serial = 1;
    X509 *c = X509_new();
    X509_set_version(c, 2);
    ASN1_INTEGER_set(X509_get_serialNumber(c), serial++);
    X509_gmtime_adj(X509_getm_notBefore(c), -100000);
    X509_gmtime_adj(X509_getm_notAfter(c), seconds);
    X509_set_pubkey(c, key);
    X509_NAME *subject = X509_NAME_new();
    X509_NAME_add_entry_by_txt(subject, "CN", MBSTRING_ASC, (const unsigned char *)name, -1, -1, 0);
    X509_set_subject_name(c, subject);
    X509_set_issuer_name(c, by ? X509_get_subject_name(by) : subject);
    X509_NAME_free(subject);
    char names[200];
    snprintf(names, sizeof names, by ? "DNS:%s%s" : "CA:TRUE", name, strcmp(name, "localhost") == 0 ? ",IP:127.0.0.1" : "");
    X509_EXTENSION *e = X509V3_EXT_conf_nid(NULL, NULL, by ? NID_subject_alt_name : NID_basic_constraints, by ? names : "critical,CA:TRUE");
    need(e != NULL && X509_add_ext(c, e, -1), "an extension");
    X509_EXTENSION_free(e);
    need(X509_sign(c, with, EVP_sha256()) > 0, "signing");
    return c;
}

static int line(SSL *ssl, char *to, int max) {
    int n = 0;
    while (n < max - 1 && SSL_read(ssl, to + n, 1) == 1 && to[n] != '\n') n++;
    to[n] = 0;
    return n;
}

/* Byte `i` of all that is sent, in both directions. */
static unsigned char byte(long i) { return (unsigned char)(i * 7 + i / 251); }

static void send_all(SSL *ssl, long size, long rekey) {
    unsigned char some[9000];
    for (long at = 0; at < size;) {
        long n = size - at < (long)sizeof some ? size - at : (long)sizeof some;
        for (long i = 0; i < n; i++) some[i] = byte(at + i);
        if (SSL_write(ssl, some, (int)n) != n) return;
        at += n;
        if (rekey && at < size && at / rekey != (at - n) / rekey) SSL_key_update(ssl, SSL_KEY_UPDATE_REQUESTED);
    }
}

static void converse(SSL *ssl) {
    char what[100], said[200];
    line(ssl, what, sizeof what);
    long n = atol(what + 5);
    if (strncmp(what, "send ", 5) == 0) {
        send_all(ssl, n, 0);
    } else if (strncmp(what, "keys ", 5) == 0) {
        send_all(ssl, n, 50000);
    } else if (strncmp(what, "cut  ", 5) == 0) {
        send_all(ssl, n, 0);
        return;
    } else if (strncmp(what, "name ", 5) == 0) {
        const char *name = SSL_get_servername(ssl, TLSEXT_NAMETYPE_host_name);
        snprintf(said, sizeof said, "%s %s", name ? name : "-", SSL_get_version(ssl));
        SSL_write(ssl, said, (int)strlen(said));
    } else if (strncmp(what, "take ", 5) == 0) {
        /* All until the client says it ends, in no hurry, then whether it was right. */
        unsigned char some[5000];
        long at = 0;
        int got, right = 1;
        if (n) usleep((useconds_t)n * 300000);
        while ((got = SSL_read(ssl, some, sizeof some)) > 0) {
            for (int i = 0; i < got; i++) right &= some[i] == byte(at + i);
            at += got;
        }
        int ended = SSL_get_error(ssl, got) == SSL_ERROR_ZERO_RETURN;
        snprintf(said, sizeof said, "%ld %s %s", at, right ? "right" : "wrong", ended ? "ended" : "cut");
        SSL_write(ssl, said, (int)strlen(said));
    } else if (strncmp(what, "wait ", 5) == 0) {
        SSL_read(ssl, said, 1);
    } else if (strncmp(what, "back ", 5) == 0) {
        int got;
        while ((got = line(ssl, said, sizeof said - 1)) > 0) {
            said[got] = '\n';
            SSL_write(ssl, said, got + 1);
        }
    } else if (strncmp(what, "GET ", 4) == 0) {
        /* HTTP, for `Client.nuni`: which request of this connection it is. */
        for (int n = 1;; n++) {
            while (line(ssl, said, sizeof said) > 1) {}
            if (n > 1 && strncmp(what, "GET ", 4) != 0) break;
            snprintf(said, sizeof said, "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nrequest %d", n);
            SSL_write(ssl, said, (int)strlen(said));
            line(ssl, what, sizeof what);
        }
    }
    SSL_shutdown(ssl);
}

static void *serve(void *arg) {
    long fd = (long)arg >> 8, kind = (long)arg & 255;
    char c;
    if (kind == PLAIN) {
        if (write((int)fd, "220 hello, I speak no TLS\n", 26) < 0) {}
        while (read((int)fd, &c, 1) == 1) {}
    } else {
        if (kind >= LATER) {
            while (read((int)fd, &c, 1) == 1 && c != '\n') {}
            const char *yes = kind == LATER ? "go\n" : "go\nevil\n";
            if (write((int)fd, yes, strlen(yes)) < 0) {}
        }
        SSL *ssl = SSL_new(contexts[kind]);
        SSL_set_fd(ssl, (int)fd);
        if (SSL_accept(ssl) == 1) converse(ssl);
        SSL_free(ssl);
    }
    /* Closed with something unread, it would take back what was sent. */
    shutdown((int)fd, SHUT_WR);
    while (read((int)fd, &c, 1) == 1) {}
    close((int)fd);
    return NULL;
}

static void *listening(void *arg) {
    long kind = (long)arg;
    for (;;) {
        long fd = accept(listeners[kind], NULL, NULL);
        if (fd < 0) return NULL;
        pthread_t thread;
        pthread_create(&thread, NULL, serve, (void *)(fd << 8 | kind));
        pthread_detach(thread);
    }
}

int main(int count, char **args) {
    need(count == 2, "a file is missing");
    signal(SIGPIPE, SIG_IGN);
    EVP_PKEY *key = EVP_EC_gen("P-256"), *root_key = EVP_EC_gen("P-256"), *no_key = EVP_EC_gen("P-256");
    X509 *root = certificate(root_key, "Root", 1000000, NULL, root_key);
    X509 *nobody = certificate(no_key, "Nobody", 1000000, NULL, no_key);
    FILE *file = fopen(args[1], "w");
    need(file != NULL && PEM_write_X509(file, root) == 1 && fclose(file) == 0, "the certificate's file");
    for (long i = 0; i < PORTS; i++) {
        SSL_CTX *c = contexts[i] = SSL_CTX_new(TLS_server_method());
        X509 *own = i == NOBODY ? certificate(key, "localhost", 1000000, nobody, no_key)
                                : certificate(key, i == OTHER ? "other.example" : "localhost", i == EXPIRED ? -1000 : 1000000, root, root_key);
        need(SSL_CTX_use_certificate(c, own) == 1 && SSL_CTX_use_PrivateKey(c, key) == 1, "its key");
        if (i == OLD) {
            SSL_CTX_set_cipher_list(c, "ALL:@SECLEVEL=0");
            SSL_CTX_set_max_proto_version(c, TLS1_1_VERSION);
        }
        if (i == LATER) SSL_CTX_set_max_proto_version(c, TLS1_2_VERSION);
        struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
        socklen_t size = sizeof at;
        int fd = listeners[i] = socket(AF_INET, SOCK_STREAM, 0), small = 20000;
        setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &small, sizeof small);
        need(bind(fd, (struct sockaddr *)&at, sizeof at) == 0 && listen(fd, 100) == 0, "listening");
        getsockname(fd, (struct sockaddr *)&at, &size);
        printf("%d%c", ntohs(at.sin_port), i == PORTS - 1 ? '\n' : ' ');
        pthread_t thread;
        pthread_create(&thread, NULL, listening, (void *)i);
    }
    fflush(stdout);
    char c;
    while (read(0, &c, 1) == 1) {}
    _exit(0);
}
