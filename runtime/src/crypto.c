/* Hashes and passwords, for `Crypto`. The SHAs are here, each in plain C and with the instructions the
 * processor may have for it; Argon2 is Monocypher's.
 *
 * Nothing here branches or looks up memory by a secret, and what is left of one is wiped. */

#include "monocypher.h"
#if defined(__x86_64__)
#include <cpuid.h>
#include <immintrin.h>
#endif

typedef void nuni_sha_run(void *state, const uint8_t *p, size_t blocks);

/* Clears what was secret, also where the compiler sees that nobody reads it again. */
static inline void nuni_wipe(void *p, size_t n) {
    memset(p, 0, n);
    __asm__("" : : "r"(p) : "memory");
}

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

static void nuni_sha1_plain(void *state, const uint8_t *p, size_t blocks) {
    uint32_t *s = state;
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
    nuni_wipe(w, sizeof w);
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

static void nuni_sha256_plain(void *state, const uint8_t *p, size_t blocks) {
    uint32_t *s = state;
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
        nuni_wipe(v, sizeof v);
    }
    nuni_wipe(w, sizeof w);
}

static inline uint64_t nuni_be64(const uint8_t *p) {
    uint64_t x;
    memcpy(&x, p, 8);
    return __builtin_bswap64(x);
}

static inline uint64_t nuni_ror64(uint64_t x, int n) { return x >> n | x << (64 - n); }

static const uint64_t nuni_sha512_k[80] = {
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817};

/* A round of SHA-512, for eight variables that change places from one to the next. `m` is the word and its
 * constant, `bc` what the round before found of b and c, and `ab` the same for the next. */
#define NUNI_SHA512_ROUND(a, b, c, d, e, f, g, h, ab, bc, m) do { \
        h += (m) + (~e & g) + (e & f) + (nuni_ror64(e, 14) ^ nuni_ror64(e, 18) ^ nuni_ror64(e, 41)); \
        d += h; \
        ab = a ^ b; \
        h += (b ^ (ab & bc)) + (nuni_ror64(a, 28) ^ nuni_ror64(a, 34) ^ nuni_ror64(a, 39)); \
    } while (0)

/* Four of them, with words from `m(i)` on. */
#define NUNI_SHA512_FOUR(a, b, c, d, e, f, g, h, m, i) do { \
        NUNI_SHA512_ROUND(a, b, c, d, e, f, g, h, ab, bc, m(i)); \
        NUNI_SHA512_ROUND(h, a, b, c, d, e, f, g, bc, ab, m(i + 1)); \
        NUNI_SHA512_ROUND(g, h, a, b, c, d, e, f, ab, bc, m(i + 2)); \
        NUNI_SHA512_ROUND(f, g, h, a, b, c, d, e, bc, ab, m(i + 3)); \
    } while (0)

static void nuni_sha512_plain(void *state, const uint8_t *p, size_t blocks) {
    uint64_t *s = state, w[80];
    for (; blocks--; p += 128) {
        for (int i = 0; i < 16; i++) w[i] = nuni_be64(p + 8 * i);
        for (int i = 16; i < 80; i++) {
            uint64_t x = w[i - 15], y = w[i - 2];
            w[i] = w[i - 16] + (nuni_ror64(x, 1) ^ nuni_ror64(x, 8) ^ x >> 7) + w[i - 7]
                   + (nuni_ror64(y, 19) ^ nuni_ror64(y, 61) ^ y >> 6);
        }
        uint64_t a = s[0], b = s[1], c = s[2], d = s[3], e = s[4], f = s[5], g = s[6], h = s[7], ab, bc = b ^ c;
#define NUNI_WORD(i) (nuni_sha512_k[i] + w[i])
        for (int i = 0; i < 80; i += 8) {
            NUNI_SHA512_FOUR(a, b, c, d, e, f, g, h, NUNI_WORD, i);
            NUNI_SHA512_FOUR(e, f, g, h, a, b, c, d, NUNI_WORD, i + 4);
        }
#undef NUNI_WORD
        s[0] += a, s[1] += b, s[2] += c, s[3] += d, s[4] += e, s[5] += f, s[6] += g, s[7] += h;
    }
    nuni_wipe(w, sizeof w);
}

