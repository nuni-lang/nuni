/* The constructor tag of a pointer-like union value. */
static int64_t elmx_tag(elmx_w v) {
    return (v & 1) ? (int64_t)(v >> 1) : ((elmx_hdr *)v)->tag;
}

/* The tag of a value of a union whose only constructor with fields is `k`: no load. */
static inline int64_t elmx_tag_or(elmx_w v, int64_t k) { return (v & 1) ? (int64_t)(v >> 1) : k; }

/* A C truth value as a `Bool`: `True` is tag 0. */
static int64_t elmx_bool(int c) { return c ? ELMX_TRUE : ELMX_FALSE; }

/* Unsigned arithmetic gives the low 64 bits without signed overflow. */
static int64_t elmx_add(int64_t a, int64_t b) { return (int64_t)((uint64_t)a + (uint64_t)b); }
static int64_t elmx_sub(int64_t a, int64_t b) { return (int64_t)((uint64_t)a - (uint64_t)b); }
static int64_t elmx_mul(int64_t a, int64_t b) { return (int64_t)((uint64_t)a * (uint64_t)b); }
static int64_t elmx_negate(int64_t a) { return elmx_sub(0, a); }

/* C truncates toward zero. Both division and remainder must avoid INT64_MIN / -1. */
static int64_t elmx_div(int64_t a, int64_t b) {
    if (b == 0) return 0;
    return b == -1 ? elmx_negate(a) : a / b;
}

static int64_t elmx_remainder_by(int64_t m, int64_t x) {
    return m == 0 || m == -1 ? 0 : x % m;
}

static int64_t elmx_mod_by(int64_t m, int64_t x) {
    int64_t r = elmx_remainder_by(m, x);
    return (r > 0 && m < 0) || (r < 0 && m > 0) ? r + m : r;
}

static int64_t elmx_pow(int64_t b, int64_t n) {
    if (n < 0) return b == 1 || b == -1 ? ((n & 1) ? b : 1) : 0;
    int64_t r = 1;
    for (; n; n >>= 1) {
        if (n & 1) r = elmx_mul(r, b);
        b = elmx_mul(b, b);
    }
    return r;
}

/* Shifts use the low six count bits. GCC and Clang right-shift signed
 * integers arithmetically. Left shift unsigned bits to avoid overflow. */
static int64_t elmx_bit_and(int64_t a, int64_t b) { return a & b; }
static int64_t elmx_bit_or(int64_t a, int64_t b) { return a | b; }
static int64_t elmx_bit_xor(int64_t a, int64_t b) { return a ^ b; }
static int64_t elmx_complement(int64_t x) { return ~x; }
static int64_t elmx_shift_left(int64_t n, int64_t x) { return (int64_t)((uint64_t)x << (n & 63)); }
static int64_t elmx_shift_right(int64_t n, int64_t x) { return x >> (n & 63); }
static int64_t elmx_shift_right_logical(int64_t n, int64_t x) { return (int64_t)((uint64_t)x >> (n & 63)); }

/* IEEE 754 binary64, compiled without contraction (-ffp-contract=off). */
static double elmx_float_add(double a, double b) { return a + b; }
static double elmx_float_sub(double a, double b) { return a - b; }
static double elmx_float_mul(double a, double b) { return a * b; }
static double elmx_float_div(double a, double b) { return a / b; }
static double elmx_float_negate(double a) { return -a; }
static double elmx_sqrt(double a) { return sqrt(a); }
static double elmx_log(double a) { return log(a); }
static double elmx_cos(double a) { return cos(a); }
static double elmx_sin(double a) { return sin(a); }
static double elmx_tan(double a) { return tan(a); }
static double elmx_acos(double a) { return acos(a); }
static double elmx_asin(double a) { return asin(a); }
static double elmx_atan(double a) { return atan(a); }
static double elmx_atan2(double y, double x) { return atan2(y, x); }
static int64_t elmx_is_nan(double x) { return elmx_bool(isnan(x)); }
static int64_t elmx_is_infinite(double x) { return elmx_bool(isinf(x)); }
static double elmx_to_float(int64_t a) { return (double)a; }
static double elmx_float_pow(double a, double b) {
    /* libm treats 1 ^ NaN and (+/-1) ^ infinity as 1. Math.pow returns NaN. */
    return fabs(a) == 1 && !isfinite(b) ? NAN : pow(a, b);
}

/* Check the range before the cast: an out-of-range conversion is undefined. */
static int64_t elmx_int_of(double x) {
    if (isnan(x)) return 0;
    if (x >= 0x1p63) return INT64_MAX;
    if (x <= -0x1p63) return INT64_MIN;
    return (int64_t)x;
}

static int64_t elmx_round(double a) {
    /* Correct negative half ties without rounding the input of round(). */
    double r = round(a);
    return elmx_int_of(a < 0 && a - r == 0.5 ? r + 1 : r);
}
static int64_t elmx_floor(double a) { return elmx_int_of(floor(a)); }
static int64_t elmx_ceiling(double a) { return elmx_int_of(ceil(a)); }
static int64_t elmx_truncate(double a) { return elmx_int_of(a); }

static int64_t elmx_float_eq(double a, double b) { return elmx_bool(a == b); }
static int64_t elmx_float_compare(double a, double b) {
    return a == b ? ELMX_EQ : a < b ? ELMX_LT : ELMX_GT;
}

static int64_t elmx_not(int64_t a) { return elmx_bool(a != ELMX_TRUE); }
static int64_t elmx_and(int64_t a, int64_t b) { return elmx_bool(a == ELMX_TRUE && b == ELMX_TRUE); }
static int64_t elmx_or(int64_t a, int64_t b) { return elmx_bool(a == ELMX_TRUE || b == ELMX_TRUE); }
static int64_t elmx_xor(int64_t a, int64_t b) { return elmx_bool(a != b); }
static int64_t elmx_int_eq(int64_t a, int64_t b) { return elmx_bool(a == b); }
static int64_t elmx_int_compare(int64_t a, int64_t b) { return a < b ? ELMX_LT : a == b ? ELMX_EQ : ELMX_GT; }

/* A value as itself: a `Char` is its scalar value. */
static int64_t elmx_same(int64_t a) { return a; }

