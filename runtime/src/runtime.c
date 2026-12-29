/* The constructor tag of a pointer-like union value. */
static int64_t nuni_tag(nuni_w v) {
    return (v & 1) ? (int64_t)(v >> 1) : ((nuni_hdr *)v)->tag;
}

/* The tag of a value of a union whose only constructor with fields is `k`: no load. */
static inline int64_t nuni_tag_or(nuni_w v, int64_t k) { return (v & 1) ? (int64_t)(v >> 1) : k; }

/* A C truth value as a `Bool`. */
static int64_t nuni_bool(int c) { return c ? NUNI_TRUE : NUNI_FALSE; }

/* Unsigned arithmetic gives the low 64 bits without signed overflow. */
static int64_t nuni_add(int64_t a, int64_t b) { return (int64_t)((uint64_t)a + (uint64_t)b); }
static int64_t nuni_sub(int64_t a, int64_t b) { return (int64_t)((uint64_t)a - (uint64_t)b); }
static int64_t nuni_mul(int64_t a, int64_t b) { return (int64_t)((uint64_t)a * (uint64_t)b); }
static int64_t nuni_negate(int64_t a) { return nuni_sub(0, a); }

/* C truncates toward zero. Both division and remainder must avoid INT64_MIN / -1. */
static int64_t nuni_div(int64_t a, int64_t b) {
    if (__builtin_expect(b == 0, 0)) nuni_trap("division-by-zero", 11);
    return b == -1 ? nuni_negate(a) : a / b;
}

static int64_t nuni_remainder_by(int64_t m, int64_t x) {
    if (__builtin_expect(m == 0, 0)) nuni_trap("division-by-zero", 11);
    return m == -1 ? 0 : x % m;
}

static int64_t nuni_mod_by(int64_t m, int64_t x) {
    int64_t r = nuni_remainder_by(m, x);
    return (r > 0 && m < 0) || (r < 0 && m > 0) ? r + m : r;
}

static int64_t nuni_pow(int64_t b, int64_t n) {
    if (n < 0) return b == 1 || b == -1 ? ((n & 1) ? b : 1) : 0;
    int64_t r = 1;
    for (; n; n >>= 1) {
        if (n & 1) r = nuni_mul(r, b);
        b = nuni_mul(b, b);
    }
    return r;
}

/* Shifts use the low six count bits. GCC and Clang right-shift signed
 * integers arithmetically. Left shift unsigned bits to avoid overflow. */
static int64_t nuni_bit_and(int64_t a, int64_t b) { return a & b; }
static int64_t nuni_bit_or(int64_t a, int64_t b) { return a | b; }
static int64_t nuni_bit_xor(int64_t a, int64_t b) { return a ^ b; }
static int64_t nuni_complement(int64_t x) { return ~x; }
static int64_t nuni_shift_left(int64_t n, int64_t x) { return (int64_t)((uint64_t)x << (n & 63)); }
static int64_t nuni_shift_right(int64_t n, int64_t x) { return x >> (n & 63); }
static int64_t nuni_shift_right_logical(int64_t n, int64_t x) { return (int64_t)((uint64_t)x >> (n & 63)); }

/* IEEE 754 binary64, compiled without contraction (-ffp-contract=off). */
static double nuni_float_add(double a, double b) { return a + b; }
static double nuni_float_sub(double a, double b) { return a - b; }
static double nuni_float_mul(double a, double b) { return a * b; }
static double nuni_float_div(double a, double b) { return a / b; }
static double nuni_float_negate(double a) { return -a; }
static double nuni_sqrt(double a) { return sqrt(a); }
static double nuni_log(double a) { return log(a); }
static double nuni_cos(double a) { return cos(a); }
static double nuni_sin(double a) { return sin(a); }
static double nuni_tan(double a) { return tan(a); }
static double nuni_acos(double a) { return acos(a); }
static double nuni_asin(double a) { return asin(a); }
static double nuni_atan(double a) { return atan(a); }
static double nuni_atan2(double y, double x) { return atan2(y, x); }
static int64_t nuni_is_nan(double x) { return nuni_bool(isnan(x)); }
static int64_t nuni_is_infinite(double x) { return nuni_bool(isinf(x)); }
static double nuni_to_float(int64_t a) { return (double)a; }
static double nuni_float_pow(double a, double b) {
    /* libm treats 1 ^ NaN and (+/-1) ^ infinity as 1. Math.pow returns NaN. */
    return fabs(a) == 1 && !isfinite(b) ? NAN : pow(a, b);
}

/* Check the range before the cast: an out-of-range conversion is undefined. */
static int64_t nuni_int_of(double x) {
    if (isnan(x)) return 0;
    if (x >= 0x1p63) return INT64_MAX;
    if (x <= -0x1p63) return INT64_MIN;
    return (int64_t)x;
}

static int64_t nuni_round(double a) {
    /* Correct negative half ties without rounding the input of round(). */
    double r = round(a);
    return nuni_int_of(a < 0 && a - r == 0.5 ? r + 1 : r);
}
static int64_t nuni_floor(double a) { return nuni_int_of(floor(a)); }
static int64_t nuni_ceiling(double a) { return nuni_int_of(ceil(a)); }
static int64_t nuni_truncate(double a) { return nuni_int_of(a); }

/* One order of all: that of the numbers, 0 being -0, and NaN itself and after them. Each test is without a branch, and a
   `switch` on one answer needs only its own. */
static int64_t nuni_float_eq(double a, double b) { return nuni_bool((a == b) | ((a != a) & (b != b))); }
static inline int nuni_float_before(double a, double b) {
    /* Beside a number that is known it is one test. */
    if (__builtin_constant_p(b) && b == b) return a < b;
    if (__builtin_constant_p(a) && a == a) return !(a >= b);
    return (a < b) | ((a == a) & (b != b));
}
static int64_t nuni_float_compare(double a, double b) {
    return nuni_float_before(a, b) ? NUNI_LT : nuni_float_before(b, a) ? NUNI_GT : NUNI_EQ;
}

static int64_t nuni_not(int64_t a) { return nuni_bool(a != NUNI_TRUE); }
static int64_t nuni_and(int64_t a, int64_t b) { return nuni_bool(a == NUNI_TRUE && b == NUNI_TRUE); }
static int64_t nuni_or(int64_t a, int64_t b) { return nuni_bool(a == NUNI_TRUE || b == NUNI_TRUE); }
static int64_t nuni_xor(int64_t a, int64_t b) { return nuni_bool(a != b); }
static int64_t nuni_int_eq(int64_t a, int64_t b) { return nuni_bool(a == b); }
static int64_t nuni_int_compare(int64_t a, int64_t b) { return a < b ? NUNI_LT : a == b ? NUNI_EQ : NUNI_GT; }

/* A value as itself: a `Char` is its scalar value. */
static int64_t nuni_same(int64_t a) { return a; }

/* Strings. */

static int64_t nuni_str_len(nuni_w s) { return (int64_t)NUNI_F(s)[0]; }
static inline const char *nuni_str_bytes(nuni_w s) {
    if (__builtin_expect(NUNI_H(s)->kind == NUNI_SLICE, 0)) return (const char *)NUNI_F(s)[2];
    return (const char *)(NUNI_F(s) + 1);
}

