/* TLS over a connection, for `Tls`, by the system's OpenSSL.
 *
 * It is below all else: where a descriptor is read and written (host.c), one with TLS goes through here. OpenSSL
 * reads and writes the socket through functions of ours, which know when the system has nothing more, so it is not
 * asked in vain.
 *
 * Fibers of several threads may use a connection, so its state has a lock. States are used again and never freed:
 * who finds one as another thread closes the connection can still lock it, and then sees that it is another's. */

#include <openssl/bio.h>
#include <openssl/err.h>
#include <openssl/ssl.h>
#include <openssl/x509v3.h>

/* The header for programs in parts has not OpenSSL's, so what it sees has the names of the structs. */
struct nuni_tls {
    pthread_mutex_t lock;
    struct ssl_st *ssl;
    int fd;
    /* The descriptor's use it is for, 0 for none. */
    uint64_t use;
    /* Why nothing more can be read or written; what the system said last; whether the socket ended. */
    int failed, error;
    uint8_t eof;
    /* The other side said that nothing more comes. */
    uint8_t ended;
    /* A record is written in part. This side is still to say that nothing more comes. */
    uint8_t torn, ending;
    /* The next that is free. */
    struct nuni_tls *next;
};

static struct {
    pthread_once_t once;
    pthread_mutex_t lock;
    struct ssl_ctx_st *context;
    struct bio_method_st *method;
    struct nuni_tls *free;
} nuni_tls_all = {.once = PTHREAD_ONCE_INIT, .lock = PTHREAD_MUTEX_INITIALIZER};

static int nuni_tls_pull(struct bio_st *bio, char *to, int max) {
    struct nuni_tls *t = BIO_get_data(bio);
    nuni_file *file = nuni_file_of(t->fd);
    BIO_clear_retry_flags(bio);
    ssize_t n = -1;
    errno = EAGAIN;
    if (!file->watched || file->readable) {
        do n = read(t->fd, to, (size_t)max);
        while (n < 0 && errno == EINTR);
    }
    if (n > 0) {
        if (n < max && file->watched && !file->gone) file->readable = 0;
    } else if (n == 0) {
        t->eof = 1;
    } else if (errno == EAGAIN) {
        if (!file->gone) file->readable = 0;
        BIO_set_retry_read(bio);
    } else {
        t->error = errno;
    }
    return (int)n;
}

static int nuni_tls_push(struct bio_st *bio, const char *from, int n) {
    struct nuni_tls *t = BIO_get_data(bio);
    ssize_t done;
    BIO_clear_retry_flags(bio);
    do done = write(t->fd, from, (size_t)n);
    while (done < 0 && errno == EINTR);
    if (done < 0 && errno == EAGAIN) BIO_set_retry_write(bio);
    else if (done < 0) t->error = errno;
    return (int)done;
}

static long nuni_tls_control(struct bio_st *bio, int what, long number, void *pointer) {
    (void)number, (void)pointer;
    if (what == BIO_CTRL_EOF) return ((struct nuni_tls *)BIO_get_data(bio))->eof;
    return what == BIO_CTRL_FLUSH;
}

static void nuni_tls_begin(void) {
    SSL_CTX *context = SSL_CTX_new(TLS_client_method());
    BIO_METHOD *method = BIO_meth_new(BIO_get_new_index() | BIO_TYPE_SOURCE_SINK, "nuni");
    if (context == NULL || method == NULL) return;
    BIO_meth_set_read(method, nuni_tls_pull);
    BIO_meth_set_write(method, nuni_tls_push);
    BIO_meth_set_ctrl(method, nuni_tls_control);
    SSL_CTX_set_verify(context, SSL_VERIFY_PEER, NULL);
    SSL_CTX_set_options(context, SSL_OP_NO_RENEGOTIATION);
    SSL_CTX_set_mode(context, SSL_MODE_ENABLE_PARTIAL_WRITE | SSL_MODE_ACCEPT_MOVING_WRITE_BUFFER | SSL_MODE_RELEASE_BUFFERS);
    SSL_CTX_set_read_ahead(context, 1);
    if (SSL_CTX_set_min_proto_version(context, TLS1_2_VERSION) != 1) return;
    /* Without any, no server is trusted. */
    SSL_CTX_set_default_verify_paths(context);
    ERR_clear_error();
    nuni_tls_all.method = method;
    nuni_tls_all.context = context;
}

/* The state of the descriptor, locked, if it has TLS and is still that of `use`; else NULL and why in errno,
 * which is 0 if it has none. */
static struct nuni_tls *nuni_tls_hold(int fd, uint64_t use) {
    nuni_slot *slot = nuni_slot_of(fd);
    struct nuni_tls *t = atomic_load_explicit(&slot->tls, memory_order_acquire);
    if (t == NULL) {
        /* Closing ends the use before it takes the state away. */
        errno = atomic_load_explicit(&slot->use, memory_order_acquire) == use ? 0 : EBADF;
        return NULL;
    }
    pthread_mutex_lock(&t->lock);
    if (t->use == use) return t;
    pthread_mutex_unlock(&t->lock);
    errno = EBADF;
    return NULL;
}

