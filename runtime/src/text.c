/* Bytes as text: base 16 and base 64 (library/core/src/Bytes.nuni). Reading gives no text for what is none. */

static nuni_w nuni_bytes_to_hex(nuni_w s) {
    static const char digits[] = "0123456789abcdef";
    const unsigned char *b = (const unsigned char *)nuni_str_bytes(s);
    int64_t n = nuni_str_len(s);
    if (n == 0) return nuni_no_text();
    char *to;
    nuni_w text = nuni_str_new(2 * n, &to);
    for (int64_t i = 0; i < n; i++) {
        to[2 * i] = digits[b[i] >> 4];
        to[2 * i + 1] = digits[b[i] & 15];
    }
    return text;
}

/* The value of a digit, or 255. */
static inline unsigned char nuni_hex_digit(unsigned char c) {
    unsigned char digit = (unsigned char)(c - '0'), letter = (unsigned char)((c | 32) - 'a');
    return digit < 10 ? digit : letter < 6 ? (unsigned char)(letter + 10) : 255;
}

static nuni_w nuni_bytes_from_hex(nuni_w s) {
    const unsigned char *b = (const unsigned char *)nuni_str_bytes(s);
    int64_t n = nuni_str_len(s);
    if (n == 0 || n % 2 != 0) return nuni_no_text();
    char *to;
    nuni_w text = nuni_str_new(n / 2, &to);
    unsigned char bad = 0;
    for (int64_t i = 0; i < n / 2; i++) {
        unsigned char high = nuni_hex_digit(b[2 * i]), low = nuni_hex_digit(b[2 * i + 1]);
        bad |= high | low;
        to[i] = (char)(high << 4 | low);
    }
    if (bad < 16) return text;
    nuni_drop(text);
    return nuni_no_text();
}

/* `url`: with `-` and `_`, and nothing to fill it up. */
static nuni_w nuni_bytes_to_base64(int64_t url, nuni_w s) {
    const char *digits = url ? "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
                             : "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const unsigned char *b = (const unsigned char *)nuni_str_bytes(s);
    int64_t n = nuni_str_len(s), rest = n % 3, whole = n - rest;
    if (n == 0) return nuni_no_text();
    char *to;
    nuni_w text = nuni_str_new(whole / 3 * 4 + (rest == 0 ? 0 : url ? rest + 1 : 4), &to);
    for (int64_t i = 0; i < whole; i += 3, to += 4) {
        uint32_t three = (uint32_t)b[i] << 16 | (uint32_t)b[i + 1] << 8 | b[i + 2];
        to[0] = digits[three >> 18];
        to[1] = digits[three >> 12 & 63];
        to[2] = digits[three >> 6 & 63];
        to[3] = digits[three & 63];
    }
    if (rest) {
        uint32_t last = (uint32_t)b[whole] << 16 | (rest == 2 ? (uint32_t)b[whole + 1] << 8 : 0);
        to[0] = digits[last >> 18];
        to[1] = digits[last >> 12 & 63];
        if (rest == 2) to[2] = digits[last >> 6 & 63];
        else if (!url) to[2] = '=';
        if (!url) to[3] = '=';
    }
    return text;
}

/* The value of each digit of both alphabets, and 255 for what is none. */
#define X 255
static const unsigned char nuni_base64_digits[256] = {
    X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,
    X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  62, X,  62, X,  63, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, X,  X,  X,  X,  X,  X,
    X,  0,  1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, X,  X,  X,  X,  63,
    X,  26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, X,  X,  X,  X,  X,
    X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,
    X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,
    X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,
    X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,  X,
};
#undef X

/* Of either alphabet, filled up with `=` or not. Bits that are left over have to be 0, so that no two texts are the same bytes. */
static nuni_w nuni_bytes_from_base64(nuni_w s) {
    const unsigned char *b = (const unsigned char *)nuni_str_bytes(s), *d = nuni_base64_digits;
    int64_t n = nuni_str_len(s);
    if (n % 4 == 0 && n > 0 && b[n - 1] == '=') n -= b[n - 2] == '=' ? 2 : 1;
    int64_t rest = n % 4, whole = n - rest;
    if (n == 0 || rest == 1) return nuni_no_text();
    char *to;
    nuni_w text = nuni_str_new(whole / 4 * 3 + (rest ? rest - 1 : 0), &to);
    unsigned bad = 0;
    for (int64_t i = 0; i < whole; i += 4, to += 3) {
        unsigned char one = d[b[i]], two = d[b[i + 1]], three = d[b[i + 2]], four = d[b[i + 3]];
        bad |= one | two | three | four;
        to[0] = (char)(one << 2 | two >> 4);
        to[1] = (char)(two << 4 | three >> 2);
        to[2] = (char)(three << 6 | four);
    }
    if (rest) {
        unsigned char one = d[b[whole]], two = d[b[whole + 1]], three = rest == 3 ? d[b[whole + 2]] : 0;
        bad |= one | two | three | (rest == 3 ? (three & 3u) << 6 : (two & 15u) << 6);
        to[0] = (char)(one << 2 | two >> 4);
        if (rest == 3) to[1] = (char)(two << 4 | three >> 2);
    }
    if (bad < 64) return text;
    nuni_drop(text);
    return nuni_no_text();
}