static inline nuni_w nuni_str_new(int64_t len, char **bytes) {
    nuni_w s = nuni_obj(NUNI_STRING, 0, 0, 1 + ((size_t)len + 7) / 8);
    NUNI_F(s)[0] = (nuni_w)len;
    *bytes = (char *)(NUNI_F(s) + 1);
    return s;
}

/* What a dictionary finds its keys by. As Prim::hash_int, Prim::hash_mix and Prim::hash in the
 * compiler. */
static inline int64_t nuni_int_hash(int64_t n) {
    uint64_t mixed = (uint64_t)n * UINT64_C(0x9e3779b97f4a7c15);
    return (int64_t)((mixed ^ mixed >> 32) << 32);
}

static inline int64_t nuni_hash_mix(int64_t a, int64_t b) {
    unsigned __int128 wide = (unsigned __int128)(uint64_t)(a ^ b) * UINT64_C(0x9e3779b97f4a7c15);
    return (int64_t)((uint64_t)wide ^ (uint64_t)(wide >> 64));
}

static inline int64_t nuni_float_hash(double x) {
    int64_t bits;
    x = x == x ? x + 0.0 : NAN; /* -0 is equal to 0, and all NaNs are */
    memcpy(&bits, &x, 8);
    return nuni_hash_mix(bits, 0);
}

static int64_t nuni_str_hash(nuni_w s) {
    const char *p = nuni_str_bytes(s);
    size_t n = (size_t)nuni_str_len(s), at = 0;
    int64_t h = (int64_t)(n ^ UINT64_C(0x2545f4914f6cdd1d)), w = 0;
    for (; n - at > 8; at += 8) {
        memcpy(&w, p + at, 8);
        h = nuni_hash_mix(h, w);
    }
    w = 0;
    if (n >= 8) memcpy(&w, p + n - 8, 8);
    else if (n >= 4) {
        uint32_t a, b;
        memcpy(&a, p, 4);
        memcpy(&b, p + n - 4, 4);
        w = (int64_t)((uint64_t)a << 32 | b);
    } else if (n) w = (int64_t)((uint64_t)(uint8_t)p[0] << 16 | (uint64_t)(uint8_t)p[n / 2] << 8 | (uint8_t)p[n - 1]);
    return nuni_hash_mix(nuni_hash_mix(h, w), 0);
}

/* Inline short keys (8..16 bytes) using their overlapping first and last
 * words. Big-endian word order agrees with lexicographic byte order. */
static inline int nuni_str_cmp_bytes(nuni_w a, nuni_w b, size_t n) {
    const char *x = nuni_str_bytes(a), *y = nuni_str_bytes(b);
    if (n >= 8 && n <= 16) {
        uint64_t first, second;
        memcpy(&first, x, 8);
        memcpy(&second, y, 8);
        if (first == second) {
            memcpy(&first, x + (n - 8), 8);
            memcpy(&second, y + (n - 8), 8);
        }
        first = __builtin_bswap64(first);
        second = __builtin_bswap64(second);
        return (first > second) - (first < second);
    }
    if (n < 8) {
        for (size_t i = 0; i < n; i++)
            if (x[i] != y[i]) return (unsigned char)x[i] - (unsigned char)y[i];
        return 0;
    }
    return memcmp(x, y, n);
}

static int64_t nuni_str_eq(nuni_w a, nuni_w b) {
    int64_t n = nuni_str_len(a);
    return nuni_bool(n == nuni_str_len(b) && nuni_str_cmp_bytes(a, b, (size_t)n) == 0);
}

/* Bytewise, so by scalar value. */
static int64_t nuni_str_compare(nuni_w a, nuni_w b) {
    int64_t m = nuni_str_len(a), n = nuni_str_len(b);
    int c = nuni_str_cmp_bytes(a, b, (size_t)(m < n ? m : n));
    if (c != 0) return c < 0 ? NUNI_LT : NUNI_GT;
    return (m >= n) + (m > n);
}

static inline void nuni_str_copy(char *dest, nuni_w s, size_t n) {
    const char *src = nuni_str_bytes(s);
    if (n == 1) {
        *dest = *src;
    } else if (n >= 4 && n <= 7) {
        memcpy(dest, src, 4);
        memcpy(dest + n - 4, src + n - 4, 4);
    } else if (n >= 8 && n <= 16) {
        memcpy(dest, src, 8);
        memcpy(dest + (n - 8), src + (n - 8), 8);
    } else {
        memcpy(dest, src, n);
    }
}

/* A nonzero tag on a flat string stores log2(capacity). Slices and
 * exact-size strings have tag zero. Consume s, keeping its prefix. */
static __attribute__((noinline)) nuni_w nuni_str_grow(nuni_w s, size_t need) {
    /* When the prefix is shared, avoid reserving slack for what is often
     * a one-off join. If the result becomes an accumulator, the next
     * append will see a unique prefix and start geometric growth. */
    if (!nuni_unique(s)) {
        char *dest;
        nuni_w result = nuni_str_new((int64_t)need, &dest);
        nuni_str_copy(dest, s, (size_t)nuni_str_len(s));
        nuni_unshare(s);
        return result;
    }
    if (need > ((size_t)1 << 62)) nuni_out_of_memory();
    unsigned shift = need <= 8 ? 3 : 64 - __builtin_clzll(need - 1);
    if (NUNI_LARGE(NUNI_H(s)) && NUNI_H(s)->kind == NUNI_STRING) {
        nuni_w next = nuni_resize_buffer(s, 2 * sizeof(nuni_w) + ((size_t)1 << shift));
        NUNI_H(next)->tag = (uint8_t)shift;
        return next;
    }
    nuni_w next = nuni_obj(NUNI_STRING, (uint8_t)shift, 0, 1 + ((size_t)1 << (shift - 3)));
    nuni_str_copy((char *)(NUNI_F(next) + 1), s, (size_t)nuni_str_len(s));
    nuni_drop(s);
    return next;
}

/* Keep the common append within the caller. Growth alone needs a call. */
static inline nuni_w nuni_str_reserve(nuni_w s, size_t need) {
    unsigned shift = NUNI_H(s)->tag;
    if (shift && need <= ((size_t)1 << shift) && nuni_unique(s)) return s;
    return nuni_str_grow(s, need);
}

/* Consume both references. If b aliases a or holds a view of it, the
 * count on a prevents reuse until after b has been copied. */
static nuni_w nuni_str_append(nuni_w a, nuni_w b) {
    size_t m = (size_t)nuni_str_len(a), n = (size_t)nuni_str_len(b);
    if (m > INT64_MAX - n) nuni_out_of_memory();
    if (!n) { nuni_drop(b); return a; }
    if (!m) { nuni_drop(a); return b; }
    nuni_w s = nuni_str_reserve(a, m + n);
    nuni_str_copy((char *)(NUNI_F(s) + 1) + m, b, n);
    NUNI_F(s)[0] = m + n;
    nuni_drop(b);
    return s;
}

/* A string of the `n` bytes at `b`. */
static nuni_w nuni_str_of(const char *b, int64_t n) {
    char *bytes;
    nuni_w s = nuni_str_new(n, &bytes);
    memcpy(bytes, b, (size_t)n);
    return s;
}