/* After OpenSSL gave `result`: whether it only waits. If not, it has failed. */
static int nuni_tls_waits(struct nuni_tls *t, int result) {
    int why = SSL_get_error(t->ssl, result);
    if (why == SSL_ERROR_WANT_WRITE || why == SSL_ERROR_WANT_READ) {
        /* Which of the two is not always what the fiber does, so either wakes it. */
        nuni_file *file = nuni_file_of(t->fd);
        file->both = 1;
        file->needs = why == SSL_ERROR_WANT_WRITE ? NUNI_OUT : NUNI_IN;
        return 1;
    }
    t->failed = t->error ? t->error : t->eof ? ECONNRESET : EPROTO;
    return 0;
}

/* As `read`: 0 only if the other side said that nothing more comes. An end without that is ECONNRESET, as somebody
 * between may have cut it short. */
static ssize_t nuni_tls_get(struct nuni_tls *t, char *to, size_t max) {
    size_t got = 0;
    int waits = 0;
    while (got < max && !t->failed && !t->ended && !waits) {
        size_t n = 0;
        ERR_clear_error();
        int result = SSL_read_ex(t->ssl, to + got, max - got, &n);
        got += n;
        if (result == 1) continue;
        if (SSL_get_error(t->ssl, result) == SSL_ERROR_ZERO_RETURN) t->ended = 1;
        else waits = nuni_tls_waits(t, result);
    }
    int error = waits ? EAGAIN : t->failed;
    pthread_mutex_unlock(&t->lock);
    if (got || !error) return (ssize_t)got;
    errno = error;
    return -1;
}

/* As `write`. */
static ssize_t nuni_tls_put(struct nuni_tls *t, const char *from, size_t size) {
    size_t n = 0;
    int error = t->failed;
    if (!error) {
        ERR_clear_error();
        int result = SSL_write_ex(t->ssl, from, size, &n);
        t->torn = result != 1 && nuni_tls_waits(t, result);
        error = t->torn ? EAGAIN : t->failed;
    }
    pthread_mutex_unlock(&t->lock);
    if (!error) return (ssize_t)n;
    errno = error;
    return -1;
}

/* Who wrote gave up: if a record is written in part, nothing can follow it. */
static void nuni_tls_give_up(int fd) {
    struct nuni_tls *t = nuni_tls_hold(fd, nuni_file_of(fd)->use);
    if (t == NULL) return;
    if (t->torn) t->failed = EPIPE;
    pthread_mutex_unlock(&t->lock);
}

/* Says that nothing more comes, now or once the socket has room. */
static void nuni_tls_say_end(struct nuni_tls *t) {
    t->ending = 0;
    if (t->failed || !SSL_is_init_finished(t->ssl)) return;
    ERR_clear_error();
    int result = t->torn ? 0 : SSL_shutdown(t->ssl);
    t->ending = t->torn || (result < 0 && nuni_tls_waits(t, result));
}

/* The same for descriptor `fd`; `again` if only what is left of it. Whether it has TLS. */
static int nuni_tls_finish(int fd, int again) {
    struct nuni_tls *t = nuni_tls_hold(fd, nuni_file_of(fd)->use);
    if (t == NULL) return 0;
    if (!again || t->ending) nuni_tls_say_end(t);
    if (t->ending) nuni_watch(fd, NUNI_OUT);
    pthread_mutex_unlock(&t->lock);
    return 1;
}

/* `fd` goes on under another use. */
static void nuni_tls_move(int fd, uint64_t use) {
    struct nuni_tls *t = atomic_load_explicit(&nuni_slot_of(fd)->tls, memory_order_acquire);
    if (t == NULL) return;
    pthread_mutex_lock(&t->lock);
    t->use = use;
    pthread_mutex_unlock(&t->lock);
}

/* Before `fd` is closed, its use ended. */
static void nuni_tls_close(int fd) {
    nuni_slot *slot = nuni_slot_of(fd);
    struct nuni_tls *t = atomic_load_explicit(&slot->tls, memory_order_acquire);
    if (t == NULL) return;
    pthread_mutex_lock(&t->lock);
    if (!t->torn) nuni_tls_say_end(t);
    SSL_free(t->ssl);
    t->ssl = NULL;
    t->use = 0;
    pthread_mutex_unlock(&t->lock);
    atomic_store_explicit(&slot->tls, NULL, memory_order_release);
    pthread_mutex_lock(&nuni_tls_all.lock);
    t->next = nuni_tls_all.free;
    nuni_tls_all.free = t;
    pthread_mutex_unlock(&nuni_tls_all.lock);
}