#if defined(__x86_64__)
/* The same by the processor's instructions. SHA-1: four rounds at a time. */
__attribute__((target("sha,sse4.1,ssse3"))) static void nuni_sha1_fast(void *state, const uint8_t *p, size_t blocks) {
    uint32_t *s = state;
    const __m128i order = _mm_set_epi64x(0x0001020304050607, 0x08090a0b0c0d0e0f);
    __m128i abcd = _mm_shuffle_epi32(_mm_loadu_si128((const __m128i *)s), 0x1b);
    __m128i e = _mm_set_epi32((int)s[4], 0, 0, 0);
    for (; blocks--; p += 64) {
        __m128i w[4], abcd0 = abcd, e0 = e;
        /* `k` is the round's function, which has to be written in the instruction. */
#define NUNI_FOUR(i, k) do { \
            if (i < 4) w[i & 3] = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i *)(p + 16 * (i & 3))), order); \
            else w[i & 3] = _mm_sha1msg2_epu32(_mm_xor_si128(_mm_sha1msg1_epu32(w[i & 3], w[(i + 1) & 3]), w[(i + 2) & 3]), w[(i + 3) & 3]); \
            __m128i m = i == 0 ? _mm_add_epi32(e, w[0]) : _mm_sha1nexte_epu32(e, w[i & 3]); \
            e = abcd; \
            abcd = _mm_sha1rnds4_epu32(abcd, m, k); \
        } while (0)
#define NUNI_TWENTY(i, k) do { \
            NUNI_FOUR(i, k); NUNI_FOUR((i + 1), k); NUNI_FOUR((i + 2), k); NUNI_FOUR((i + 3), k); NUNI_FOUR((i + 4), k); \
        } while (0)
        NUNI_TWENTY(0, 0);
        NUNI_TWENTY(5, 1);
        NUNI_TWENTY(10, 2);
        NUNI_TWENTY(15, 3);
#undef NUNI_TWENTY
#undef NUNI_FOUR
        e = _mm_sha1nexte_epu32(e, e0);
        abcd = _mm_add_epi32(abcd, abcd0);
    }
    _mm_storeu_si128((__m128i *)s, _mm_shuffle_epi32(abcd, 0x1b));
    s[4] = (uint32_t)_mm_extract_epi32(e, 3);
}