/* `String.repeat n s`: what is written so far is copied after itself, at most doubling. */
static nuni_w nuni_str_repeat(int64_t n, nuni_w s) {
    int64_t len = nuni_str_len(s), total;
    if (n < 0) n = 0;
    if (__builtin_mul_overflow(n, len, &total)) nuni_out_of_memory();
    char *to;
    nuni_w result = nuni_str_new(total, &to);
    if (total == 0) return result;
    memcpy(to, nuni_str_bytes(s), (size_t)len);
    for (int64_t done = len; done < total;) {
        int64_t more = done < total - done ? done : total - done;
        memcpy(to + done, to, (size_t)more);
        done += more;
    }
    return result;
}

/* Views retain the original flat buffer, never another view. Copy tiny
 * pieces and those that would keep more than four times their size alive.
 * Walking successive suffixes then copies a geometric series of bytes. */
static nuni_w nuni_str_piece(nuni_w s, int64_t start, int64_t end) {
    int64_t len = end - start;
    if (len == nuni_str_len(s)) {
        nuni_dup(s);
        return s;
    }
    const char *bytes = nuni_str_bytes(s) + start;
    nuni_w root = NUNI_H(s)->kind == NUNI_SLICE ? NUNI_F(s)[1] : s;
    if (len <= 32 || len < nuni_str_len(root) / 4) return nuni_str_of(bytes, len);
    nuni_w view = nuni_obj(NUNI_SLICE, 0, 0, 3);
    nuni_dup(root);
    NUNI_F(view)[0] = (nuni_w)len;
    NUNI_F(view)[1] = root;
    NUNI_F(view)[2] = (nuni_w)bytes;
    return view;
}

/* Every string is UTF-8 (eval.string.utf8): its `Char`s are its scalar values, each starting at a
 * byte that is not a continuation byte (10xxxxxx). */

static int nuni_utf8_starts(char c) { return ((unsigned char)c & 0xC0) != 0x80; }

/* The scalar value encoded at `b`. */
static int64_t nuni_utf8_decode(const char *b) {
    const unsigned char *u = (const unsigned char *)b;
    if (__builtin_expect(u[0] < 0x80, 1)) return u[0];
    if (u[0] < 0xE0) return (int64_t)(u[0] & 0x1F) << 6 | (u[1] & 0x3F);
    if (u[0] < 0xF0) return (int64_t)(u[0] & 0x0F) << 12 | (int64_t)(u[1] & 0x3F) << 6 | (u[2] & 0x3F);
    return (int64_t)(u[0] & 0x07) << 18 | (int64_t)(u[1] & 0x3F) << 12 | (int64_t)(u[2] & 0x3F) << 6 | (u[3] & 0x3F);
}

/* Scalar value `c` encoded into `out` (room for 4 bytes, or NULL to count); its length. */
static int nuni_utf8_encode(int64_t c, char *out) {
    unsigned char u[4];
    int n;
    if (c < 0x80) {
        u[0] = (unsigned char)c;
        n = 1;
    } else if (c < 0x800) {
        u[0] = (unsigned char)(0xC0 | c >> 6);
        u[1] = (unsigned char)(0x80 | (c & 0x3F));
        n = 2;
    } else if (c < 0x10000) {
        u[0] = (unsigned char)(0xE0 | c >> 12);
        u[1] = (unsigned char)(0x80 | (c >> 6 & 0x3F));
        u[2] = (unsigned char)(0x80 | (c & 0x3F));
        n = 3;
    } else {
        u[0] = (unsigned char)(0xF0 | c >> 18);
        u[1] = (unsigned char)(0x80 | (c >> 12 & 0x3F));
        u[2] = (unsigned char)(0x80 | (c >> 6 & 0x3F));
        u[3] = (unsigned char)(0x80 | (c & 0x3F));
        n = 4;
    }
    if (out != NULL) memcpy(out, u, (size_t)n);
    return n;
}

/* Private UTF-8 cursors start at zero or the byte length and always move
 * by one complete scalar. Public indexes still count scalars. */
static int64_t nuni_str_at(nuni_w s, int64_t i) {
    if ((uint64_t)i >= NUNI_F(s)[0]) return 0xFFFD;
    return nuni_utf8_decode(nuni_str_bytes(s) + i);
}

static int64_t nuni_char_width(int64_t c) {
    return __builtin_expect(c < 0x80, 1) ? 1 : c < 0x800 ? 2 : c < 0x10000 ? 3 : 4;
}

/* Grow a unique flat UTF-8 buffer, consuming the input. The initial empty
 * literal, a slice or a shared value always starts a fresh buffer. */
static inline nuni_w nuni_str_push(nuni_w s, int64_t c) {
    size_t n = (size_t)nuni_str_len(s), need = n + (size_t)nuni_char_width(c);
    s = nuni_str_reserve(s, need);
    char *dest = (char *)(NUNI_F(s) + 1) + n;
    if (c < 0x80) *dest = (char)c;
    else nuni_utf8_encode(c, dest);
    NUNI_F(s)[0] = need;
    return s;
}

/* `String.length`: the count of `Char`s. */
static int64_t nuni_str_char_count(nuni_w s) {
    const char *b = nuni_str_bytes(s);
    int64_t n = nuni_str_len(s), chars = n;
    /* Subtract one per continuation byte (10xxxxxx). Accumulate eight
     * byte lanes, stopping before their total can carry into another. */
    while (n >= 8) {
        int64_t words = n >= 248 ? 31 : n / 8;
        uint64_t counts = 0;
        for (int64_t i = 0; i < words; i++) {
            uint64_t w;
            memcpy(&w, b, 8);
            b += 8;
            counts += (w & ~(w << 1) & UINT64_C(0x8080808080808080)) >> 7;
        }
        chars -= (counts * UINT64_C(0x0101010101010101)) >> 56;
        n -= 8 * words;
    }
    for (int64_t i = 0; i < n; i++) chars -= !nuni_utf8_starts(b[i]);
    return chars;
}

/* Measure the remaining pieces before allocating, then copy each once. */
static int64_t nuni_str_total(nuni_list strings, int64_t n) {
    while (!nuni_list_empty(strings)) {
        const nuni_block *b = NUNI_BLOCK(strings.block);
        for (int64_t i = strings.at; i < b->end; i++) {
            int64_t m = nuni_str_len(b->at[i]);
            if (n > INT64_MAX - m) nuni_out_of_memory();
            n += m;
        }
        strings = (nuni_list){b->next, b->next_at};
    }
    return n;
}

static void nuni_str_copy_all(char *bytes, nuni_list strings) {
    while (!nuni_list_empty(strings)) {
        const nuni_block *b = NUNI_BLOCK(strings.block);
        for (int64_t i = strings.at; i < b->end; i++) {
            nuni_w piece = b->at[i];
            size_t n = (size_t)nuni_str_len(piece);
            nuni_str_copy(bytes, piece, n);
            bytes += n;
        }
        strings = (nuni_list){b->next, b->next_at};
    }
}

/* A chain of ++. Pass the first three pieces directly so the common
 * accumulator ++ separator ++ field case needs no temporary list. */
static nuni_w nuni_str_append_many(nuni_w a, nuni_w b, nuni_w c, nuni_list rest) {
    int64_t m = nuni_str_len(a), n = nuni_str_len(b), k = nuni_str_len(c);
    if (m > INT64_MAX - n || m + n > INT64_MAX - k) nuni_out_of_memory();
    size_t len = (size_t)nuni_str_total(rest, m + n + k);
    nuni_w s = nuni_str_reserve(a, len);
    char *dest = (char *)(NUNI_F(s) + 1) + m;
    nuni_str_copy(dest, b, (size_t)n);
    nuni_str_copy(dest + n, c, (size_t)k);
    nuni_str_copy_all(dest + n + k, rest);
    NUNI_F(s)[0] = len;
    nuni_drop(b);
    nuni_drop(c);
    nuni_drop(rest.block);
    return s;
}

