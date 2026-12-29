/* Bytes as base 16 and base 64 against the plainest way to write them, and what is no such text. */
#include <ctype.h>

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static uint64_t seed = 11;
static uint32_t rnd(uint32_t n) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return (uint32_t)(seed >> 33) % n;
}

static int is(nuni_w s, const char *b, size_t n) {
    return (size_t)nuni_str_len(s) == n && memcmp(nuni_str_bytes(s), b, n) == 0;
}

/* Bit by bit: six for a digit. */
static size_t plain64(const unsigned char *b, size_t n, int url, char *to) {
    const char *digits = url ? "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
                             : "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    size_t used = 0;
    for (size_t bit = 0; bit < 8 * n; bit += 6) {
        int digit = 0;
        for (size_t k = bit; k < bit + 6; k++) digit = digit << 1 | (k < 8 * n ? b[k / 8] >> (7 - k % 8) & 1 : 0);
        to[used++] = digits[digit];
    }
    while (!url && used % 4) to[used++] = '=';
    return used;
}

static void there_and_back(const unsigned char *b, size_t n) {
    char want[1200];
    nuni_w s = nuni_str_of((const char *)b, (int64_t)n);
    for (size_t i = 0; i < n; i++) snprintf(want + 2 * i, 3, "%02x", b[i]);
    nuni_w hex = nuni_bytes_to_hex(s), back = nuni_bytes_from_hex(hex);
    expect(is(hex, want, 2 * n) && is(back, (const char *)b, n), "base 16");
    nuni_drop(back);
    for (size_t i = 0; i < 2 * n; i++) want[i] = (char)toupper(want[i]);
    nuni_w upper = nuni_str_of(want, (int64_t)(2 * n));
    back = nuni_bytes_from_hex(upper);
    expect(is(back, (const char *)b, n), "base 16 in capital letters");
    nuni_drop(back);
    nuni_drop(upper);
    nuni_drop(hex);
    for (int url = 0; url < 2; url++) {
        size_t used = plain64(b, n, url, want);
        nuni_w text = nuni_bytes_to_base64(url, s);
        expect(is(text, want, used), "base 64");
        back = nuni_bytes_from_base64(text);
        expect(is(back, (const char *)b, n), "base 64 and back");
        nuni_drop(back);
        nuni_drop(text);
    }
    nuni_drop(s);
}

/* Any text that is read as bytes is one of the four ways to write these: no two others mean the same. */
static void only_what_is_written(void) {
    static const char some[] = "AAAQgw/-+_9=z= \n";
    char b[16], want[64];
    size_t n = rnd(sizeof b), read = 0;
    for (size_t i = 0; i < n; i++) b[i] = some[rnd(sizeof some - 1)];
    nuni_w s = nuni_str_of(b, (int64_t)n), bytes = nuni_bytes_from_base64(s);
    if ((read = (size_t)nuni_str_len(bytes)) > 0) {
        for (size_t i = 0; i < n; i++) b[i] = b[i] == '-' ? '+' : b[i] == '_' ? '/' : b[i];
        size_t used = plain64((const unsigned char *)nuni_str_bytes(bytes), read, 0, want), bare = used;
        while (want[bare - 1] == '=') bare--;
        expect((n == used || n == bare) && memcmp(b, want, n) == 0, "two texts for the same bytes");
    }
    nuni_drop(bytes);
    nuni_drop(s);
}

/* One digit that is none, at each place. */
static void one_is_wrong(size_t n) {
    char b[80];
    for (int c = 0; c < 256; c++) {
        int hex = isxdigit(c) != 0, digit = isalnum(c) || c == '+' || c == '/' || c == '-' || c == '_';
        if (c > 127) hex = digit = 0;
        for (size_t at = 0; at < n; at++) {
            memset(b, 'A', n);
            b[at] = (char)c;
            nuni_w s = nuni_str_of(b, (int64_t)n), read = nuni_bytes_from_hex(s);
            expect((nuni_str_len(read) != 0) == hex, "a digit of base 16");
            nuni_drop(read);
            read = nuni_bytes_from_base64(s);
            /* At the end it can fill the text up. */
            if (!(c == '=' && at == n - 1)) expect((nuni_str_len(read) != 0) == digit, "a digit of base 64");
            nuni_drop(read);
            nuni_drop(s);
        }
    }
}

static void nuni_program(void) {
    unsigned char b[300];
    for (int i = 0; i < 256; i++) b[i] = (unsigned char)i;
    there_and_back(b, 256);
    for (size_t n = 1; n < 260; n++) {
        for (size_t i = 0; i < n; i++) b[i] = (unsigned char)rnd(256);
        there_and_back(b, n);
    }
    for (int i = 0; i < 200000; i++) only_what_is_written();
    one_is_wrong(8);
    nuni_w odd = nuni_str_of("abc", 3), none = nuni_bytes_from_hex(odd);
    expect(nuni_str_len(none) == 0, "half of a byte");
    nuni_drop(none);
    nuni_drop(odd);
    printf("%zu left\n", nuni_live_objects());
}