__attribute__((target("sha,sse4.1,ssse3"))) static void nuni_sha256_fast(void *state, const uint8_t *p, size_t blocks) {
    uint32_t *s = state;
    const __m128i order = _mm_set_epi64x(0x0c0d0e0f08090a0b, 0x0405060700010203);
    __m128i t = _mm_shuffle_epi32(_mm_loadu_si128((const __m128i *)s), 0xb1);
    __m128i y = _mm_shuffle_epi32(_mm_loadu_si128((const __m128i *)(s + 4)), 0x1b);
    __m128i x = _mm_alignr_epi8(t, y, 8); /* ABEF */
    y = _mm_blend_epi16(y, t, 0xf0);      /* CDGH */
    for (; blocks--; p += 64) {
        __m128i w[4], x0 = x, y0 = y;
#pragma GCC unroll 16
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

/* The words of SHA-512 four at a time, between the rounds. */
__attribute__((target("avx2,bmi,bmi2"))) static void nuni_sha512_fast(void *state, const uint8_t *p, size_t blocks) {
    uint64_t *s = state, m[4] __attribute__((aligned(32)));
    const __m256i order = _mm256_broadcastsi128_si256(_mm_set_epi64x(0x08090a0b0c0d0e0f, 0x0001020304050607));
    uint64_t a = s[0], b = s[1], c = s[2], d = s[3], e = s[4], f = s[5], g = s[6], h = s[7], ab, bc = b ^ c;
#define NUNI_ROR(x, n) _mm256_or_si256(_mm256_srli_epi64(x, n), _mm256_slli_epi64(x, 64 - n))
#define NUNI_LATE(x) _mm256_xor_si256(_mm256_xor_si256(NUNI_ROR(x, 19), NUNI_ROR(x, 61)), _mm256_srli_epi64(x, 6))
    for (; blocks--; p += 128) {
        __m256i w[4];
#pragma GCC unroll 20
        for (int i = 0; i < 20; i++) {
            __m256i *now = &w[i & 3];
            if (i < 4) {
                *now = _mm256_shuffle_epi8(_mm256_loadu_si256((const __m256i *)(p + 32 * i)), order);
            } else {
                __m256i w1 = w[(i + 1) & 3], w2 = w[(i + 2) & 3], w3 = w[(i + 3) & 3];
                __m256i x = _mm256_alignr_epi8(_mm256_permute2x128_si256(*now, w1, 0x21), *now, 8);
                __m256i y = _mm256_alignr_epi8(_mm256_permute2x128_si256(w2, w3, 0x21), w2, 8);
                x = _mm256_xor_si256(_mm256_xor_si256(NUNI_ROR(x, 1), NUNI_ROR(x, 8)), _mm256_srli_epi64(x, 7));
                __m256i sum = _mm256_add_epi64(_mm256_add_epi64(*now, x), y);
                /* The last two of the four need the first two. The late part of zeros is zero. */
                __m256i two = _mm256_permute2x128_si256(w3, w3, 0x81);
                sum = _mm256_add_epi64(sum, NUNI_LATE(two));
                two = _mm256_permute2x128_si256(sum, sum, 0x08);
                *now = _mm256_add_epi64(sum, NUNI_LATE(two));
            }
            _mm256_store_si256((__m256i *)m, _mm256_add_epi64(*now, _mm256_loadu_si256((const __m256i *)(nuni_sha512_k + 4 * i))));
            /* Or gcc takes the words out of the wide register one by one, which is slower than from memory. */
            __asm__("" : "+m"(m));
#define NUNI_WORD(i) m[i]
            if (i % 2 == 0) NUNI_SHA512_FOUR(a, b, c, d, e, f, g, h, NUNI_WORD, 0);
            else NUNI_SHA512_FOUR(e, f, g, h, a, b, c, d, NUNI_WORD, 0);
#undef NUNI_WORD
        }
        a = s[0] += a, b = s[1] += b, c = s[2] += c, d = s[3] += d, e = s[4] += e, f = s[5] += f, g = s[6] += g, h = s[7] += h;
        bc = b ^ c;
    }
    nuni_wipe(m, sizeof m);
#undef NUNI_LATE
#undef NUNI_ROR
}
#endif

/* Which of them there are here: 1 for SHA-1 and SHA-256, 2 for SHA-512, 4 once that is known. */
static int nuni_sha_can(void) {
    static atomic_int known;
    int can = atomic_load_explicit(&known, memory_order_relaxed);
    if (can) return can;
    can = 4;
#if defined(__x86_64__)
    unsigned a, b, c, d;
    __builtin_cpu_init();
    if (__get_cpuid_count(7, 0, &a, &b, &c, &d) && b >> 29 & 1 && __builtin_cpu_supports("sse4.1")) can |= 1;
    /* This one also asks whether the system keeps the wide registers. */
    if (__builtin_cpu_supports("avx2") && __builtin_cpu_supports("bmi") && __builtin_cpu_supports("bmi2")) can |= 2;
#endif
    atomic_store_explicit(&known, can, memory_order_relaxed);
    return can;
}

/* Adds blocks to the state of the SHA of so many bits, 1 for SHA-1. */
static void nuni_sha_blocks(int bits, void *state, const uint8_t *p, size_t blocks) {
    nuni_sha_run *plain = bits == 1 ? nuni_sha1_plain : bits == 256 ? nuni_sha256_plain : nuni_sha512_plain, *run = plain;
#if defined(__x86_64__)
    if (nuni_sha_can() & (bits == 512 ? 2 : 1))
        run = bits == 1 ? nuni_sha1_fast : bits == 256 ? nuni_sha256_fast : nuni_sha512_fast;
#endif
#ifdef NUNI_CHECK
    uint64_t same[8];
    size_t size = bits == 1 ? 20 : (size_t)bits / 8;
    memcpy(same, state, size);
    plain(same, p, blocks);
    run(state, p, blocks);
    if (memcmp(same, state, size) != 0) nuni_internal("sha");
#else
    run(state, p, blocks);
#endif
}

/* A SHA under way, of 1, 256 or 512 bits, which goes on with more bytes. The state is of 32-bit words but for SHA-512. */
typedef struct {
    uint64_t state[8];
    int bits;
    uint64_t size;
    uint8_t rest[128];
} nuni_sha;

static nuni_sha nuni_sha_start(int bits) {
    static const uint32_t one[8] = {0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0};
    static const uint32_t two[8] = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
    static const uint64_t long_[8] = {0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
                                      0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179};
    nuni_sha h;
    h.bits = bits;
    h.size = 0;
    if (bits == 512) memcpy(h.state, long_, sizeof long_);
    else memcpy(h.state, bits == 1 ? one : two, sizeof two);
    return h;
}

static size_t nuni_sha_size(int bits) { return bits == 1 ? 20 : (size_t)bits / 8; }

static void nuni_sha_add(nuni_sha *h, const void *bytes, size_t n) {
    const uint8_t *p = bytes;
    size_t block = h->bits == 512 ? 128 : 64, held = h->size % block;
    h->size += n;
    if (held) {
        size_t k = n < block - held ? n : block - held;
        memcpy(h->rest + held, p, k);
        p += k, n -= k;
        if (held + k < block) return;
        nuni_sha_blocks(h->bits, h->state, h->rest, 1);
    }
    if (n >= block) nuni_sha_blocks(h->bits, h->state, p, n / block);
    if (n % block) memcpy(h->rest, p + n / block * block, n % block);
}

static void nuni_sha_end(nuni_sha *h, uint8_t *out) {
    /* A 1, zeros, and the size in bits, up to the end of a block. */
    size_t block = h->bits == 512 ? 128 : 64, held = h->size % block, last = block / 8;
    if (held + 1 + last > block) {
        h->rest[held] = 0x80;
        memset(h->rest + held + 1, 0, block - held - 1);
        nuni_sha_blocks(h->bits, h->state, h->rest, 1);
        memset(h->rest, 0, block);
    } else {
        h->rest[held] = 0x80;
        memset(h->rest + held + 1, 0, block - held - 1);
    }
    nuni_put_be32(h->rest + block - 8, (uint32_t)(h->size >> 29));
    nuni_put_be32(h->rest + block - 4, (uint32_t)h->size << 3);
    nuni_sha_blocks(h->bits, h->state, h->rest, 1);
    const uint32_t *words = (const uint32_t *)h->state;
    for (size_t i = 0; i < nuni_sha_size(h->bits) / 4; i++) {
        nuni_put_be32(out + 4 * i, h->bits == 512 ? (uint32_t)(h->state[i / 2] >> (i % 2 ? 0 : 32)) : words[i]);
    }
    nuni_wipe(h, sizeof *h);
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
        nuni_sha_end(&k, block);
    } else if (n) {
        memcpy(block, nuni_str_bytes(key), n);
    }
    for (int i = 0; i < 64; i++) block[i] ^= 0x36;
    nuni_sha_add(&h.inner, block, 64);
    for (int i = 0; i < 64; i++) block[i] ^= 0x36 ^ 0x5c;
    nuni_sha_add(&h.outer, block, 64);
    nuni_wipe(block, sizeof block);
    return h;
}

static void nuni_hmac_end(nuni_hmac *h, uint8_t *out) {
    nuni_sha_end(&h->inner, out);
    nuni_sha_add(&h->outer, out, 32);
    nuni_sha_end(&h->outer, out);
}

/* A hash under way as a string of a program's: with a key it is HMAC-SHA-256 (0), else a SHA. */
typedef struct {
    nuni_hmac h;
    int keyed;
} nuni_digest;

static nuni_digest nuni_digest_start(int64_t bits, nuni_w key) {
    nuni_digest d;
    d.keyed = bits == 0;
    if (d.keyed) d.h = nuni_hmac_start(key);
    else d.h.inner = nuni_sha_start((int)bits);
    return d;
}

static nuni_w nuni_digest_end(nuni_digest *d) {
    char *out;
    nuni_w made = nuni_str_new(d->keyed ? 32 : (int64_t)nuni_sha_size(d->h.inner.bits), &out);
    if (d->keyed) nuni_hmac_end(&d->h, (uint8_t *)out);
    else nuni_sha_end(&d->h.inner, (uint8_t *)out);
    return made;
}

/* The hash of all there is: SHA-1 (1), SHA-256 (256), SHA-512 (512), or with a key (0). */
static nuni_w nuni_crypto_hash(int64_t bits, nuni_w key, nuni_w bytes) {
    const char *p = nuni_str_bytes(bytes);
    size_t n = (size_t)nuni_str_len(bytes);
    char *out;
    nuni_w made = nuni_str_new(bits ? (int64_t)nuni_sha_size((int)bits) : 32, &out);
    if (bits) {
        nuni_sha h = nuni_sha_start((int)bits);
        nuni_sha_add(&h, p, n);
        nuni_sha_end(&h, (uint8_t *)out);
    } else {
        nuni_hmac h = nuni_hmac_start(key);
        nuni_sha_add(&h.inner, p, n);
        nuni_hmac_end(&h, (uint8_t *)out);
    }
    return made;
}

/* The same in parts. */
static nuni_w nuni_crypto_begin(int64_t bits, nuni_w key) {
    char *out;
    nuni_w made = nuni_str_new(sizeof(nuni_digest), &out);
    *(nuni_digest *)out = nuni_digest_start(bits, key);
    return made;
}

/* Changes `state` if nobody else has it. */
static nuni_w nuni_crypto_add(nuni_w state, nuni_w bytes) {
    if (!nuni_unique(state)) {
        nuni_w own = nuni_str_of(nuni_str_bytes(state), nuni_str_len(state));
        nuni_drop(state);
        state = own;
    }
    nuni_sha_add(&((nuni_digest *)(NUNI_F(state) + 1))->h.inner, nuni_str_bytes(bytes), (size_t)nuni_str_len(bytes));
    nuni_drop(bytes);
    return state;
}

static nuni_w nuni_crypto_end(nuni_w state) {
    nuni_digest d;
    memcpy(&d, nuni_str_bytes(state), sizeof d);
    return nuni_digest_end(&d);
}

/* PBKDF2 with HMAC-SHA-256: `length` bytes, after at least one round. */
static nuni_w nuni_crypto_pbkdf2(nuni_w password, nuni_w salt, int64_t rounds, int64_t length) {
    char *out;
    if (length < 0) length = 0;
    nuni_w made = nuni_str_new(length, &out);
    nuni_hmac keyed = nuni_hmac_start(password);
    /* From the second round on each hash is of 32 bytes after the key's block, so it is one block, whose end stays. */
    uint8_t number[4], sum[32], block[64] = {[32] = 0x80, [62] = 768 >> 8, [63] = 768 & 255};
    uint32_t part = 0;
    for (int64_t at = 0; at < length; at += 32) {
        nuni_put_be32(number, ++part);
        nuni_hmac h = keyed;
        nuni_sha_add(&h.inner, nuni_str_bytes(salt), (size_t)nuni_str_len(salt));
        nuni_sha_add(&h.inner, number, 4);
        nuni_hmac_end(&h, block);
        memcpy(sum, block, 32);
        for (int64_t i = 1; i < rounds; i++) {
            for (int side = 0; side < 2; side++) {
                uint32_t state[8];
                memcpy(state, side ? keyed.outer.state : keyed.inner.state, sizeof state);
                nuni_sha_blocks(256, state, block, 1);
                for (int k = 0; k < 8; k++) nuni_put_be32(block + 4 * k, state[k]);
            }
            for (int k = 0; k < 32; k++) sum[k] ^= block[k];
        }
        memcpy(out + at, sum, (size_t)(length - at < 32 ? length - at : 32));
    }
    nuni_wipe(&keyed, sizeof keyed);
    nuni_wipe(block, sizeof block);
    nuni_wipe(sum, sizeof sum);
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
    nuni_wipe(hash, sizeof hash);
    return differ == 0;
}

/* Hashes a password if `hash` is "", or checks it against `hash`. */
static int64_t nuni_crypto_password(nuni_w hash, nuni_w password, nuni_w then) {
    return nuni_host_job(nuni_str_len(hash) ? NUNI_CHECK_PASSWORD : NUNI_HASH_PASSWORD, hash, password, then);
}