/* `String.join sep strings`, in one buffer of its size. */
static nuni_w nuni_str_join(nuni_w sep, nuni_list strings) {
    if (nuni_list_empty(strings)) return nuni_str_of("", 0);
    int64_t between = nuni_str_len(sep), gaps;
    if (__builtin_mul_overflow(nuni_list_length(strings) - 1, between, &gaps)) nuni_out_of_memory();
    char *to;
    nuni_w result = nuni_str_new(nuni_str_total(strings, gaps), &to);
    for (int first = 1; !nuni_list_empty(strings);) {
        const nuni_block *b = NUNI_BLOCK(strings.block);
        for (int64_t i = strings.at; i < b->end; i++, first = 0) {
            if (!first) {
                nuni_str_copy(to, sep, (size_t)between);
                to += between;
            }
            size_t n = (size_t)nuni_str_len(b->at[i]);
            nuni_str_copy(to, b->at[i], n);
            to += n;
        }
        strings = (nuni_list){b->next, b->next_at};
    }
    return result;
}

static int64_t nuni_next(const char *b, int64_t n, int64_t i) {
    do { i++; } while (i < n && !nuni_utf8_starts(b[i]));
    return i;
}

static int64_t nuni_prev(const char *b, int64_t i) {
    do { i--; } while (!nuni_utf8_starts(b[i]));
    return i;
}

/* Start from the nearer specified end, clamping out-of-range indexes.
 * A byte length used as an upper bound never needs a scan. */
static int64_t nuni_char_offset(const char *b, int64_t n, int64_t k) {
    if (k >= n) return n;
    if (k < 0) {
        int64_t i = n;
        while (k++ < 0 && i > 0) i = nuni_prev(b, i);
        return i;
    }
    int64_t i = 0;
    while (k-- > 0 && i < n) i = nuni_next(b, n, i);
    return i;
}

static nuni_w nuni_str_slice(int64_t from, int64_t to, nuni_w s) {
    const char *b = nuni_str_bytes(s);
    int64_t n = nuni_str_len(s);
    int64_t start = nuni_char_offset(b, n, from);
    int64_t end = nuni_char_offset(b, n, to);
    return nuni_str_piece(s, start, end < start ? start : end);
}

/* A single-byte separator lets us size a block without repeating a substring search. */
static size_t nuni_byte_count(const char *b, int64_t n, char byte) {
    size_t count = 0;
    int64_t i = 0;
    /* A byte holds the count of so few, so the C compiler counts many at once. */
    for (; n - i >= 128; i += 128) {
        uint8_t some = 0;
        for (int k = 0; k < 128; k++) some += b[i + k] == byte;
        count += some;
    }
    for (; i < n; i++) count += b[i] == byte;
    return count;
}

/* Keep empty fields, including the one after a final separator. An empty separator
 * instead yields one string per Unicode scalar. */
static nuni_list nuni_str_split(nuni_w sep, nuni_w s) {
    const char *b = nuni_str_bytes(s), *p = nuni_str_bytes(sep);
    int64_t n = nuni_str_len(s), m = nuni_str_len(sep);
    nuni_w list = NUNI_EMPTY;
    if (!m) {
        if (!n) return NUNI_NO_LIST;
        list = nuni_list_block((size_t)nuni_str_char_count(s), 0, 1, 1);
    } else if (m == 1) {
        list = nuni_list_block(1 + nuni_byte_count(b, n, *p), 0, 1, 1);
    }
    for (int64_t i = 0; m > 0 || i < n;) {
        int64_t end;
        if (m == 0) {
            end = nuni_next(b, n, i);
        } else {
            const char *at = m == 1 ? memchr(b + i, *p, (size_t)(n - i))
                                    : memmem(b + i, (size_t)(n - i), p, (size_t)m);
            end = at == NULL ? n : at - b;
        }
        nuni_w piece = nuni_str_piece(s, i, end);
        list = nuni_list_add(list, &piece, 1, 1);
        if (end == n) break;
        i = end + m;
    }
    return nuni_list_end(list, NUNI_NO_LIST);
}

/* For a local match (Low's local_split), one reference keeps all the
 * fields alive. Use the standard block and slice layouts, as for constants.
 * A wide row or an empty separator takes the ordinary path. */
enum { NUNI_FIELDS = 8 };
typedef struct {
    nuni_w block[1 + NUNI_BLOCK_FIELDS + NUNI_FIELDS];
    nuni_w view[NUNI_FIELDS][4];
    nuni_w source;
} nuni_fields;

static nuni_list nuni_split_local(nuni_w sep, nuni_w s, nuni_fields *fields) {
    const char *p = nuni_str_bytes(sep), *b = nuni_str_bytes(s);
    size_t m = (size_t)nuni_str_len(sep), n = (size_t)nuni_str_len(s);
    if (!m) return nuni_str_split(sep, s);
    nuni_block *block = (nuni_block *)fields->block;
    size_t i = 0;
    for (uint32_t k = 0; k < NUNI_FIELDS; k++) {
        const char *at = m == 1 ? memchr(b + i, *p, n - i) : memmem(b + i, n - i, p, m);
        size_t end = at ? (size_t)(at - b) : n;
        nuni_w *view = fields->view[k];
        view[0] = NUNI_STATIC_HDR(NUNI_SLICE, 0, 0);
        view[1] = end - i;
        view[2] = s;
        view[3] = (nuni_w)(b + i);
        block->at[k] = (nuni_w)view;
        if (!at) {
            *block = (nuni_block){.h = {.kind = NUNI_LIST, .tag = 1, .scan = 1},
                                  .end = k + 1, .cap = NUNI_FIELDS, .next = NUNI_EMPTY};
            nuni_dup(s);
            fields->source = s;
            return (nuni_list){(nuni_w)block, 0};
        }
        i = end + m;
    }
    return nuni_str_split(sep, s);
}

static inline void nuni_fields_drop(nuni_fields *fields, nuni_w block) {
    nuni_drop(block == (nuni_w)fields->block ? fields->source : block);
}

static int64_t nuni_str_contains(nuni_w sub, nuni_w s) {
    int64_t m = nuni_str_len(sub);
    return nuni_bool(m == 0 || memmem(nuni_str_bytes(s), (size_t)nuni_str_len(s), nuni_str_bytes(sub), (size_t)m) != NULL);
}

static int64_t nuni_str_starts_with(nuni_w prefix, nuni_w s) {
    int64_t m = nuni_str_len(prefix);
    return nuni_bool(m <= nuni_str_len(s) && memcmp(nuni_str_bytes(s), nuni_str_bytes(prefix), (size_t)m) == 0);
}

static int64_t nuni_str_ends_with(nuni_w suffix, nuni_w s) {
    int64_t m = nuni_str_len(suffix), n = nuni_str_len(s);
    return nuni_bool(m <= n && memcmp(nuni_str_bytes(s) + n - m, nuni_str_bytes(suffix), (size_t)m) == 0);
}