/* Equality on functions traps at runtime. */
static int64_t elmx_fn_eq(elmx_w a, elmx_w b) {
    (void)a;
    (void)b;
    elmx_trap("function-equality", 14);
}

/* Strings. */

static int64_t elmx_str_len(elmx_w s) { return (int64_t)ELMX_F(s)[0]; }
static inline const char *elmx_str_bytes(elmx_w s) {
    if (__builtin_expect(ELMX_H(s)->kind == ELMX_SLICE, 0)) return (const char *)ELMX_F(s)[2];
    return (const char *)(ELMX_F(s) + 1);
}

static elmx_w elmx_str_new(int64_t len, char **bytes) {
    elmx_w s = elmx_obj(ELMX_STRING, 0, 0, 1 + ((size_t)len + 7) / 8);
    ELMX_F(s)[0] = (elmx_w)len;
    *bytes = (char *)(ELMX_F(s) + 1);
    return s;
}

/* Inline short keys (8..16 bytes) using their overlapping first and last
 * words. Big-endian word order agrees with lexicographic byte order. */
static inline int elmx_str_cmp_bytes(elmx_w a, elmx_w b, size_t n) {
    const char *x = elmx_str_bytes(a), *y = elmx_str_bytes(b);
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

static int64_t elmx_str_eq(elmx_w a, elmx_w b) {
    int64_t n = elmx_str_len(a);
    return elmx_bool(n == elmx_str_len(b) && elmx_str_cmp_bytes(a, b, (size_t)n) == 0);
}

/* Bytewise, so by scalar value. */
static int64_t elmx_str_compare(elmx_w a, elmx_w b) {
    int64_t m = elmx_str_len(a), n = elmx_str_len(b);
    int c = elmx_str_cmp_bytes(a, b, (size_t)(m < n ? m : n));
    if (c != 0) return c < 0 ? ELMX_LT : ELMX_GT;
    return (m >= n) + (m > n);
}

static inline void elmx_str_copy(char *dest, elmx_w s, size_t n) {
    const char *src = elmx_str_bytes(s);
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
static elmx_w elmx_str_reserve(elmx_w s, size_t need) {
    unsigned shift = ELMX_H(s)->tag;
    if (elmx_unique(s) && shift && need <= ((size_t)1 << shift)) return s;
    /* When the prefix is shared, avoid reserving slack for what is often
     * a one-off join. If the result becomes an accumulator, the next
     * append will see a unique prefix and start geometric growth. */
    if (!elmx_unique(s)) {
        char *dest;
        elmx_w result = elmx_str_new((int64_t)need, &dest);
        elmx_str_copy(dest, s, (size_t)elmx_str_len(s));
        elmx_unshare(s);
        return result;
    }
    if (need > ((size_t)1 << 62)) elmx_out_of_memory();
    shift = need <= 8 ? 3 : 64 - __builtin_clzll(need - 1);
    if (ELMX_H(s)->large && ELMX_H(s)->kind == ELMX_STRING) {
        elmx_w next = elmx_resize_buffer(s, 2 * sizeof(elmx_w) + ((size_t)1 << shift));
        ELMX_H(next)->tag = (uint8_t)shift;
        return next;
    }
    elmx_w next = elmx_obj(ELMX_STRING, (uint8_t)shift, 0, 1 + ((size_t)1 << (shift - 3)));
    elmx_str_copy((char *)(ELMX_F(next) + 1), s, (size_t)elmx_str_len(s));
    elmx_drop(s);
    return next;
}

/* Consume both references. If b aliases a or holds a view of it, the
 * count on a prevents reuse until after b has been copied. */
static elmx_w elmx_str_append(elmx_w a, elmx_w b) {
    size_t m = (size_t)elmx_str_len(a), n = (size_t)elmx_str_len(b);
    if (m > INT64_MAX - n) elmx_out_of_memory();
    if (!n) { elmx_drop(b); return a; }
    if (!m) { elmx_drop(a); return b; }
    elmx_w s = elmx_str_reserve(a, m + n);
    elmx_str_copy((char *)(ELMX_F(s) + 1) + m, b, n);
    ELMX_F(s)[0] = m + n;
    elmx_drop(b);
    return s;
}

/* A string of the `n` bytes at `b`. */
static elmx_w elmx_str_of(const char *b, int64_t n) {
    char *bytes;
    elmx_w s = elmx_str_new(n, &bytes);
    memcpy(bytes, b, (size_t)n);
    return s;
}

/* `String.repeat n s`: what is written so far is copied after itself, at most doubling. */
static elmx_w elmx_str_repeat(int64_t n, elmx_w s) {
    int64_t len = elmx_str_len(s), total;
    if (n < 0) n = 0;
    if (__builtin_mul_overflow(n, len, &total)) elmx_out_of_memory();
    char *to;
    elmx_w result = elmx_str_new(total, &to);
    if (total == 0) return result;
    memcpy(to, elmx_str_bytes(s), (size_t)len);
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
static elmx_w elmx_str_piece(elmx_w s, int64_t start, int64_t end) {
    int64_t len = end - start;
    if (len == elmx_str_len(s)) {
        elmx_dup(s);
        return s;
    }
    const char *bytes = elmx_str_bytes(s) + start;
    elmx_w root = ELMX_H(s)->kind == ELMX_SLICE ? ELMX_F(s)[1] : s;
    if (len <= 32 || len < elmx_str_len(root) / 4) return elmx_str_of(bytes, len);
    elmx_w view = elmx_obj(ELMX_SLICE, 0, 0, 3);
    elmx_dup(root);
    ELMX_F(view)[0] = (elmx_w)len;
    ELMX_F(view)[1] = root;
    ELMX_F(view)[2] = (elmx_w)bytes;
    return view;
}

/* Every string is UTF-8 (eval.string.utf8): its `Char`s are its scalar values, each starting at a
 * byte that is not a continuation byte (10xxxxxx). */

static int elmx_utf8_starts(char c) { return ((unsigned char)c & 0xC0) != 0x80; }

/* The scalar value encoded at `b`. */
static int64_t elmx_utf8_decode(const char *b) {
    const unsigned char *u = (const unsigned char *)b;
    if (__builtin_expect(u[0] < 0x80, 1)) return u[0];
    if (u[0] < 0xE0) return (int64_t)(u[0] & 0x1F) << 6 | (u[1] & 0x3F);
    if (u[0] < 0xF0) return (int64_t)(u[0] & 0x0F) << 12 | (int64_t)(u[1] & 0x3F) << 6 | (u[2] & 0x3F);
    return (int64_t)(u[0] & 0x07) << 18 | (int64_t)(u[1] & 0x3F) << 12 | (int64_t)(u[2] & 0x3F) << 6 | (u[3] & 0x3F);
}

/* Scalar value `c` encoded into `out` (room for 4 bytes, or NULL to count); its length. */
static int elmx_utf8_encode(int64_t c, char *out) {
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
static int64_t elmx_str_at(elmx_w s, int64_t i) {
    if ((uint64_t)i >= ELMX_F(s)[0]) return 0xFFFD;
    return elmx_utf8_decode(elmx_str_bytes(s) + i);
}

static int64_t elmx_char_width(int64_t c) {
    return __builtin_expect(c < 0x80, 1) ? 1 : c < 0x800 ? 2 : c < 0x10000 ? 3 : 4;
}

/* Grow a unique flat UTF-8 buffer, consuming the input. The initial empty
 * literal, a slice or a shared value always starts a fresh buffer. */
static elmx_w elmx_str_push(elmx_w s, int64_t c) {
    size_t n = (size_t)elmx_str_len(s), need = n + (size_t)elmx_char_width(c);
    s = elmx_str_reserve(s, need);
    elmx_utf8_encode(c, (char *)(ELMX_F(s) + 1) + n);
    ELMX_F(s)[0] = need;
    return s;
}

/* `String.length`: the count of `Char`s. */
static int64_t elmx_str_char_count(elmx_w s) {
    const char *b = elmx_str_bytes(s);
    int64_t n = elmx_str_len(s), chars = n;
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
    for (int64_t i = 0; i < n; i++) chars -= !elmx_utf8_starts(b[i]);
    return chars;
}

/* Measure the remaining pieces before allocating, then copy each once. */
static int64_t elmx_str_total(elmx_list strings, int64_t n) {
    while (!elmx_list_empty(strings)) {
        const elmx_block *b = ELMX_BLOCK(strings.block);
        for (int64_t i = strings.at; i < b->end; i++) {
            int64_t m = elmx_str_len(b->at[i]);
            if (n > INT64_MAX - m) elmx_out_of_memory();
            n += m;
        }
        strings = (elmx_list){b->next, b->next_at};
    }
    return n;
}

static void elmx_str_copy_all(char *bytes, elmx_list strings) {
    while (!elmx_list_empty(strings)) {
        const elmx_block *b = ELMX_BLOCK(strings.block);
        for (int64_t i = strings.at; i < b->end; i++) {
            elmx_w piece = b->at[i];
            size_t n = (size_t)elmx_str_len(piece);
            elmx_str_copy(bytes, piece, n);
            bytes += n;
        }
        strings = (elmx_list){b->next, b->next_at};
    }
}

/* A chain of ++. Pass the first three pieces directly so the common
 * accumulator ++ separator ++ field case needs no temporary list. */
static elmx_w elmx_str_append_many(elmx_w a, elmx_w b, elmx_w c, elmx_list rest) {
    int64_t m = elmx_str_len(a), n = elmx_str_len(b), k = elmx_str_len(c);
    if (m > INT64_MAX - n || m + n > INT64_MAX - k) elmx_out_of_memory();
    size_t len = (size_t)elmx_str_total(rest, m + n + k);
    elmx_w s = elmx_str_reserve(a, len);
    char *dest = (char *)(ELMX_F(s) + 1) + m;
    elmx_str_copy(dest, b, (size_t)n);
    elmx_str_copy(dest + n, c, (size_t)k);
    elmx_str_copy_all(dest + n + k, rest);
    ELMX_F(s)[0] = len;
    elmx_drop(b);
    elmx_drop(c);
    elmx_drop(rest.block);
    return s;
}

/* `String.join sep strings`, in one buffer of its size. */
static elmx_w elmx_str_join(elmx_w sep, elmx_list strings) {
    if (elmx_list_empty(strings)) return elmx_str_of("", 0);
    int64_t between = elmx_str_len(sep), gaps;
    if (__builtin_mul_overflow(elmx_list_length(strings) - 1, between, &gaps)) elmx_out_of_memory();
    char *to;
    elmx_w result = elmx_str_new(elmx_str_total(strings, gaps), &to);
    for (int first = 1; !elmx_list_empty(strings);) {
        const elmx_block *b = ELMX_BLOCK(strings.block);
        for (int64_t i = strings.at; i < b->end; i++, first = 0) {
            if (!first) {
                elmx_str_copy(to, sep, (size_t)between);
                to += between;
            }
            size_t n = (size_t)elmx_str_len(b->at[i]);
            elmx_str_copy(to, b->at[i], n);
            to += n;
        }
        strings = (elmx_list){b->next, b->next_at};
    }
    return result;
}

static int64_t elmx_next(const char *b, int64_t n, int64_t i) {
    do { i++; } while (i < n && !elmx_utf8_starts(b[i]));
    return i;
}

static int64_t elmx_prev(const char *b, int64_t i) {
    do { i--; } while (!elmx_utf8_starts(b[i]));
    return i;
}

/* Start from the nearer specified end, clamping out-of-range indexes.
 * A byte length used as an upper bound never needs a scan. */
static int64_t elmx_char_offset(const char *b, int64_t n, int64_t k) {
    if (k >= n) return n;
    if (k < 0) {
        int64_t i = n;
        while (k++ < 0 && i > 0) i = elmx_prev(b, i);
        return i;
    }
    int64_t i = 0;
    while (k-- > 0 && i < n) i = elmx_next(b, n, i);
    return i;
}

static elmx_w elmx_str_slice(int64_t from, int64_t to, elmx_w s) {
    const char *b = elmx_str_bytes(s);
    int64_t n = elmx_str_len(s);
    int64_t start = elmx_char_offset(b, n, from);
    int64_t end = elmx_char_offset(b, n, to);
    return elmx_str_piece(s, start, end < start ? start : end);
}

/* A single-byte separator lets us size a block without repeating a substring search. */
static size_t elmx_byte_count(const char *b, int64_t n, char byte) {
    size_t count = 0;
    for (int64_t i = 0; i < n; i++) count += b[i] == byte;
    return count;
}

/* Keep empty fields, including the one after a final separator. An empty separator
 * instead yields one string per Unicode scalar. */
static elmx_list elmx_str_split(elmx_w sep, elmx_w s) {
    const char *b = elmx_str_bytes(s), *p = elmx_str_bytes(sep);
    int64_t n = elmx_str_len(s), m = elmx_str_len(sep);
    elmx_w list = ELMX_EMPTY;
    if (!m) {
        if (!n) return ELMX_NO_LIST;
        list = elmx_list_block((size_t)elmx_str_char_count(s), 0, 1, 1);
    } else if (m == 1) {
        list = elmx_list_block(1 + elmx_byte_count(b, n, *p), 0, 1, 1);
    }
    for (int64_t i = 0; m > 0 || i < n;) {
        int64_t end;
        if (m == 0) {
            end = elmx_next(b, n, i);
        } else {
            const char *at = memmem(b + i, (size_t)(n - i), p, (size_t)m);
            end = at == NULL ? n : at - b;
        }
        elmx_w piece = elmx_str_piece(s, i, end);
        list = elmx_list_add(list, &piece, 1, 1);
        if (end == n) break;
        i = end + m;
    }
    return elmx_list_end(list, ELMX_NO_LIST);
}

static int64_t elmx_str_contains(elmx_w sub, elmx_w s) {
    int64_t m = elmx_str_len(sub);
    return elmx_bool(m == 0 || memmem(elmx_str_bytes(s), (size_t)elmx_str_len(s), elmx_str_bytes(sub), (size_t)m) != NULL);
}

static int64_t elmx_str_starts_with(elmx_w prefix, elmx_w s) {
    int64_t m = elmx_str_len(prefix);
    return elmx_bool(m <= elmx_str_len(s) && memcmp(elmx_str_bytes(s), elmx_str_bytes(prefix), (size_t)m) == 0);
}

static int64_t elmx_str_ends_with(elmx_w suffix, elmx_w s) {
    int64_t m = elmx_str_len(suffix), n = elmx_str_len(s);
    return elmx_bool(m <= n && memcmp(elmx_str_bytes(s) + n - m, elmx_str_bytes(suffix), (size_t)m) == 0);
}

/* ECMAScript WhiteSpace and LineTerminator, used by trim and words. */
static int elmx_space(int64_t c) {
    return (9 <= c && c <= 13) || c == 32 || c == 0xA0 || c == 0x1680 ||
           (0x2000 <= c && c <= 0x200A) || c == 0x2028 || c == 0x2029 ||
           c == 0x202F || c == 0x205F || c == 0x3000 || c == 0xFEFF;
}

static elmx_w elmx_str_trimmed(elmx_w s, int left, int right) {
    const char *b = elmx_str_bytes(s);
    int64_t start = 0, end = elmx_str_len(s);
    while (left && start < end && elmx_space(elmx_utf8_decode(b + start)))
        start = elmx_next(b, end, start);
    while (right && end > start) {
        int64_t i = elmx_prev(b, end);
        if (!elmx_space(elmx_utf8_decode(b + i))) break;
        end = i;
    }
    return elmx_str_piece(s, start, end);
}

static elmx_w elmx_str_trim(elmx_w s) { return elmx_str_trimmed(s, 1, 1); }
static elmx_w elmx_str_trim_left(elmx_w s) { return elmx_str_trimmed(s, 1, 0); }
static elmx_w elmx_str_trim_right(elmx_w s) { return elmx_str_trimmed(s, 0, 1); }

static int64_t elmx_str_previous(elmx_w s, int64_t i) {
    return i > 0 && i <= elmx_str_len(s) ? elmx_prev(elmx_str_bytes(s), i) : 0;
}

static elmx_list elmx_str_indexes(elmx_w sub, elmx_w s) {
    const char *b = elmx_str_bytes(s), *p = elmx_str_bytes(sub);
    int64_t n = elmx_str_len(s), m = elmx_str_len(sub);
    if (!m || m > n) return ELMX_NO_LIST;
    elmx_w list = ELMX_EMPTY;
    if (m == 1) {
        size_t count = elmx_byte_count(b, n, *p);
        if (!count) return ELMX_NO_LIST;
        list = elmx_list_block(count, 0, 1, 0);
    }
    for (int64_t i = 0, index = 0; i <= n - m;) {
        const char *at = memmem(b + i, (size_t)(n - i), p, (size_t)m);
        if (!at) break;
        while (i < at - b) index += elmx_utf8_starts(b[i++]);
        elmx_w word = (elmx_w)index;
        list = elmx_list_add(list, &word, 1, 0);
        while (i < at - b + m) index += elmx_utf8_starts(b[i++]);
    }
    return elmx_list_end(list, ELMX_NO_LIST);
}

/* Clamp private byte offsets and advance past any continuation bytes. */
static int64_t elmx_word_cursor(const char *b, int64_t n, int64_t i) {
    if (i < 0) return 0;
    if (i >= n) return n;
    while (i < n && !elmx_utf8_starts(b[i])) i++;
    return i;
}

static int64_t elmx_word_scan(elmx_w s, int64_t i, int spaces) {
    const char *b = elmx_str_bytes(s);
    int64_t n = elmx_str_len(s);
    i = elmx_word_cursor(b, n, i);
    while (i < n) {
        unsigned char c = (unsigned char)b[i];
        if (__builtin_expect(c < 0x80, 1)) {
            if ((c == 32 || (9 <= c && c <= 13)) != spaces) break;
            i++;
        } else {
            if (elmx_space(elmx_utf8_decode(b + i)) != spaces) break;
            i = elmx_next(b, n, i);
        }
    }
    return i;
}

static int64_t elmx_str_skip_spaces(elmx_w s, int64_t i) { return elmx_word_scan(s, i, 1); }
static int64_t elmx_str_word_end(elmx_w s, int64_t i) { return elmx_word_scan(s, i, 0); }

static elmx_w elmx_str_word_piece(elmx_w s, int64_t start, int64_t end) {
    const char *b = elmx_str_bytes(s);
    int64_t n = elmx_str_len(s);
    start = elmx_word_cursor(b, n, start);
    end = elmx_word_cursor(b, n, end);
    return elmx_str_piece(s, start, end < start ? start : end);
}

/* The top bit of each byte of `w` that is `c`, an ASCII byte. */
static inline uint64_t elmx_bytes_of(uint64_t w, char c) {
    const uint64_t low = UINT64_C(0x7F7F7F7F7F7F7F7F);
    w ^= UINT64_C(0x0101010101010101) * (uint64_t)c;
    return ~(((w & low) + low) | w | low);
}

/* The first CR or LF of `b` from `i` on, or `n`. */
static inline int64_t elmx_line_end(const char *b, int64_t n, int64_t i) {
    for (; n - i >= 8; i += 8) {
        uint64_t w;
        memcpy(&w, b + i, 8);
        uint64_t ends = elmx_bytes_of(w, '\r') | elmx_bytes_of(w, '\n');
        if (ends) return i + __builtin_ctzll(ends) / 8;
    }
    while (i < n && b[i] != '\r' && b[i] != '\n') i++;
    return i;
}

/* The line ends of `b`, CRLF being one. */
static int64_t elmx_line_ends(const char *b, int64_t n) {
    int64_t ends = 0, i = 0;
    /* An LF is an end, as is a CR unless an LF follows: the byte after each is read with it. */
    for (; n - i >= 9; i += 8) {
        uint64_t w, after;
        memcpy(&w, b + i, 8);
        memcpy(&after, b + i + 1, 8);
        uint64_t at = elmx_bytes_of(w, '\n') | (elmx_bytes_of(w, '\r') & ~elmx_bytes_of(after, '\n'));
        ends += (int64_t)(((at >> 7) * UINT64_C(0x0101010101010101)) >> 56);
    }
    for (; i < n; i++) ends += b[i] == '\n' || (b[i] == '\r' && (i + 1 == n || b[i + 1] != '\n'));
    return ends;
}

static elmx_list elmx_str_lines(elmx_w s) {
    const char *b = elmx_str_bytes(s);
    int64_t n = elmx_str_len(s);
    elmx_w list = elmx_list_block((size_t)elmx_line_ends(b, n) + 1, 0, 1, 1);
    for (int64_t i = 0;;) {
        int64_t start = i;
        i = elmx_line_end(b, n, i);
        elmx_w piece = elmx_str_piece(s, start, i);
        list = elmx_list_add(list, &piece, 1, 1);
        if (i == n) break;
        if (b[i++] == '\r' && i < n && b[i] == '\n') i++;
    }
    return elmx_list_end(list, ELMX_NO_LIST);
}

static int64_t elmx_char_from_code(int64_t c) {
    return c < 0 || c > 0x10FFFF || (0xD800 <= c && c <= 0xDFFF) ? 0xFFFD : c;
}

#define ELMX_COUNT(a) (sizeof(a) / sizeof((a)[0]))

/* Fill up to three scalars. Char keeps only the first, as Char.toCode
 * observes it in Elm. String keeps the entire expansion. */
static int elmx_case_map(int64_t c, int upper, int64_t out[3]) {
    out[0] = c;
    if (c < 128) {
        if (upper && c >= 'a' && c <= 'z') out[0] -= 32;
        if (!upper && c >= 'A' && c <= 'Z') out[0] += 32;
        return 1;
    }
    const elmx_case_range *table = upper ? elmx_upper_ranges : elmx_lower_ranges;
    size_t lo = 0, hi = upper ? ELMX_COUNT(elmx_upper_ranges) : ELMX_COUNT(elmx_lower_ranges);
    while (lo < hi) {
        size_t mid = (lo + hi) / 2;
        const elmx_case_range *r = table + mid;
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

static int64_t elmx_char_upper(int64_t c) {
    int64_t out[3];
    elmx_case_map(c, 1, out);
    return out[0];
}

static int64_t elmx_char_lower(int64_t c) {
    int64_t out[3];
    elmx_case_map(c, 0, out);
    return out[0];
}

/* Skip case-ignorable neighbors of a capital sigma in either direction. */
static int elmx_cased(const char *b, int64_t n, int64_t i, int before) {
    while (before ? i > 0 : i < n) {
        if (before) i = elmx_prev(b, i);
        int64_t c = elmx_utf8_decode(b + i);
        if (!before) i = elmx_next(b, n, i);
        size_t lo = 0, hi = ELMX_COUNT(elmx_sigma_ranges);
        while (lo < hi) {
            size_t mid = (lo + hi) / 2;
            if (elmx_sigma_ranges[mid].hi < c) lo = mid + 1;
            else hi = mid;
        }
        if (lo == ELMX_COUNT(elmx_sigma_ranges) || c < elmx_sigma_ranges[lo].lo) return 0;
        if (elmx_sigma_ranges[lo].kind == 1) return 1;
    }
    return 0;
}

static int64_t elmx_case_bytes(elmx_w s, int upper, char *out) {
    const char *b = elmx_str_bytes(s);
    int64_t n = elmx_str_len(s), len = 0;
    for (int64_t i = 0; i < n;) {
        int64_t c = elmx_utf8_decode(b + i), mapped[3];
        int64_t next = elmx_next(b, n, i);
        int count = elmx_case_map(c, upper, mapped);
        if (!upper && c == 0x3A3 && elmx_cased(b, n, i, 1) && !elmx_cased(b, n, next, 0))
            mapped[0] = 0x3C2;
        for (int j = 0; j < count; j++) {
            if (len > INT64_MAX - 4) elmx_out_of_memory();
            len += elmx_utf8_encode(mapped[j], out ? out + len : NULL);
        }
        i = next;
    }
    return len;
}

static elmx_w elmx_str_case(elmx_w s, int upper) {
    char *b;
    elmx_w result = elmx_str_new(elmx_case_bytes(s, upper, NULL), &b);
    elmx_case_bytes(s, upper, b);
    return result;
}

static elmx_w elmx_str_upper(elmx_w s) { return elmx_str_case(s, 1); }
static elmx_w elmx_str_lower(elmx_w s) { return elmx_str_case(s, 0); }

static elmx_w elmx_from_int(int64_t a) {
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
    return elmx_str_of(p, end - p);
}

/* A float's text (eval.float.format). */

/* The number d1.d2...dk x 10^e of `digits`, in decimal form when -6 <= e < 21, in exponent form
 * otherwise, written to `out`; its length. */
static int elmx_place(char *out, const char *digits, int k, int e) {
    char *o = out;
    if (e < -6 || e >= 21) {
        *o++ = digits[0];
        if (k > 1) *o++ = '.';
        for (int i = 1; i < k; i++) *o++ = digits[i];
        o += sprintf(o, "e%+d", e);
    } else if (e < 0) {
        *o++ = '0';
        *o++ = '.';
        for (int i = 0; i < -e - 1; i++) *o++ = '0';
        for (int i = 0; i < k; i++) *o++ = digits[i];
    } else {
        for (int i = 0; i <= e; i++) *o++ = i < k ? digits[i] : '0';
        if (k > e + 1) *o++ = '.';
        for (int i = e + 1; i < k; i++) *o++ = digits[i];
    }
    return (int)(o - out);
}

/* The value of the k digits d1.d2...dk x 10^e, as strtod reads it. */
static double elmx_read_digits(const char *digits, int k, int e) {
    char text[40];
    snprintf(text, sizeof text, "%c.%.*se%d", digits[0], k - 1, digits + 1, e);
    return strtod(text, NULL);
}

/* The k digits after `digits` x 10^e, `up` or down, of as many digits: 9.99e4 up is 1.00e5,
 * 1.00e5 down is 9.99e4. */
static void elmx_step_digits(char *digits, int k, int *e, int up) {
    char last = up ? '9' : '0';
    int i = k - 1;
    while (i > 0 && digits[i] == last) digits[i--] = up ? '0' : '9';
    if (up && digits[0] == '9' && i == 0) {
        digits[0] = '1';
        ++*e;
    } else if (!up && digits[0] == '1' && i == 0) {
        digits[0] = '9';
        --*e;
    } else {
        digits[i] += up ? 1 : -1;
    }
}

/* The shortest digits that read back to `a`, finite and not negative, the nearest such: into
 * `digits` (at most 17), with their decimal exponent; their count. At each count of digits
 * from 1, the nearest are printf's, correctly rounded; when they do not read back, the next
 * on `a`'s other side may, where `a`'s rounding interval is wider (above a power of two). */
static int elmx_shortest(double a, char *digits, int *e) {
    char sci[32];
    for (int p = 1;; p++) {
        snprintf(sci, sizeof sci, "%.*e", p - 1, a);
        int k = 0;
        const char *c = sci;
        for (; *c != 'e'; c++)
            if (*c != '.') digits[k++] = *c;
        *e = atoi(c + 1);
        double nearest = strtod(sci, NULL);
        if (nearest == a || p == 17) return k;
        char other[17];
        int f = *e;
        memcpy(other, digits, (size_t)k);
        elmx_step_digits(other, k, &f, nearest < a);
        if (elmx_read_digits(other, k, f) == a) {
            memcpy(digits, other, (size_t)k);
            *e = f;
            return k;
        }
    }
}

/* `String.fromFloat`: `NaN`, `Infinity`, `-Infinity`, or the shortest digits that read back to
 * the value, the nearest such. */
static elmx_w elmx_from_float(double x) {
    char text[64];
    int n;
    if (isnan(x)) {
        n = sprintf(text, "NaN");
    } else if (isinf(x)) {
        n = sprintf(text, "%sInfinity", x < 0 ? "-" : "");
    } else {
        char digits[17];
        int e;
        int k = elmx_shortest(fabs(x), digits, &e);
        while (k > 1 && digits[k - 1] == '0') k--;
        n = x < 0 ? 1 : 0;
        text[0] = '-';
        n += elmx_place(text + n, digits, k, e);
    }
    return elmx_str_of(text, n);
}

#define ELMX_NOTHING_WORD (((elmx_w)ELMX_NOTHING << 1) | 1)

static elmx_w elmx_just_number(elmx_w bits) {
    elmx_w just = elmx_con(ELMX_JUST, 0, 1);
    ELMX_F(just)[0] = bits;
    return just;
}

/* Nineteen decimal digits always fit uint64_t. Check the signed limit
 * just once, allowing exactly 2^63 for negatives. */
static elmx_w elmx_parse_int(elmx_w s) {
    const char *b = elmx_str_bytes(s);
    int64_t n = elmx_str_len(s), i = n && (b[0] == '+' || b[0] == '-');
    if (i == n) return ELMX_NOTHING_WORD;
    if (n - i > 19) {
        while (i < n && b[i] == '0') i++;
        if (n - i > 19) return ELMX_NOTHING_WORD;
    }
    uint64_t value = 0;
    for (; i < n; i++) {
        unsigned digit = (unsigned)(b[i] - '0');
        if (digit > 9) return ELMX_NOTHING_WORD;
        value = value * 10 + digit;
    }
    if (value > (uint64_t)INT64_MAX + (b[0] == '-')) return ELMX_NOTHING_WORD;
    return elmx_just_number(b[0] == '-' ? -value : value);
}

static elmx_w elmx_parse_float(elmx_w s) {
    const char *b = elmx_str_bytes(s);
    int64_t n = elmx_str_len(s);
    if (!n) return ELMX_NOTHING_WORD;
    int sign = b[0] == '+' || b[0] == '-';
    if (n - sign == 8 && memcmp(b + sign, "Infinity", 8) == 0)
        return elmx_just_number(elmx_float_word(b[0] == '-' ? -INFINITY : INFINITY));
    if (n == 3 && memcmp(b, "NaN", 3) == 0)
        return elmx_just_number(elmx_float_word(NAN));
    /* Restrict strtod to decimal syntax, rejecting embedded NUL and whitespace. */
    for (int64_t i = 0; i < n; i++) {
        char c = b[i];
        if ((c < '0' || c > '9') && c != '.' && c != '+' && c != '-' && c != 'e' && c != 'E')
            return ELMX_NOTHING_WORD;
    }
    /* strtod needs a terminator. Keep ordinary numbers on the stack. */
    char local[128], *end;
    char *text = (size_t)n < sizeof local ? local : malloc((size_t)n + 1);
    if (text == NULL) elmx_out_of_memory();
    memcpy(text, b, (size_t)n);
    text[n] = 0;
    double x = strtod(text, &end);
    int valid = end == text + n;
    if (text != local) free(text);
    return valid ? elmx_just_number(elmx_float_word(x)) : ELMX_NOTHING_WORD;
}

static char elmx_escape(char c, char quote) {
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

static elmx_w elmx_quote(const char *b, int64_t n, char quote) {
    if (n > (INT64_MAX - 2) / 2) elmx_out_of_memory();
    int64_t size = n + 2;
    for (int64_t i = 0; i < n; i++) size += elmx_escape(b[i], quote) != 0;
    char *out;
    elmx_w result = elmx_str_new(size, &out);
    *out++ = quote;
    for (int64_t i = 0; i < n; i++) {
        char escaped = elmx_escape(b[i], quote);
        if (escaped) *out++ = '\\';
        *out++ = escaped ? escaped : b[i];
    }
    *out = quote;
    return result;
}

static elmx_w elmx_debug_string(elmx_w s) {
    return elmx_quote(elmx_str_bytes(s), elmx_str_len(s), '"');
}

static elmx_w elmx_debug_char(int64_t c) {
    char buf[4];
    int len = elmx_utf8_encode(c, buf);
    return elmx_quote(buf, len, '\'');
}

static elmx_w elmx_debug_bool(int64_t b) {
    return b == ELMX_TRUE ? elmx_str_of("True", 4) : elmx_str_of("False", 5);
}

static elmx_w elmx_debug_order(int64_t o) {
    return elmx_str_of(o == ELMX_LT ? "LT" : o == ELMX_GT ? "GT" : "EQ", 2);
}

static elmx_w elmx_debug_fn(elmx_w f) {
    (void)f;
    return elmx_str_of("<function>", 10);
}

static int64_t elmx_debug_log(elmx_w label, elmx_w value) {
    struct iovec line[] = {{(char *)elmx_str_bytes(label), (size_t)elmx_str_len(label)}, {": ", 2},
                           {(char *)elmx_str_bytes(value), (size_t)elmx_str_len(value)}, {"\n", 1}};
    elmx_write_line(2, line, 4);
    return ELMX_TRUE;
}

/* `Debug.todo message`. */
static _Noreturn elmx_w elmx_todo(elmx_w message) {
    elmx_flush();
    elmx_say("trap todo: ", elmx_str_bytes(message), (size_t)elmx_str_len(message));
    _exit(12);
}

/* Application of an unknown function to `n` arguments, consuming both: exactly its arity
 * calls its code, too few make a partial application, too many apply its result to the
 * rest. */

static elmx_w elmx_pap(elmx_w closure, int64_t n, const elmx_w *args) {
    elmx_w p = elmx_obj(ELMX_PAP, 0, 0, 2 + (size_t)n);
    ELMX_F(p)[0] = closure;
    ELMX_F(p)[1] = (elmx_w)n;
    memcpy(ELMX_F(p) + 2, args, (size_t)n * sizeof(elmx_w));
    return p;
}

static elmx_w elmx_apply(elmx_w f, int64_t n, const elmx_w *args);

/* Partial application `p` applied: its closure applied to the arguments it holds, then to
 * `args`. The closure is never itself a partial application, so it takes at least one of
 * `args` before any result of it is applied here again: in an application to too many
 * arguments, the recursion is no deeper than their count. */
static elmx_w elmx_apply_pap(elmx_w p, int64_t n, const elmx_w *args) {
    elmx_w closure = ELMX_F(p)[0];
    int64_t k = (int64_t)ELMX_F(p)[1];
    elmx_w all[k + n];
    memcpy(all, ELMX_F(p) + 2, (size_t)k * sizeof(elmx_w));
    memcpy(all + k, args, (size_t)n * sizeof(elmx_w));
    const uint8_t *pointer = elmx_info_of(closure)->pointer;
    for (int64_t i = 0; i < k; i++)
        if (pointer[i]) elmx_dup(all[i]);
    elmx_dup(closure);
    elmx_drop(p);
    return elmx_apply(closure, k + n, all);
}

static elmx_w elmx_apply(elmx_w f, int64_t n, const elmx_w *args) {
    for (;;) {
        if (ELMX_H(f)->kind == ELMX_PAP) return elmx_apply_pap(f, n, args);
        const elmx_info *info = elmx_info_of(f);
        int64_t arity = info->arity;
        if (n < arity) return elmx_pap(f, n, args);
        elmx_w r = info->code(f, args);
        if (n == arity) return r;
        f = r;
        args += arity;
        n -= arity;
    }
}

/* The program's thread: a stack the runtime maps, its share of the memory (memory.c) or
 * halved until the system grants it, but never below ELMX_STACK_MIN; a guard region below it
 * whose fault is the stack trap. Any other fault is not a trap: the handler steps aside and
 * the program dies by the signal. Tests choose a smaller stack with -DELMX_STACK_BYTES. */

#define ELMX_GUARD ((size_t)1 << 20)
#define ELMX_STACK_MIN ((size_t)1 << 20)

#define ELMX_SIGNAL_STACK ((size_t)1 << 16)

ELMX_OWN char *elmx_guard;

#ifdef __SANITIZE_ADDRESS__
#define ELMX_UNINSTRUMENTED __attribute__((no_sanitize_address))
#else
#define ELMX_UNINSTRUMENTED
#endif

/* Writes the stack trap's line itself, uninstrumented: AddressSanitizer warns at a call that
 * does not return made on the signal stack, such as one of elmx_trap. */
ELMX_UNINSTRUMENTED static void elmx_on_fault(int sig, siginfo_t *info, void *context) {
    (void)context;
    char *at = info->si_addr;
    if (at >= elmx_guard && at < elmx_guard + ELMX_GUARD) {
        static const char line[] = "elmx: trap stack\n";
        elmx_write(2, line, sizeof line - 1);
        _exit(20);
    }
    signal(sig, SIG_DFL);
}

#ifdef __SANITIZE_ADDRESS__
/* The runtime's own fault handler reports the stack trap; LeakSanitizer looks for leaks. */
const char *__asan_default_options(void) { return "handle_segv=0"; }
#endif

static void elmx_program(void);

/* Whether other threads read the top-level values (cores.c). */
static int elmx_frozen;

static char *elmx_map_stack(size_t *bytes);

/* The stack to handle a fault of a thread on, or MAP_FAILED. */
static void *elmx_map_signal_stack(void) {
    /* Mapped, not static: AddressSanitizer unmaps a thread's signal stack as it ends. */
    return mmap(NULL, ELMX_SIGNAL_STACK, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
}

static void elmx_use_signal_stack(void *at) {
    if (at == MAP_FAILED) elmx_out_of_memory();
    stack_t alt = {.ss_sp = at, .ss_size = ELMX_SIGNAL_STACK};
    if (sigaltstack(&alt, NULL) != 0) elmx_internal("sigaltstack");
}

/* Of `live` objects, as a thread or the program ends: all are freed, unless a count stuck. */
static void elmx_check_empty(size_t live) {
    if (live != 0 && elmx_stuck == 0) {
        char what[64];
        snprintf(what, sizeof what, "%zu objects live at exit", live);
        elmx_internal(what);
    }
}

typedef struct {
    sigset_t mask;
    char *guard;
} elmx_beginning;

static void *elmx_thread(void *arg) {
    elmx_beginning *with = arg;
    if (pthread_sigmask(SIG_SETMASK, &with->mask, NULL) != 0) elmx_internal("worker signal mask");
    elmx_guard = with->guard;
    elmx_heap_start();
    elmx_use_signal_stack(elmx_map_signal_stack());
#ifdef ELMX_TEST_NULL_WRITE /* A fault outside the guard: never a trap. */
    *(volatile int *)NULL = 0;
#endif
#ifdef ELMX_TEST_UB /* Undefined behavior the sanitizer build must stop at. */
    volatile int64_t big = INT64_MAX;
    big = big + 1;
#endif
    elmx_program();
#ifdef ELMX_CHECK
    /* Every test program exits with an empty heap (B-I7). Values other threads read have lost their
     * counts (cores.c): LeakSanitizer alone looks after those. */
    if (!elmx_frozen) {
        elmx_release_globals();
        elmx_check_empty(elmx_live_objects());
    }
    elmx_check_empty(elmx_shared_objects);
    free(elmx_dead.items);
#endif
    return NULL;
}

/* Prints string `s` and a newline. */
static void elmx_print_line(elmx_w s) {
    fwrite(elmx_str_bytes(s), 1, (size_t)elmx_str_len(s), stdout);
    fputc('\n', stdout);
    fflush(stdout);
}

#ifndef ELMX_STACK_BYTES
#define ELMX_STACK_BYTES elmx_stack_bytes
#endif

/* The part of the stack at its top that has small pages: 2 MiB of huge ones start below it. */
#define ELMX_STACK_TOP ((size_t)1 << 18)

/* A stack of `*bytes` (a multiple of 64 KiB) above a guard region, halving `*bytes` until the
 * system maps it: its lowest byte, the guard's. Out of memory below ELMX_STACK_MIN. ELMX_HUGE
 * more is mapped, and not used, to choose where in a huge page the stack ends. */
static char *elmx_map_stack(size_t *bytes) {
    for (*bytes &= ~(size_t)0xFFFF; *bytes >= ELMX_STACK_MIN; *bytes /= 2) {
        char *at = mmap(NULL, ELMX_GUARD + *bytes + ELMX_HUGE, PROT_READ | PROT_WRITE,
                        MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
        if (at == MAP_FAILED) continue;
        uintptr_t least = (uintptr_t)at + ELMX_GUARD + *bytes - ELMX_STACK_TOP;
        char *top = (char *)((least + ELMX_HUGE - 1) & ~(ELMX_HUGE - 1));
        char *stack = top + ELMX_STACK_TOP - *bytes - ELMX_GUARD;
        char *end = top + ELMX_STACK_TOP, *all = at + ELMX_GUARD + *bytes + ELMX_HUGE;
        if (stack > at) munmap(at, (size_t)(stack - at));
        if (all > end) munmap(end, (size_t)(all - end));
        if (mprotect(stack, ELMX_GUARD, PROT_NONE) == 0) {
            elmx_small_pages(top, ELMX_STACK_TOP);
            return stack;
        }
        munmap(stack, ELMX_GUARD + *bytes);
    }
    return NULL;
}

static int elmx_argc;
static char **elmx_argv;

int main(int argc, char **argv) {
    elmx_argc = argc;
    elmx_argv = argv;
    elmx_share_memory();
    size_t bytes = ELMX_STACK_BYTES;
    elmx_beginning with = {.guard = elmx_map_stack(&bytes)};
    if (with.guard == NULL) elmx_out_of_memory();
    struct sigaction action = {.sa_sigaction = elmx_on_fault, .sa_flags = SA_SIGINFO | SA_ONSTACK};
    sigemptyset(&action.sa_mask);
    if (sigaction(SIGSEGV, &action, NULL) != 0) elmx_internal("sigaction");
    pthread_attr_t attr;
    pthread_t thread;
    if (pthread_attr_init(&attr) != 0 || pthread_attr_setstack(&attr, with.guard + ELMX_GUARD, bytes) != 0)
        elmx_internal("thread attributes");
    /* Deliver termination to the thread running Elm. Otherwise the loop can wake
     * and dispatch a ready timer while the joining thread still has a signal pending. */
    sigset_t stop;
    sigemptyset(&stop);
    sigaddset(&stop, SIGINT);
    sigaddset(&stop, SIGTERM);
    if (pthread_sigmask(SIG_BLOCK, &stop, &with.mask) != 0) elmx_internal("main signal mask");
    int refused = pthread_create(&thread, &attr, elmx_thread, &with);
    if (refused == EAGAIN) elmx_out_of_memory();
    if (refused != 0 || pthread_join(thread, NULL) != 0) elmx_internal("thread");
    return 0;
}