/* The client's side for a server of name or address `host`, whose certificate has to be of it. */
static struct ssl_st *nuni_tls_new(const char *host) {
    SSL *ssl = SSL_new(nuni_tls_all.context);
    BIO *bio = ssl ? BIO_new(nuni_tls_all.method) : NULL;
    if (bio == NULL) {
        SSL_free(ssl);
        return NULL;
    }
    BIO_set_init(bio, 1);
    SSL_set_bio(ssl, bio, bio);
    X509_VERIFY_PARAM *check = SSL_get0_param(ssl);
    X509_VERIFY_PARAM_set_hostflags(check, X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS);
    unsigned char address[16];
    int number = inet_pton(AF_INET, host, address) == 1 || inet_pton(AF_INET6, host, address) == 1;
    if (number ? X509_VERIFY_PARAM_set1_ip_asc(check, host) == 1
               : X509_VERIFY_PARAM_set1_host(check, host, 0) == 1 && SSL_set_tlsext_host_name(ssl, host) == 1) return ssl;
    SSL_free(ssl);
    return NULL;
}

/* Goes on with the handshake: 0 when it is done, -1 and why the certificate is not trusted, or -2 and what failed. */
static void nuni_tls_try(nuni_fiber *f) {
    int fd = f->fd;
    nuni_file *file = nuni_file_of(fd);
    struct nuni_tls *t = nuni_tls_hold(fd, file->use);
    const char *why = NULL;
    int code = 0;
    if (t == NULL) {
        code = -2;
        why = "the connection was closed";
    } else {
        ERR_clear_error();
        int result = SSL_connect(t->ssl);
        if (result != 1 && nuni_tls_waits(t, result) && nuni_watch(fd, NUNI_IN)) {
            pthread_mutex_unlock(&t->lock);
            f->waits = NUNI_READS;
            file->reader = f;
            return;
        }
        if (result != 1) {
            long trust = SSL_get_verify_result(t->ssl);
            unsigned long error = ERR_peek_error();
            if (!t->failed) t->failed = EPROTO;
            code = trust == X509_V_OK ? -2 : -1;
            if (trust != X509_V_OK) why = X509_verify_cert_error_string(trust);
            else if (t->error) why = strerror(t->error);
            else if (t->eof) why = "the server ended the connection";
            else if (ERR_GET_REASON(error) == SSL_R_WRONG_VERSION_NUMBER) why = "the server does not speak TLS";
            else why = ERR_reason_error_string(error);
            if (why == NULL) why = "TLS failed";
        }
        pthread_mutex_unlock(&t->lock);
    }
    nuni_drop(f->text);
    nuni_answer(f, code, why ? nuni_str_of(why, (int64_t)strlen(why)) : nuni_no_text());
}

/* Begins TLS on a connection with the server `host`. */
static int64_t nuni_host_tls_secure(int64_t handle, nuni_w host, nuni_w then) {
    int fd = nuni_fd(handle), type;
    socklen_t size = sizeof type;
    const char *why = NULL;
    char *name = nuni_c_string(host);
    nuni_drop(host);
    pthread_once(&nuni_tls_all.once, nuni_tls_begin);
    if (fd < 0 || getsockopt(fd, SOL_SOCKET, SO_TYPE, &type, &size) != 0) why = "this is no open connection";
    else if (nuni_file_of(fd)->reader || nuni_file_of(fd)->writer) why = "the connection is in use";
    else if (atomic_load(&nuni_slot_of(fd)->tls)) why = "the connection has TLS already";
    /* It came before there was TLS, so anybody may have sent it. */
    else if (nuni_file_of(fd)->back) why = "the server said more before TLS began";
    else if (name == NULL || *name == 0) why = "this is no name of a host";
    else if (nuni_tls_all.context == NULL) why = "OpenSSL does not start";
    struct ssl_st *ssl = why ? NULL : nuni_tls_new(name);
    if (!why && ssl == NULL) why = "this is no name of a host";
    free(name);
    if (why) {
        nuni_answers(then, -2, nuni_str_of(why, (int64_t)strlen(why)));
        return 0;
    }
    pthread_mutex_lock(&nuni_tls_all.lock);
    struct nuni_tls *t = nuni_tls_all.free;
    if (t) nuni_tls_all.free = t->next;
    pthread_mutex_unlock(&nuni_tls_all.lock);
    if (t == NULL) {
        t = nuni_need(calloc(1, sizeof *t));
        pthread_mutex_init(&t->lock, NULL);
    }
    pthread_mutex_lock(&t->lock);
    t->ssl = ssl;
    t->fd = fd;
    t->use = nuni_file_of(fd)->use;
    t->failed = t->error = 0;
    t->eof = t->ended = t->torn = t->ending = 0;
    BIO_set_data(SSL_get_rbio(ssl), t);
    pthread_mutex_unlock(&t->lock);
    atomic_store_explicit(&nuni_slot_of(fd)->tls, t, memory_order_release);
    nuni_operate(handle, NUNI_SECURE, 0, nuni_no_text(), then);
    return 0;
}