/* ECMAScript WhiteSpace and LineTerminator, used by trim and words. */
static int nuni_space(int64_t c) {
    return (9 <= c && c <= 13) || c == 32 || c == 0xA0 || c == 0x1680 ||
           (0x2000 <= c && c <= 0x200A) || c == 0x2028 || c == 0x2029 ||
           c == 0x202F || c == 0x205F || c == 0x3000 || c == 0xFEFF;
}

static nuni_w nuni_str_trimmed(nuni_w s, int left, int right) {
    const char *b = nuni_str_bytes(s);
    int64_t start = 0, end = nuni_str_len(s);
    while (left && start < end && nuni_space(nuni_utf8_decode(b + start)))
        start = nuni_next(b, end, start);
    while (right && end > start) {
        int64_t i = nuni_prev(b, end);
        if (!nuni_space(nuni_utf8_decode(b + i))) break;
        end = i;
    }
    return nuni_str_piece(s, start, end);
}

static nuni_w nuni_str_trim(nuni_w s) { return nuni_str_trimmed(s, 1, 1); }
static nuni_w nuni_str_trim_left(nuni_w s) { return nuni_str_trimmed(s, 1, 0); }
static nuni_w nuni_str_trim_right(nuni_w s) { return nuni_str_trimmed(s, 0, 1); }

static int64_t nuni_str_previous(nuni_w s, int64_t i) {
    return i > 0 && i <= nuni_str_len(s) ? nuni_prev(nuni_str_bytes(s), i) : 0;
}

static nuni_list nuni_str_indexes(nuni_w sub, nuni_w s) {
    const char *b = nuni_str_bytes(s), *p = nuni_str_bytes(sub);
    int64_t n = nuni_str_len(s), m = nuni_str_len(sub);
    if (!m || m > n) return NUNI_NO_LIST;
    nuni_w list = NUNI_EMPTY;
    if (m == 1) {
        size_t count = nuni_byte_count(b, n, *p);
        if (!count) return NUNI_NO_LIST;
        list = nuni_list_block(count, 0, 1, 0);
    }
    for (int64_t i = 0, index = 0; i <= n - m;) {
        const char *at = memmem(b + i, (size_t)(n - i), p, (size_t)m);
        if (!at) break;
        while (i < at - b) index += nuni_utf8_starts(b[i++]);
        nuni_w word = (nuni_w)index;
        list = nuni_list_add(list, &word, 1, 0);
        while (i < at - b + m) index += nuni_utf8_starts(b[i++]);
    }
    return nuni_list_end(list, NUNI_NO_LIST);
}

/* Clamp private byte offsets and advance past any continuation bytes. */
static int64_t nuni_word_cursor(const char *b, int64_t n, int64_t i) {
    if (i < 0) return 0;
    if (i >= n) return n;
    while (i < n && !nuni_utf8_starts(b[i])) i++;
    return i;
}

static int64_t nuni_word_scan(nuni_w s, int64_t i, int spaces) {
    const char *b = nuni_str_bytes(s);
    int64_t n = nuni_str_len(s);
    i = nuni_word_cursor(b, n, i);
    while (i < n) {
        unsigned char c = (unsigned char)b[i];
        if (__builtin_expect(c < 0x80, 1)) {
            if ((c == 32 || (9 <= c && c <= 13)) != spaces) break;
            i++;
        } else {
            if (nuni_space(nuni_utf8_decode(b + i)) != spaces) break;
            i = nuni_next(b, n, i);
        }
    }
    return i;
}

static int64_t nuni_str_skip_spaces(nuni_w s, int64_t i) { return nuni_word_scan(s, i, 1); }
static int64_t nuni_str_word_end(nuni_w s, int64_t i) { return nuni_word_scan(s, i, 0); }

static nuni_w nuni_str_word_piece(nuni_w s, int64_t start, int64_t end) {
    const char *b = nuni_str_bytes(s);
    int64_t n = nuni_str_len(s);
    start = nuni_word_cursor(b, n, start);
    end = nuni_word_cursor(b, n, end);
    return nuni_str_piece(s, start, end < start ? start : end);
}

#ifdef __SSE2__
typedef uint8_t nuni_v16 __attribute__((vector_size(16)));
typedef char nuni_v16c __attribute__((vector_size(16)));

static inline nuni_v16 nuni_load16(const char *p) {
    nuni_v16 v;
    memcpy(&v, p, 16);
    return v;
}

/* A bit for each byte of a comparison. */
static inline unsigned nuni_bits16(nuni_v16 mask) { return (unsigned)__builtin_ia32_pmovmskb128((nuni_v16c)mask); }
#endif

/* The top bit of each byte of `w` that is `c`, an ASCII byte. */
static inline uint64_t nuni_bytes_of(uint64_t w, char c) {
    const uint64_t low = UINT64_C(0x7F7F7F7F7F7F7F7F);
    w ^= UINT64_C(0x0101010101010101) * (uint64_t)c;
    return ~(((w & low) + low) | w | low);
}

/* The first LF of `b` from `i` on, or `n`. Most lines are short: a call of `memchr` for each would cost more than they do. */
static inline int64_t nuni_line_end(const char *b, int64_t n, int64_t i) {
#ifdef __SSE2__
    for (int64_t far = i + 64; n - i >= 16; i += 16) {
        if (i >= far) break;
        unsigned mask = nuni_bits16((nuni_v16)(nuni_load16(b + i) == '\n'));
        if (mask) return i + __builtin_ctz(mask);
    }
#endif
    for (int64_t far = i + 64; n - i >= 8 && i < far; i += 8) {
        uint64_t w;
        memcpy(&w, b + i, 8);
        uint64_t ends = nuni_bytes_of(w, '\n');
        if (ends) return i + __builtin_ctzll(ends) / 8;
    }
    const char *at = memchr(b + i, '\n', (size_t)(n - i));
    return at == NULL ? n : at - b;
}

/* A line ends with LF or CRLF, the last one also where the text does. */
static nuni_list nuni_str_lines(nuni_w s) {
    const char *b = nuni_str_bytes(s);
    int64_t n = nuni_str_len(s);
    if (!n) return NUNI_NO_LIST;
    nuni_w list = nuni_list_block(nuni_byte_count(b, n, '\n') + (b[n - 1] != '\n'), 0, 1, 1);
    for (int64_t start = 0; start < n;) {
        int64_t end = nuni_line_end(b, n, start);
        nuni_block *block = NUNI_BLOCK(list);
        block->at[block->end++] = nuni_str_piece(s, start, end - (end < n && end > start && b[end - 1] == '\r'));
        start = end + 1;
    }
    return nuni_list_end(list, NUNI_NO_LIST);
}

static int64_t nuni_char_from_code(int64_t c) {
    return c < 0 || c > 0x10FFFF || (0xD800 <= c && c <= 0xDFFF) ? 0xFFFD : c;
}

#define NUNI_COUNT(a) (sizeof(a) / sizeof((a)[0]))

/* Fill up to three scalars. Char keeps only the first, as Char.toCode
 * observes it. String keeps the entire expansion. */
