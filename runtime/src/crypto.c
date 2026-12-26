/* Hashes and passwords, for `Crypto`. SHA-1 and SHA-256 are here; SHA-512 and Argon2 are Monocypher's.
 *
 * Nothing here branches or looks up memory by a secret, and what is left of one is wiped. */

#include "monocypher.h"
#include "monocypher-ed25519.h"
#if defined(__x86_64__)
#include <cpuid.h>
#include <immintrin.h>
#endif

typedef void nuni_sha_run(uint32_t *state, const uint8_t *p, size_t blocks);

static inline uint32_t nuni_be32(const uint8_t *p) {
    uint32_t x;
    memcpy(&x, p, 4);
    return __builtin_bswap32(x);
}

static inline void nuni_put_be32(uint8_t *p, uint32_t x) {
    x = __builtin_bswap32(x);
    memcpy(p, &x, 4);
}

static inline uint32_t nuni_rol(uint32_t x, int n) { return x << n | x >> (32 - n); }
static inline uint32_t nuni_ror(uint32_t x, int n) { return x >> n | x << (32 - n); }

static void nuni_sha1_blocks(uint32_t *s, const uint8_t *p, size_t blocks) {
    uint32_t w[80];
    for (; blocks--; p += 64) {
        for (int i = 0; i < 16; i++) w[i] = nuni_be32(p + 4 * i);
        for (int i = 16; i < 80; i++) w[i] = nuni_rol(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
        uint32_t a = s[0], b = s[1], c = s[2], d = s[3], e = s[4];
        for (int i = 0; i < 80; i++) {
            uint32_t f = i < 20   ? (d ^ (b & (c ^ d))) + 0x5a827999
                         : i < 40 ? (b ^ c ^ d) + 0x6ed9eba1
                         : i < 60 ? ((b & c) | (d & (b | c))) + 0x8f1bbcdc
                                  : (b ^ c ^ d) + 0xca62c1d6;
            uint32_t t = nuni_rol(a, 5) + f + e + w[i];
            e = d, d = c, c = nuni_rol(b, 30), b = a, a = t;
        }
        s[0] += a, s[1] += b, s[2] += c, s[3] += d, s[4] += e;
    }
    crypto_wipe(w, sizeof w);
}

static const uint32_t nuni_sha256_k[64] = {
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2};

static void nuni_sha256_plain(uint32_t *s, const uint8_t *p, size_t blocks) {
    uint32_t w[64];
    for (; blocks--; p += 64) {
        for (int i = 0; i < 16; i++) w[i] = nuni_be32(p + 4 * i);
        for (int i = 16; i < 64; i++) {
            uint32_t x = w[i - 15], y = w[i - 2];
            w[i] = w[i - 16] + (nuni_ror(x, 7) ^ nuni_ror(x, 18) ^ x >> 3) + w[i - 7]
                   + (nuni_ror(y, 17) ^ nuni_ror(y, 19) ^ y >> 10);
        }
        uint32_t v[8];
        memcpy(v, s, sizeof v);
        for (int i = 0; i < 64; i++) {
            uint32_t a = v[0], e = v[4];
            uint32_t t = v[7] + (nuni_ror(e, 6) ^ nuni_ror(e, 11) ^ nuni_ror(e, 25)) + (v[6] ^ (e & (v[5] ^ v[6])))
                         + nuni_sha256_k[i] + w[i];
            uint32_t u = (nuni_ror(a, 2) ^ nuni_ror(a, 13) ^ nuni_ror(a, 22)) + ((a & v[1]) | (v[2] & (a | v[1])));
            memmove(v + 1, v, 7 * sizeof *v);
            v[4] += t;
            v[0] = t + u;
        }
        for (int i = 0; i < 8; i++) s[i] += v[i];
        crypto_wipe(v, sizeof v);
    }
    crypto_wipe(w, sizeof w);
}

#if defined(__x86_64__)
/* The same by the processor's instructions for it. */
__attribute__((target("sha,sse4.1,ssse3"))) static void nuni_sha256_fast(uint32_t *s, const uint8_t *p, size_t blocks) {
    const __m128i order = _mm_set_epi64x(0x0c0d0e0f08090a0b, 0x0405060700010203);
    __m128i t = _mm_shuffle_epi32(_mm_loadu_si128((const __m128i *)s), 0xb1);
    __m128i y = _mm_shuffle_epi32(_mm_loadu_si128((const __m128i *)(s + 4)), 0x1b);
    __m128i x = _mm_alignr_epi8(t, y, 8); /* ABEF */
    y = _mm_blend_epi16(y, t, 0xf0);      /* CDGH */
    for (; blocks--; p += 64) {
        __m128i w[4], x0 = x, y0 = y;
        for (int i = 0; i < 16; i++) {
            if (i < 4) {
                w[i] = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i *)(p + 16 * i)), order);
            } else {
                __m128i last = w[(i + 3) & 3];
                __m128i sum = _mm_add_epi32(_mm_sha256msg1_epu32(w[i & 3], w[(i + 1) & 3]),
                                            _mm_alignr_epi8(last, w[(i + 2) & 3], 4));
                w[i & 3] = _mm_sha256msg2_epu32(sum, last);
            }
            __m128i m = _mm_add_epi32(w[i & 3], _mm_loadu_si128((const __m128i *)(nuni_sha256_k + 4 * i)));
            y = _mm_sha256rnds2_epu32(y, x, m);
            x = _mm_sha256rnds2_epu32(x, y, _mm_shuffle_epi32(m, 0x0e));
        }
        x = _mm_add_epi32(x, x0);
        y = _mm_add_epi32(y, y0);
    }
    t = _mm_shuffle_epi32(x, 0x1b); /* FEBA */
    y = _mm_shuffle_epi32(y, 0xb1); /* DCHG */
    _mm_storeu_si128((__m128i *)s, _mm_blend_epi16(t, y, 0xf0));
    _mm_storeu_si128((__m128i *)(s + 4), _mm_alignr_epi8(y, t, 8));
}
#endif

