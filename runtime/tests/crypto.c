/* The hashes of texts of each length around the ends of their blocks. All of one kind are taken together into one number,
 * and `.out` has what Python makes of the same:
 *
 *     import hashlib, hmac
 *     def text(n, k): return bytes((i * 7 + n * k + (i >> 3)) & 255 for i in range(n))
 *     def all_(hashes):
 *         x = 0xcbf29ce484222325
 *         for h in hashes:
 *             for b in h: x = (x ^ b) * 0x100000001b3 % 2**64
 *         return "%016x" % x
 *     for name in ["sha1", "sha256", "sha512"]: print(name, all_(hashlib.new(name, text(n, 1)).digest() for n in range(400)))
 *     print("hmac", all_(hmac.digest(text(k, 3), text(n, 1), "sha256") for k in range(140) for n in range(0, 140, 9)))
 *     print("pbkdf2", all_(hashlib.pbkdf2_hmac("sha256", text(n, 3), text(n // 2, 1), 1 + n % 5, 1 + n) for n in range(100)))
 */
#include <inttypes.h>

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static nuni_w text(int n, int k) {
    char *to;
    nuni_w s = nuni_str_new(n, &to);
    for (int i = 0; i < n; i++) to[i] = (char)(i * 7 + n * k + (i >> 3));
    return s;
}

static uint64_t all = 0;
static void with(nuni_w hash) {
    for (int64_t i = 0; i < nuni_str_len(hash); i++) all = (all ^ (unsigned char)nuni_str_bytes(hash)[i]) * UINT64_C(0x100000001b3);
}

static void begin(void) { all = UINT64_C(0xcbf29ce484222325); }

/* The same in three parts, of which the first is gone on with twice. */
static void in_parts(int64_t bits, nuni_w key, nuni_w s, nuni_w whole) {
    int64_t n = nuni_str_len(s);
    for (int64_t cut = 0; cut <= n; cut += 1 + n / 7) {
        nuni_w first = nuni_crypto_add(nuni_crypto_begin(bits, key), nuni_str_of(nuni_str_bytes(s), cut));
        nuni_dup(first);
        nuni_w other = nuni_crypto_add(first, nuni_str_of("other", 5));
        int64_t middle = cut + (n - cut) / 2;
        nuni_w state = nuni_crypto_add(first, nuni_str_of(nuni_str_bytes(s) + cut, middle - cut));
        state = nuni_crypto_add(state, nuni_str_of(nuni_str_bytes(s) + middle, n - middle));
        nuni_w hash = nuni_crypto_end(state), again = nuni_crypto_end(state);
        expect(nuni_crypto_equal(hash, whole) && nuni_crypto_equal(again, whole), "a hash in parts");
        nuni_drop(again);
        nuni_drop(hash);
        nuni_drop(state);
        nuni_drop(other);
    }
}

static void nuni_program(void) {
    nuni_w none = nuni_str_of("", 0);
    const int64_t kinds[] = {1, 256, 512};
    for (int k = 0; k < 3; k++) {
        begin();
        for (int n = 0; n < 400; n++) {
            nuni_w s = text(n, 1), hash = nuni_crypto_hash(kinds[k], none, s);
            with(hash);
            in_parts(kinds[k], none, s, hash);
            nuni_drop(hash);
            nuni_drop(s);
        }
        printf("sha%d %016" PRIx64 "\n", (int)kinds[k], all);
    }
    begin();
    for (int k = 0; k < 140; k++) {
        for (int n = 0; n < 140; n += 9) {
            nuni_w key = text(k, 3), s = text(n, 1), hash = nuni_crypto_hash(0, key, s);
            with(hash);
            in_parts(0, key, s, hash);
            nuni_drop(hash);
            nuni_drop(s);
            nuni_drop(key);
        }
    }
    printf("hmac %016" PRIx64 "\n", all);
    begin();
    for (int n = 0; n < 100; n++) {
        nuni_w password = text(n, 3), salt = text(n / 2, 1), made = nuni_crypto_pbkdf2(password, salt, 1 + n % 5, 1 + n);
        with(made);
        nuni_drop(made);
        nuni_drop(salt);
        nuni_drop(password);
    }
    printf("pbkdf2 %016" PRIx64 "\n", all);

    /* Equal only with the same length and each byte the same. */
    for (int n = 1; n < 40; n++) {
        nuni_w a = text(n, 1), shorter = nuni_str_of(nuni_str_bytes(a), n - 1);
        expect(nuni_crypto_equal(a, a) && !nuni_crypto_equal(a, shorter) && !nuni_crypto_equal(shorter, a), "equal");
        for (int i = 0; i < n; i++) {
            nuni_w b = nuni_str_of(nuni_str_bytes(a), n);
            ((char *)(NUNI_F(b) + 1))[i] ^= (char)(1 << i % 8);
            expect(!nuni_crypto_equal(a, b), "one bit is another");
            nuni_drop(b);
        }
        nuni_drop(shorter);
        nuni_drop(a);
    }

    /* What a password's hash is written with: each length there and back, and what is no such text. */
    uint8_t bytes[80], back[80];
    char line[120];
    for (size_t n = 1; n <= 70; n++) {
        for (size_t i = 0; i < n; i++) bytes[i] = (uint8_t)(i * 37 + n);
        char *end = nuni_base64_put(line, bytes, n);
        *end = 0;
        size_t read = nuni_base64_get(back, line, end);
        expect(n > NUNI_ARGON_MOST_BYTES ? read == 0 : read == n && memcmp(bytes, back, n) == 0, "base 64 of a password's hash");
        line[n / 2] = '-';
        expect(nuni_base64_get(back, line, end) == 0, "a digit that is none");
    }
    expect(nuni_base64_get(back, line, line) == 0, "no digits");
    strcpy(line, "AB");
    expect(nuni_base64_get(back, line, line + 2) == 0, "bits that are left over");
    nuni_drop(none);
    printf("%zu left\n", nuni_live_objects());
}