static int nuni_case_map(int64_t c, int upper, int64_t out[3]) {
    out[0] = c;
    if (c < 128) {
        if (upper && c >= 'a' && c <= 'z') out[0] -= 32;
        if (!upper && c >= 'A' && c <= 'Z') out[0] += 32;
        return 1;
    }
    const nuni_case_range *table = upper ? nuni_upper_ranges : nuni_lower_ranges;
    size_t lo = 0, hi = upper ? NUNI_COUNT(nuni_upper_ranges) : NUNI_COUNT(nuni_lower_ranges);
    while (lo < hi) {
        size_t mid = (lo + hi) / 2;
        const nuni_case_range *r = table + mid;
        if (c < r->lo) hi = mid;
        else if (c > r->hi) lo = mid + 1;
        else {
            if (r->step == 2 && ((c - r->lo) & 1)) return 1;
            out[0] += r->delta;
            out[1] = r->second;
            out[2] = r->third;
            return r->third ? 3 : r->second ? 2 : 1;
        }
    }
    return 1;
}

static int64_t nuni_char_upper(int64_t c) {
    int64_t out[3];
    return nuni_case_map(c, 1, out) == 1 ? out[0] : c;
}

static int64_t nuni_char_lower(int64_t c) {
    int64_t out[3];
    return nuni_case_map(c, 0, out) == 1 ? out[0] : c;
}

/* Skip case-ignorable neighbors of a capital sigma in either direction. */
static int nuni_cased(const char *b, int64_t n, int64_t i, int before) {
    while (before ? i > 0 : i < n) {
        if (before) i = nuni_prev(b, i);
        int64_t c = nuni_utf8_decode(b + i);
        if (!before) i = nuni_next(b, n, i);
        size_t lo = 0, hi = NUNI_COUNT(nuni_sigma_ranges);
        while (lo < hi) {
            size_t mid = (lo + hi) / 2;
            if (nuni_sigma_ranges[mid].hi < c) lo = mid + 1;
            else hi = mid;
        }
        if (lo == NUNI_COUNT(nuni_sigma_ranges) || c < nuni_sigma_ranges[lo].lo) return 0;
        if (nuni_sigma_ranges[lo].kind == 1) return 1;
    }
    return 0;
}

static int64_t nuni_case_bytes(nuni_w s, int upper, char *out) {
    const char *b = nuni_str_bytes(s);
    int64_t n = nuni_str_len(s), len = 0;
    for (int64_t i = 0; i < n;) {
        int64_t c = nuni_utf8_decode(b + i), mapped[3];
        int64_t next = nuni_next(b, n, i);
        int count = nuni_case_map(c, upper, mapped);
        if (!upper && c == 0x3A3 && nuni_cased(b, n, i, 1) && !nuni_cased(b, n, next, 0))
            mapped[0] = 0x3C2;
        for (int j = 0; j < count; j++) {
            if (len > INT64_MAX - 4) nuni_out_of_memory();
            len += nuni_utf8_encode(mapped[j], out ? out + len : NULL);
        }
        i = next;
    }
    return len;
}

static nuni_w nuni_str_case(nuni_w s, int upper) {
    char *b;
    nuni_w result = nuni_str_new(nuni_case_bytes(s, upper, NULL), &b);
    nuni_case_bytes(s, upper, b);
    return result;
}

static nuni_w nuni_str_upper(nuni_w s) { return nuni_str_case(s, 1); }
static nuni_w nuni_str_lower(nuni_w s) { return nuni_str_case(s, 0); }

static nuni_w nuni_from_int(int64_t a) {
    /* Work backwards in unsigned arithmetic, including the magnitude of INT64_MIN. */
    uint64_t n = a < 0 ? 0 - (uint64_t)a : (uint64_t)a;
    char digits[20];
    char *end = digits + sizeof digits;
    char *p = end;
    do {
        *--p = (char)('0' + n % 10);
        n /= 10;
    } while (n);
    if (a < 0) *--p = '-';
    return nuni_str_of(p, end - p);
}

static nuni_w nuni_from_float(double x) {
    if (isnan(x)) return nuni_str_of("NaN", 3);
    if (isinf(x)) return x < 0 ? nuni_str_of("-Infinity", 9) : nuni_str_of("Infinity", 8);
    char text[32];
    size_t n = nuni_double_write(text, x);
    return nuni_str_of(text, (int64_t)n);
}

#define NUNI_NOTHING_WORD (((nuni_w)NUNI_NOTHING << 1) | 1)

static nuni_w nuni_just_number(nuni_w bits) {
    nuni_w just = nuni_con(NUNI_JUST, 0, 1);
    NUNI_F(just)[0] = bits;
    return just;
}

/* Nineteen decimal digits always fit uint64_t. Check the signed limit
 * just once, allowing exactly 2^63 for negatives. */
static nuni_w nuni_parse_int(nuni_w s) {
    const char *b = nuni_str_bytes(s);
    int64_t n = nuni_str_len(s), i = n && (b[0] == '+' || b[0] == '-');
    if (i == n) return NUNI_NOTHING_WORD;
    if (n - i > 19) {
        while (i < n && b[i] == '0') i++;
        if (n - i > 19) return NUNI_NOTHING_WORD;
    }
    uint64_t value = 0;
    for (; i < n; i++) {
        unsigned digit = (unsigned)(b[i] - '0');
        if (digit > 9) return NUNI_NOTHING_WORD;
        value = value * 10 + digit;
    }
    if (value > (uint64_t)INT64_MAX + (b[0] == '-')) return NUNI_NOTHING_WORD;
    return nuni_just_number(b[0] == '-' ? -value : value);
}

static nuni_w nuni_parse_float(nuni_w s) {
    const char *b = nuni_str_bytes(s);
    int64_t n = nuni_str_len(s);
    if (!n) return NUNI_NOTHING_WORD;
    int sign = b[0] == '+' || b[0] == '-';
    if (n - sign == 8 && memcmp(b + sign, "Infinity", 8) == 0)
        return nuni_just_number(nuni_float_word(b[0] == '-' ? -INFINITY : INFINITY));
    if (n == 3 && memcmp(b, "NaN", 3) == 0)
        return nuni_just_number(nuni_float_word(NAN));
    double x;
    const char *end = nuni_read_decimal(b, b + n, &x, 0);
    /* Digits for more than a Float holds are none. */
    return end == b + n && !isinf(x) ? nuni_just_number(nuni_float_word(x)) : NUNI_NOTHING_WORD;
}

/* The length of the character at `b`, of `n` bytes; 0 if they are not UTF-8. */
static int64_t nuni_utf8_width(const unsigned char *b, int64_t n) {
    if (b[0] < 0x80) return 1;
    int64_t w = b[0] >= 0xC2 && b[0] <= 0xDF ? 2 : (b[0] & 0xF0) == 0xE0 ? 3 : b[0] >= 0xF0 && b[0] <= 0xF4 ? 4 : 0;
    if (w == 0 || w > n) return 0;
    for (int64_t i = 1; i < w; i++)
        if ((b[i] & 0xC0) != 0x80) return 0;
    if (b[0] == 0xE0 && b[1] < 0xA0) return 0;
    if (b[0] == 0xED && b[1] > 0x9F) return 0;
    if (b[0] == 0xF0 && b[1] < 0x90) return 0;
    if (b[0] == 0xF4 && b[1] > 0x8F) return 0;
    return w;
}

/* The bytes before the first that are not UTF-8. */
static int64_t nuni_utf8_valid(const char *b, int64_t n) {
    const uint64_t high = UINT64_C(0x8080808080808080);
    int64_t i = 0;
    for (;;) {
        uint64_t w;
        while (i + 8 <= n && (memcpy(&w, b + i, 8), (w & high) == 0)) i += 8;
        /* What is left of a text without others is looked at in one go, with some of what was before it. */
        if (n - i < 8 && n >= 8 && (memcpy(&w, b + n - 8, 8), (w >> (8 * (8 - (n - i)) & 63) & high) == 0 || i == n)) return n;
        while (i < n && !(b[i] & 0x80)) i++;
        if (i == n) return n;
        int64_t k = nuni_utf8_width((const unsigned char *)b + i, n - i);
        if (k == 0) return i;
        i += k;
    }
}