static void nuni_sha256_blocks(uint32_t *s, const uint8_t *p, size_t blocks) {
    static _Atomic(nuni_sha_run *) best;
    nuni_sha_run *run = atomic_load_explicit(&best, memory_order_relaxed);
    if (run == NULL) {
        run = nuni_sha256_plain;
#if defined(__x86_64__)
        unsigned a, b, c, d;
        if (__get_cpuid_count(7, 0, &a, &b, &c, &d) && b >> 29 & 1 && __get_cpuid(1, &a, &b, &c, &d) && c >> 19 & 1)
            run = nuni_sha256_fast;
#endif
        atomic_store_explicit(&best, run, memory_order_relaxed);
    }
#ifdef NUNI_CHECK
    uint32_t same[8];
    memcpy(same, s, sizeof same);
    nuni_sha256_plain(same, p, blocks);
    run(s, p, blocks);
    if (memcmp(same, s, sizeof same) != 0) nuni_internal("sha256");
#else
    run(s, p, blocks);
#endif
}

/* What SHA-1 and SHA-256 have in common: blocks of 64 bytes, and an end that says how many bytes there were. */
typedef struct {
    uint32_t state[8];
    nuni_sha_run *run;
    uint64_t size;
    uint8_t rest[64];
} nuni_sha;

static nuni_sha nuni_sha_start(int bits) {
    if (bits == 1) return (nuni_sha){.state = {0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0}, .run = nuni_sha1_blocks};
    return (nuni_sha){.state = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19},
                      .run = nuni_sha256_blocks};
}

static void nuni_sha_add(nuni_sha *h, const void *bytes, size_t n) {
    const uint8_t *p = bytes;
    size_t held = h->size % 64;
    h->size += n;
    if (held) {
        size_t k = n < 64 - held ? n : 64 - held;
        memcpy(h->rest + held, p, k);
        p += k, n -= k;
        if (held + k < 64) return;
        h->run(h->state, h->rest, 1);
    }
    if (n >= 64) h->run(h->state, p, n / 64);
    if (n % 64) memcpy(h->rest, p + n / 64 * 64, n % 64);
}

static void nuni_sha_end(nuni_sha *h, uint8_t *out, int words) {
    uint64_t bits = h->size * 8;
    uint8_t end[72] = {0x80};
    size_t zeros = (119 - h->size % 64) % 64 + 1;
    nuni_put_be32(end + zeros, (uint32_t)(bits >> 32));
    nuni_put_be32(end + zeros + 4, (uint32_t)bits);
    nuni_sha_add(h, end, zeros + 8);
    for (int i = 0; i < words; i++) nuni_put_be32(out + 4 * i, h->state[i]);
    crypto_wipe(h, sizeof *h);
}

/* SHA-1 (1), SHA-256 (256) or SHA-512 (512). */
static nuni_w nuni_crypto_hash(int64_t bits, nuni_w bytes) {
    const char *p = nuni_str_bytes(bytes);
    size_t n = (size_t)nuni_str_len(bytes);
    char *out;
    nuni_w made = nuni_str_new(bits == 1 ? 20 : bits / 8, &out);
    if (bits == 512) {
        crypto_sha512((uint8_t *)out, (const uint8_t *)p, n);
        return made;
    }
    nuni_sha h = nuni_sha_start((int)bits);
    nuni_sha_add(&h, p, n);
    nuni_sha_end(&h, (uint8_t *)out, bits == 1 ? 5 : 8);
    return made;
}

/* HMAC-SHA-256 with one key: what the key does to each of its two hashes, done once. */
typedef struct {
    nuni_sha inner, outer;
} nuni_hmac;

static nuni_hmac nuni_hmac_start(nuni_w key) {
    uint8_t block[64] = {0};
    size_t n = (size_t)nuni_str_len(key);
    nuni_hmac h = {nuni_sha_start(256), nuni_sha_start(256)};
    if (n > sizeof block) {
        nuni_sha k = nuni_sha_start(256);
        nuni_sha_add(&k, nuni_str_bytes(key), n);
        nuni_sha_end(&k, block, 8);
    } else if (n) {
        memcpy(block, nuni_str_bytes(key), n);
    }
    for (int i = 0; i < 64; i++) block[i] ^= 0x36;
    nuni_sha_add(&h.inner, block, 64);
    for (int i = 0; i < 64; i++) block[i] ^= 0x36 ^ 0x5c;
    nuni_sha_add(&h.outer, block, 64);
    crypto_wipe(block, sizeof block);
    return h;
}

static void nuni_hmac_end(nuni_hmac *h, uint8_t *out) {
    nuni_sha_end(&h->inner, out, 8);
    nuni_sha_add(&h->outer, out, 32);
    nuni_sha_end(&h->outer, out, 8);
}

static nuni_w nuni_crypto_hmac(nuni_w key, nuni_w message) {
    char *out;
    nuni_w made = nuni_str_new(32, &out);
    nuni_hmac h = nuni_hmac_start(key);
    nuni_sha_add(&h.inner, nuni_str_bytes(message), (size_t)nuni_str_len(message));
    nuni_hmac_end(&h, (uint8_t *)out);
    return made;
}

/* PBKDF2 with HMAC-SHA-256: `length` bytes, after at least one round. */
static nuni_w nuni_crypto_pbkdf2(nuni_w password, nuni_w salt, int64_t rounds, int64_t length) {
    char *out;
    if (length < 0) length = 0;
    nuni_w made = nuni_str_new(length, &out);
    nuni_hmac keyed = nuni_hmac_start(password);
    uint8_t number[4], u[32], sum[32];
    uint32_t part = 0;
    for (int64_t at = 0; at < length; at += 32) {
        nuni_put_be32(number, ++part);
        nuni_hmac h = keyed;
        nuni_sha_add(&h.inner, nuni_str_bytes(salt), (size_t)nuni_str_len(salt));
        nuni_sha_add(&h.inner, number, 4);
        nuni_hmac_end(&h, u);
        memcpy(sum, u, 32);
        for (int64_t i = 1; i < rounds; i++) {
            h = keyed;
            nuni_sha_add(&h.inner, u, 32);
            nuni_hmac_end(&h, u);
            for (int k = 0; k < 32; k++) sum[k] ^= u[k];
        }
        memcpy(out + at, sum, (size_t)(length - at < 32 ? length - at : 32));
    }
    crypto_wipe(&keyed, sizeof keyed);
    crypto_wipe(u, sizeof u);
    crypto_wipe(sum, sizeof sum);
    return made;
}

/* Whether two have the same bytes. Only their lengths show in the time it takes. */
static int64_t nuni_crypto_equal(nuni_w a, nuni_w b) {
    int64_t n = nuni_str_len(a);
    if (n != nuni_str_len(b)) return nuni_bool(0);
    const volatile char *x = nuni_str_bytes(a), *y = nuni_str_bytes(b);
    char differ = 0;
    for (int64_t i = 0; i < n; i++) differ |= x[i] ^ y[i];
    return nuni_bool(differ == 0);
}

/* Passwords, as Argon2 writes them: `$argon2id$v=19$m=19456,t=2,p=1$salt$hash`, the last two in base64. */

enum { NUNI_ARGON_MEMORY = 19456 /* KiB */, NUNI_ARGON_PASSES = 2, NUNI_ARGON_SALT = 16, NUNI_ARGON_HASH = 32,
       /* What a hash from elsewhere may ask for. */
       NUNI_ARGON_MOST_MEMORY = 1 << 20, NUNI_ARGON_MOST_PASSES = 64, NUNI_ARGON_MOST_BYTES = 64 };