static char nuni_escape(char c, char quote) {
    if (c == quote || c == '\\') return c;
    switch (c) {
        case '\n': return 'n';
        case '\t': return 't';
        case '\r': return 'r';
        case '\v': return 'v';
        case '\0': return '0';
        default: return 0;
    }
}

static nuni_w nuni_quote(const char *b, int64_t n, char quote) {
    if (n > (INT64_MAX - 2) / 2) nuni_out_of_memory();
    int64_t size = n + 2, good = nuni_utf8_valid(b, n);
    for (int64_t i = 0; i < n; i++) size += nuni_escape(b[i], quote) != 0;
    for (int64_t i = good; i < n; i += 1 + nuni_utf8_valid(b + i + 1, n - i - 1)) size += 3;
    char *out;
    nuni_w result = nuni_str_new(size, &out);
    *out++ = quote;
    for (int64_t i = 0; i < n; i++) {
        if (i == good) {
            /* `Bytes` and a `Path` need not be text, but what is shown of them is. */
            static const char digits[] = "0123456789abcdef";
            unsigned char byte = (unsigned char)b[i];
            memcpy(out, (char[]){'\\', 'x', digits[byte >> 4], digits[byte & 15]}, 4);
            out += 4;
            good = i + 1 + nuni_utf8_valid(b + i + 1, n - i - 1);
            continue;
        }
        char escaped = nuni_escape(b[i], quote);
        if (escaped) *out++ = '\\';
        *out++ = escaped ? escaped : b[i];
    }
    *out = quote;
    return result;
}

static nuni_w nuni_debug_string(nuni_w s) {
    return nuni_quote(nuni_str_bytes(s), nuni_str_len(s), '"');
}

static nuni_w nuni_debug_char(int64_t c) {
    char buf[4];
    int len = nuni_utf8_encode(c, buf);
    return nuni_quote(buf, len, '\'');
}

static nuni_w nuni_debug_bool(int64_t b) {
    return b == NUNI_TRUE ? nuni_str_of("True", 4) : nuni_str_of("False", 5);
}

static nuni_w nuni_debug_order(int64_t o) {
    return nuni_str_of(o == NUNI_LT ? "LT" : o == NUNI_GT ? "GT" : "EQ", 2);
}

static nuni_w nuni_debug_fn(nuni_w f) {
    (void)f;
    return nuni_str_of("<function>", 10);
}

static int64_t nuni_debug_log(nuni_w label, nuni_w value) {
    nuni_turn();
    struct iovec line[] = {{(char *)nuni_str_bytes(label), (size_t)nuni_str_len(label)}, {": ", 2},
                           {(char *)nuni_str_bytes(value), (size_t)nuni_str_len(value)}, {"\n", 1}};
    nuni_write_line(2, line, 4);
    return NUNI_TRUE;
}

/* `Debug.todo message`. */
static _Noreturn nuni_w nuni_todo(nuni_w message) {
    nuni_turn();
    nuni_leave();
    nuni_flush();
    nuni_say("trap todo: ", nuni_str_bytes(message), (size_t)nuni_str_len(message));
    nuni_say_where();
    _exit(12);
}

/* A place outside of a list that is written to. */
static _Noreturn nuni_list nuni_list_outside(int64_t place, int64_t size) {
    char kind[80];
    snprintf(kind, sizeof kind, "out-of-range: place %lld of a list of %lld", (long long)place, (long long)size);
    nuni_trap(kind, 10);
}

/* Application of an unknown function to `n` arguments, consuming both: exactly its arity
 * calls its code, too few make a partial application, too many apply its result to the
 * rest. */

static nuni_w nuni_pap(nuni_w closure, int64_t n, const nuni_w *args) {
    /* With room for the arguments to come, all but the last. */
    nuni_w p = nuni_obj(NUNI_PAP, 0, 0, 1 + (size_t)nuni_info_of(closure)->arity);
    NUNI_F(p)[0] = closure;
    NUNI_F(p)[1] = (nuni_w)n;
    memcpy(NUNI_F(p) + 2, args, (size_t)n * sizeof(nuni_w));
    return p;
}

static nuni_w nuni_apply(nuni_w f, int64_t n, const nuni_w *args);

/* Partial application `p` applied: its closure applied to the arguments it holds, then to
 * `args`. The closure is never itself a partial application, so it takes at least one of
 * `args` before any result of it is applied here again: in an application to too many
 * arguments, the recursion is no deeper than their count. */
static nuni_w nuni_apply_pap(nuni_w p, int64_t n, const nuni_w *args) {
    nuni_w closure = NUNI_F(p)[0];
    int64_t k = (int64_t)NUNI_F(p)[1];
    if (nuni_unique(p) && k + n < nuni_info_of(closure)->arity) {
        memcpy(NUNI_F(p) + 2 + k, args, (size_t)n * sizeof(nuni_w));
        NUNI_F(p)[1] = (nuni_w)(k + n);
        return p;
    }
    nuni_w all[k + n];
    memcpy(all, NUNI_F(p) + 2, (size_t)k * sizeof(nuni_w));
    memcpy(all + k, args, (size_t)n * sizeof(nuni_w));
    const uint8_t *pointer = nuni_info_of(closure)->pointer;
    for (int64_t i = 0; i < k; i++)
        if (pointer[i]) nuni_dup(all[i]);
    nuni_dup(closure);
    nuni_drop(p);
    return nuni_apply(closure, k + n, all);
}

static nuni_w nuni_apply(nuni_w f, int64_t n, const nuni_w *args) {
    for (;;) {
        if (NUNI_H(f)->kind == NUNI_PAP) return nuni_apply_pap(f, n, args);
        const nuni_info *info = nuni_info_of(f);
        int64_t arity = info->arity;
        if (n < arity) return nuni_pap(f, n, args);
        nuni_w r = info->code(f, args);
        if (n == arity) return r;
        f = r;
        args += arity;
        n -= arity;
    }
}

/* The program's thread: a stack the runtime maps, its share of the memory (memory.c) or
 * halved until the system grants it, but never below NUNI_STACK_MIN; a guard region below it
 * whose fault is the stack trap. Any other fault is not a trap: the handler steps aside and
 * the program dies by the signal. Tests choose a smaller stack with -DNUNI_STACK_BYTES. */

#define NUNI_GUARD ((size_t)1 << 20)
#define NUNI_STACK_MIN ((size_t)1 << 20)

#define NUNI_SIGNAL_STACK ((size_t)1 << 16)

NUNI_OWN char *nuni_guard;

#ifdef __SANITIZE_ADDRESS__
#define NUNI_UNINSTRUMENTED __attribute__((no_sanitize_address))
#else
#define NUNI_UNINSTRUMENTED
#endif

/* Writes the stack trap's line itself, uninstrumented: AddressSanitizer warns at a call that
 * does not return made on the signal stack, such as one of nuni_trap. */