static const char nuni_base64[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/* Without `=` at the end. Gives the end of what it wrote. */
static char *nuni_base64_put(char *to, const uint8_t *p, size_t n) {
    for (size_t bit = 0; bit < n * 8; bit += 6) {
        unsigned two = p[bit / 8] << 8 | (bit / 8 + 1 < n ? p[bit / 8 + 1] : 0);
        *to++ = nuni_base64[two >> (10 - bit % 8) & 63];
    }
    return to;
}

/* How many bytes the text up to `end` is, or 0 if it is none or of more than NUNI_ARGON_MOST_BYTES. */
static size_t nuni_base64_get(uint8_t *to, const char *from, const char *end) {
    size_t n = 0;
    unsigned held = 0, bits = 0;
    for (; from < end; from++) {
        const char *at = *from ? strchr(nuni_base64, *from) : NULL;
        if (at == NULL) return 0;
        held = (held << 6 | (unsigned)(at - nuni_base64)) & 0xffff;
        bits += 6;
        if (bits < 8) continue;
        if (n == NUNI_ARGON_MOST_BYTES) return 0;
        bits -= 8;
        to[n++] = (uint8_t)(held >> bits);
    }
    return bits < 6 && (held & ((1u << bits) - 1)) == 0 ? n : 0;
}

static void nuni_argon2(uint8_t *out, size_t size, crypto_argon2_config how, const nuni_job *j, const uint8_t *salt, size_t salted) {
    void *memory = nuni_need(malloc((size_t)how.nb_blocks * 1024));
    crypto_argon2(out, (uint32_t)size, memory, how,
                  (crypto_argon2_inputs){.pass = (const uint8_t *)j->data, .pass_size = (uint32_t)j->size, .salt = salt,
                                         .salt_size = (uint32_t)salted},
                  crypto_argon2_no_extras);
    free(memory); /* It wiped it. */
}

static int64_t nuni_hash_password(nuni_job *j) {
    uint8_t salt[NUNI_ARGON_SALT], hash[NUNI_ARGON_HASH];
    while (getrandom(salt, sizeof salt, 0) != (ssize_t)sizeof salt) {}
    crypto_argon2_config how = {CRYPTO_ARGON2_ID, NUNI_ARGON_MEMORY, NUNI_ARGON_PASSES, 1};
    nuni_argon2(hash, sizeof hash, how, j, salt, sizeof salt);
    char line[160];
    char *at = line + sprintf(line, "$argon2id$v=19$m=%d,t=%d,p=1$", NUNI_ARGON_MEMORY, NUNI_ARGON_PASSES);
    at = nuni_base64_put(at, salt, sizeof salt);
    *at++ = '$';
    at = nuni_base64_put(at, hash, sizeof hash);
    nuni_job_add(j, line, (size_t)(at - line));
    return 0;
}

/* 1 if the password is that of the hash, which is the job's path; 0 if not, or if that is no hash. */
static int64_t nuni_check_password(nuni_job *j) {
    unsigned memory, passes, lanes;
    int read = 0;
    uint8_t salt[NUNI_ARGON_MOST_BYTES], want[NUNI_ARGON_MOST_BYTES], hash[NUNI_ARGON_MOST_BYTES];
    if (sscanf(j->path, "$argon2id$v=19$m=%8u,t=%8u,p=%8u$%n", &memory, &passes, &lanes, &read) != 3 || read == 0) return 0;
    const char *text = j->path + read, *middle = strchr(text, '$');
    if (middle == NULL) return 0;
    size_t salted = nuni_base64_get(salt, text, middle), size = nuni_base64_get(want, middle + 1, middle + strlen(middle));
    if (salted < 8 || size < 16 || lanes < 1 || memory < 8 * (uint64_t)lanes || memory > NUNI_ARGON_MOST_MEMORY || passes < 1
        || passes > NUNI_ARGON_MOST_PASSES)
        return 0;
    nuni_argon2(hash, size, (crypto_argon2_config){CRYPTO_ARGON2_ID, memory, passes, lanes}, j, salt, salted);
    uint8_t differ = 0;
    for (size_t i = 0; i < size; i++) differ |= hash[i] ^ want[i];
    crypto_wipe(hash, sizeof hash);
    return differ == 0;
}

/* Hashes a password if `hash` is "", or checks it against `hash`. */
static int64_t nuni_crypto_password(nuni_w hash, nuni_w password, nuni_w then) {
    return nuni_host_job(nuni_str_len(hash) ? NUNI_CHECK_PASSWORD : NUNI_HASH_PASSWORD, hash, password, then);
}