NUNI_UNINSTRUMENTED static void nuni_on_fault(int sig, siginfo_t *info, void *context) {
    (void)context;
    char *at = info->si_addr;
    if (at >= nuni_guard && at < nuni_guard + NUNI_GUARD) {
        static const char line[] = "nuni: trap stack\n";
        nuni_leave();
        nuni_flush_last();
        nuni_write(2, line, sizeof line - 1);
        nuni_say_where();
        _exit(20);
    }
    nuni_leave();
    signal(sig, SIG_DFL);
}

#ifdef __SANITIZE_ADDRESS__
/* The runtime's own fault handler reports the stack trap; LeakSanitizer looks for leaks. */
const char *__asan_default_options(void) { return "handle_segv=0"; }
#endif

static void nuni_program(void);

/* Whether other threads read the top-level values (cores.c). */
static int nuni_frozen;

/* How many top-level values that refer to themselves are being computed. */
static int nuni_circular;

static char *nuni_map_stack(size_t *bytes);

/* The stack to handle a fault of a thread on, or MAP_FAILED. */
static void *nuni_map_signal_stack(void) {
    /* Mapped, not static: AddressSanitizer unmaps a thread's signal stack as it ends. */
    return mmap(NULL, NUNI_SIGNAL_STACK, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
}

static void nuni_use_signal_stack(void *at) {
    if (at == MAP_FAILED) nuni_out_of_memory();
    stack_t alt = {.ss_sp = at, .ss_size = NUNI_SIGNAL_STACK};
    if (sigaltstack(&alt, NULL) != 0) nuni_internal("sigaltstack");
}

/* Of `live` objects, as a thread or the program ends: all are freed, unless a count stuck. */
static void nuni_check_empty(size_t live) {
    if (live != 0 && nuni_stuck == 0) {
        char what[64];
        snprintf(what, sizeof what, "%zu objects live at exit", live);
        nuni_internal(what);
    }
}

typedef struct {
    sigset_t mask;
    char *guard;
} nuni_beginning;

static void *nuni_thread(void *arg) {
    nuni_beginning *with = arg;
    if (pthread_sigmask(SIG_SETMASK, &with->mask, NULL) != 0) nuni_internal("worker signal mask");
    nuni_guard = with->guard;
    nuni_heap_start();
    nuni_use_signal_stack(nuni_map_signal_stack());
#ifdef NUNI_TEST_NULL_WRITE /* A fault outside the guard: never a trap. */
    *(volatile int *)NULL = 0;
#endif
#ifdef NUNI_TEST_UB /* Undefined behavior the sanitizer build must stop at. */
    volatile int64_t big = INT64_MAX;
    big = big + 1;
#endif
    nuni_program();
#ifdef NUNI_CHECK
    /* Every test program exits with an empty heap (B-I7). Values other threads read have lost their
     * counts (cores.c): LeakSanitizer alone looks after those. */
    if (!nuni_frozen) {
        nuni_release_globals();
        nuni_check_empty(nuni_live_objects());
    }
    nuni_check_empty(nuni_shared_objects);
    free(nuni_dead.items);
#endif
    return NULL;
}

/* Prints string `s` and a newline. */
static void nuni_print_line(nuni_w s) {
    fwrite(nuni_str_bytes(s), 1, (size_t)nuni_str_len(s), stdout);
    fputc('\n', stdout);
    fflush(stdout);
}

#ifndef NUNI_STACK_BYTES
#define NUNI_STACK_BYTES nuni_stack_bytes
#endif

/* The part of the stack at its top that has small pages: 2 MiB of huge ones start below it. */
#define NUNI_STACK_TOP ((size_t)1 << 18)

/* A stack of `*bytes` (a multiple of 64 KiB) above a guard region, halving `*bytes` until the
 * system maps it: its lowest byte, the guard's. Out of memory below NUNI_STACK_MIN. NUNI_HUGE
 * more is mapped, and not used, to choose where in a huge page the stack ends. */
static char *nuni_map_stack(size_t *bytes) {
    for (*bytes &= ~(size_t)0xFFFF; *bytes >= NUNI_STACK_MIN; *bytes /= 2) {
        char *at = mmap(NULL, NUNI_GUARD + *bytes + NUNI_HUGE, PROT_READ | PROT_WRITE,
                        MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
        if (at == MAP_FAILED) continue;
        uintptr_t least = (uintptr_t)at + NUNI_GUARD + *bytes - NUNI_STACK_TOP;
        char *top = (char *)((least + NUNI_HUGE - 1) & ~(NUNI_HUGE - 1));
        char *stack = top + NUNI_STACK_TOP - *bytes - NUNI_GUARD;
        char *end = top + NUNI_STACK_TOP, *all = at + NUNI_GUARD + *bytes + NUNI_HUGE;
        if (stack > at) munmap(at, (size_t)(stack - at));
        if (all > end) munmap(end, (size_t)(all - end));
        if (mprotect(stack, NUNI_GUARD, PROT_NONE) == 0) {
            nuni_small_pages(top, NUNI_STACK_TOP);
            return stack;
        }
        munmap(stack, NUNI_GUARD + *bytes);
    }
    return NULL;
}

static int nuni_argc;
static char **nuni_argv;

/* Who started the program may have closed one of the first three. What is opened next would get its number, and what is
 * printed would go into that. */
static void nuni_three(void) {
    int fd;
    do fd = open("/dev/null", O_RDWR);
    while (fd >= 0 && fd < 3);
    if (fd >= 0) close(fd);
}

/* Large objects are the C library's. By itself it gives a megabyte back to the system when it is freed, and one that comes
 * and goes, as an answer of a server does, then has each of its pages cleared each time. So it keeps some of them: what is
 * larger than the first number still goes back at once, and what is free at the end if it is more than the second. */
static void nuni_keep_large(void) {
#ifdef __GLIBC__
    mallopt(M_MMAP_THRESHOLD, 4 << 20);
    mallopt(M_TRIM_THRESHOLD, 8 << 20);
#endif
}

int main(int argc, char **argv) {
    nuni_keep_large();
    nuni_three();
    nuni_argc = argc;
    nuni_argv = argv;
    nuni_share_memory();
    size_t bytes = NUNI_STACK_BYTES;
    nuni_beginning with = {.guard = nuni_map_stack(&bytes)};
    if (with.guard == NULL) nuni_out_of_memory();
    struct sigaction action = {.sa_sigaction = nuni_on_fault, .sa_flags = SA_SIGINFO | SA_ONSTACK};
    sigemptyset(&action.sa_mask);
    if (sigaction(SIGSEGV, &action, NULL) != 0) nuni_internal("sigaction");
    pthread_attr_t attr;
    pthread_t thread;
    if (pthread_attr_init(&attr) != 0 || pthread_attr_setstack(&attr, with.guard + NUNI_GUARD, bytes) != 0)
        nuni_internal("thread attributes");
    /* Deliver termination to the thread running the program. Otherwise the loop can wake
     * and dispatch a ready timer while the joining thread still has a signal pending. */
    sigset_t stop;
    sigemptyset(&stop);
    sigaddset(&stop, SIGINT);
    sigaddset(&stop, SIGTERM);
    if (pthread_sigmask(SIG_BLOCK, &stop, &with.mask) != 0) nuni_internal("main signal mask");
    int refused = pthread_create(&thread, &attr, nuni_thread, &with);
    if (refused == EAGAIN) nuni_out_of_memory();
    if (refused != 0 || pthread_join(thread, NULL) != 0) nuni_internal("thread");
    return 0;
}
