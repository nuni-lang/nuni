/* Decimal <-> binary64. The reader uses Clinger's exact powers and the scaled
 * product idea of Lemire (2021). The writer shrinks an integer interval as in
 * Adams (2018, Ryu). Both use the same lower bound and explicit error bound.
 * Requires IEEE binary64, round to nearest, ties to even, and 128-bit integers. */

typedef __uint128_t nuni_u128;
typedef struct { nuni_u128 m; int e; } nuni_power;

/* For q = -352, -336, ..., 336: floor(10^q * 2^(127-floor(log2(10^q)))).
 * Every sixteenth power suffices. The log approximations below give the exact
 * floor on their respective domains (-352..340 and -1074..1023). */

static const struct { uint64_t hi, lo; } nuni_dec_cache[] = {
    {0xcd42a11346f34f7dULL, 0x0092757bf2623727ULL}, /* -352 */
    {0xe3e27a444d8d98b7ULL, 0xfd1b1b2308169b25ULL}, /* -336 */
    {0xfd00b897478238d0ULL, 0x8920b098955522b4ULL}, /* -320 */
    {0x8c71dcd9ba0b4925ULL, 0x9ff0c08b7f1d0b14ULL}, /* -304 */
    {0x9becce62836ac577ULL, 0x4ee367f9430aec32ULL}, /* -288 */
    {0xad1c8eab5ee43b66ULL, 0xda3243650005eecfULL}, /* -272 */
    {0xc0314325637a1939ULL, 0xfa911155fefb5308ULL}, /* -256 */
    {0xd5605fcdcf32e1d6ULL, 0xfb1e4a9a90880a64ULL}, /* -240 */
    {0xece53cec4a314ebdULL, 0xa4f8bf5635246428ULL}, /* -224 */
    {0x8380dea93da4bc60ULL, 0x4247cb9e59f71e6dULL}, /* -208 */
    {0x91ff83775423cc06ULL, 0x7b6306a34627ddcfULL}, /* -192 */
    {0xa21727db38cb002fULL, 0xb8ada00e5a506a7cULL}, /* -176 */
    {0xb3f4e093db73a093ULL, 0x59ed216765690f56ULL}, /* -160 */
    {0xc7caba6e7c5382c8ULL, 0xfe64a52ee96b8fc0ULL}, /* -144 */
    {0xddd0467c64bce4a0ULL, 0xac7cb3f6d05ddbdeULL}, /* -128 */
    {0xf64335bcf065d37dULL, 0x4d4617b5ff4a16d5ULL}, /* -112 */
    {0x88b402f7fd75539bULL, 0x11dbcb0218ebb414ULL}, /* -96 */
    {0x97c560ba6b0919a5ULL, 0xdccd879fc967d41aULL}, /* -80 */
    {0xa87fea27a539e9a5ULL, 0x3f2398d747b36224ULL}, /* -64 */
    {0xbb127c53b17ec159ULL, 0x5560c018580d5d52ULL}, /* -48 */
    {0xcfb11ead453994baULL, 0x67de18eda5814af2ULL}, /* -32 */
    {0xe69594bec44de15bULL, 0x4c2ebe687989a9b3ULL}, /* -16 */
    {0x8000000000000000ULL, 0x0000000000000000ULL}, /* 0 */
    {0x8e1bc9bf04000000ULL, 0x0000000000000000ULL}, /* 16 */
    {0x9dc5ada82b70b59dULL, 0xf020000000000000ULL}, /* 32 */
    {0xaf298d050e4395d6ULL, 0x9670b12b7f410000ULL}, /* 48 */
    {0xc2781f49ffcfa6d5ULL, 0x3cbf6b71c76b25fbULL}, /* 64 */
    {0xd7e77a8f87daf7fbULL, 0xdc33745ec97be906ULL}, /* 80 */
    {0xefb3ab16c59b14a2ULL, 0xc5cfe94ef3ea101eULL}, /* 96 */
    {0x850fadc09923329eULL, 0x03e2cf6bc604ddb0ULL}, /* 112 */
    {0x93ba47c980e98cdfULL, 0xc66f336c36b10137ULL}, /* 128 */
    {0xa402b9c5a8d3a6e7ULL, 0x5f16206c9c6209a6ULL}, /* 144 */
    {0xb616a12b7fe617aaULL, 0x577b986b314d6009ULL}, /* 160 */
    {0xca28a291859bbf93ULL, 0x7d7b8f7503cfdcfeULL}, /* 176 */
    {0xe070f78d3927556aULL, 0x85bbe253f47b1417ULL}, /* 192 */
    {0xf92e0c3537826145ULL, 0xa7709a56ccdf8a82ULL}, /* 208 */
    {0x8a5296ffe33cc92fULL, 0x82bd6b70d99aaa6fULL}, /* 224 */
    {0x9991a6f3d6bf1765ULL, 0xacca6da1e0a8ef29ULL}, /* 240 */
    {0xaa7eebfb9df9de8dULL, 0xddbb901b98feeab7ULL}, /* 256 */
    {0xbd49d14aa79dbc82ULL, 0x4b2d8644d8a74e18ULL}, /* 272 */
    {0xd226fc195c6a2f8cULL, 0x73832eec6fff3111ULL}, /* 288 */
    {0xe950df20247c83fdULL, 0x47c6b82ef32a2069ULL}, /* 304 */
    {0x81842f29f2cce375ULL, 0xe6a1158300d46640ULL}, /* 320 */
    {0x8fcac257558ee4e6ULL, 0x213a4f0aa5e8a7b1ULL}, /* 336 */
};


static nuni_power nuni_power10(int q) {
    static const uint64_t ten[] = {
        1, 10, 100, 1000, 10000, 100000, 1000000, 10000000, 100000000, 1000000000,
        10000000000, 100000000000, 1000000000000, 10000000000000, 100000000000000, 1000000000000000
    };
    int i = (q + 352) / 16, r = (q + 352) % 16;
    int b = (q * 217706) >> 16;
    int shift = b - (((q - r) * 217706) >> 16);
    nuni_u128 low = (nuni_u128)nuni_dec_cache[i].lo * ten[r];
    nuni_u128 high = (nuni_u128)nuni_dec_cache[i].hi * ten[r] + (low >> 64);
    /* Truncation of the cached power costs < 10^r / 2^shift < 2 units.
     * Truncating the product costs < 1 more. */
    return (nuni_power){(high << (64 - shift)) | ((uint64_t)low >> shift), b - 127};
}

/* w * 10^q lies in [v,v+4) * 2^(p.e+64), since w < 2^64. */
static nuni_u128 nuni_decimal_product(uint64_t w, nuni_power p) {
    return (nuni_u128)w * (uint64_t)(p.m >> 64) + (((nuni_u128)w * (uint64_t)p.m) >> 64);
}

/* Exact fallback. Expand a binary number (or a rounding boundary) in decimal.
 * w < 2^55, -1076 <= e <= 972. At worst 55 bits times 5^1075, < 770 digits.
 * The point lies 'point' digits from the start, possibly before it. */
typedef struct { char digits[800]; int n, point; } nuni_decimal;

static void nuni_expand(nuni_decimal *z, uint64_t w, int e) {
    uint32_t a[90];
    int used = 0;
    do {
        a[used++] = (uint32_t)(w % 1000000000);
        w /= 1000000000;
    } while (w);
    for (int left = abs(e); left;) {
        int step = left > 12 ? 12 : left;
        uint32_t mul = 1, carry = 0;
        for (int j = 0; j < step; j++) mul *= e < 0 ? 5 : 2;
        for (int i = 0; i < used; i++) {
            uint64_t v = (uint64_t)a[i] * mul + carry;
            a[i] = (uint32_t)(v % 1000000000);
            carry = (uint32_t)(v / 1000000000);
        }
        if (carry) a[used++] = carry;
        left -= step;
    }
    int n = 0;
    while (used) {
        uint32_t v = a[--used];
        char tmp[9];
        int k = 0;
        do {
            tmp[k++] = (char)('0' + v % 10);
            v /= 10;
        } while (v || (n && k < 9));
        while (k) z->digits[n++] = tmp[--k];
    }
    z->n = n;
    z->point = n + (e < 0 ? e : 0);
}

/* For nonzero w, bound the rounded answer by rounding both ends. The scale
 * of one output bit stops at 2^-1074 for subnormals. A carry across a binade
 * boundary naturally increments the exponent (including overflow). */
static uint64_t nuni_decimal_bound(uint64_t w, nuni_power p, int upper) {
    int zeros = __builtin_clzll(w);
    nuni_u128 v = nuni_decimal_product(w << zeros, p) + (upper ? 4 : 0);
    int e = p.e + 64 - zeros;
    int top = e + 126 + (int)(v >> 127);
    if (top < -1075) return 0;
    if (top > 1023) return UINT64_C(0x7ff0000000000000);
    int unit = top < -1022 ? -1074 : top - 52;
    int shift = unit - e;
    nuni_u128 half = (nuni_u128)1 << (shift - 1);
    uint64_t m = shift == 128 ? 0 : (uint64_t)(v >> shift);
    if ((v & half) && ((v & (half - 1)) || (m & 1))) m++;
    return m + ((uint64_t)(unit + 1074) << 52);
}

/* Compare the entire significand to the midpoint immediately above lo. Even
 * exact halfway cases with arbitrarily many trailing digits use bounded space. */
static uint64_t nuni_decimal_tie(uint64_t lo, const char *p, const char *end, int order) {
    int biased = (int)(lo >> 52);
    uint64_t m = lo & ((UINT64_C(1) << 52) - 1);
    if (biased) m |= UINT64_C(1) << 52;
    nuni_decimal mid;
    nuni_expand(&mid, 2 * m + 1, biased ? biased - 1076 : -1075);
    if (order + 1 != mid.point) return lo + (order + 1 > mid.point);
    int i = 0;
    for (; p < end; p++) {
        if (*p == '.') continue;
        char digit = i < mid.n ? mid.digits[i++] : '0';
        if (*p != digit) return lo + (*p > digit);
    }
    while (i < mid.n) if (mid.digits[i++] != '0') return lo;
    return lo + (lo & 1);
}

static double nuni_decimal_value(uint64_t w, int q, int tail, const char *first, const char *end, int order) {
    static const double exact[] = {
        1, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11,
        1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22
    };
    if (!tail && w <= (UINT64_C(1) << 53) && q >= -22 && q <= 22)
        return q < 0 ? (double)w / exact[-q] : (double)w * exact[q];
    nuni_power p = nuni_power10(q);
    uint64_t lo = nuni_decimal_bound(w, p, 0);
    uint64_t hi = nuni_decimal_bound(w + tail, p, 1);
    /* With discarded digits, w has 19 digits, so the relative gap is at most
     * 10^-18. The product error alone is smaller still. At most one midpoint. */
    if (lo != hi) lo = nuni_decimal_tie(lo, first, end, order);
    double x;
    memcpy(&x, &lo, sizeof x);
    return x;
}

/* w * 10^q for a whole w below 10^19, when one rounding of a bounded product settles it, as it nearly
 * always does; otherwise 0. */
static inline int nuni_decimal_quick(uint64_t w, int q, double *out) {
    if (!w || q < -290 || q > 280) return 0;
    nuni_power p = nuni_power10(q);
    int zeros = __builtin_clzll(w);
    nuni_u128 v = nuni_decimal_product(w << zeros, p);
    int high = (int)(v >> 127), shift = 74 + high;
    nuni_u128 half = (nuni_u128)1 << (shift - 1), rest = v & (2 * half - 1);
    /* The product is in [v, v + 4): both ends have to round alike. */
    int up = rest > half;
    if (up ? rest + 4 >= 2 * half : rest + 4 >= half) return 0;
    uint64_t m = (uint64_t)(v >> shift) + (uint64_t)up;
    int top = p.e + 64 - zeros + 126 + high;
    m += (uint64_t)(top + 1022) << 52;
    memcpy(out, &m, sizeof m);
    return 1;
}

/* The eight digits at `p`. */
static inline uint64_t nuni_eight_digits(const char *p) {
    uint64_t x;
    memcpy(&x, p, 8);
    x -= UINT64_C(0x3030303030303030);
    x = x * 10 + (x >> 8);
    return ((x & UINT64_C(0x000000FF000000FF)) * UINT64_C(0x000F424000000064) +
            (x >> 16 & UINT64_C(0x000000FF000000FF)) * UINT64_C(0x0000271000000001)) >> 32;
}

static int nuni_dec_digit(char c) { return (unsigned)(c - '0') < 10; }

/* One decimal at p, without whitespace. String.toFloat also permits a leading
 * plus, leading zeros, and a decimal point with digits on just one side. */
static const char *nuni_read_decimal(const char *p, const char *end, double *out, int strict) {
    if (p == end) return NULL;
    int negative = *p == '-';
    if (negative || (!strict && *p == '+')) p++;
    const char *start = p, *first = NULL;
    uint64_t w = 0;
    int kept = 0, tail = 0;
    if (strict && (p == end || !nuni_dec_digit(*p) ||
                   (*p == '0' && end - p > 1 && nuni_dec_digit(p[1])))) return NULL;
    const char *point = NULL;
    while (p < end) {
        if (nuni_dec_digit(*p)) {
            if (*p != '0' || kept) {
                if (!kept) first = p;
                if (kept < 19) {
                    w = 10 * w + (unsigned)(*p - '0');
                    kept++;
                } else if (*p != '0') tail = 1;
            }
        } else if (*p == '.' && !point) {
            point = p;
            if (strict && (end - p == 1 || !nuni_dec_digit(p[1]))) return NULL;
        } else break;
        p++;
    }
    if (p == start || (point == start && p == start + 1)) return NULL;
    const char *sig_end = p;
    if (!point) point = p;
    __int128 order = first ? (point - first) - (first < point) : 0;
    if (p < end && (*p == 'e' || *p == 'E')) {
        p++;
        int minus = p < end && *p == '-';
        if (minus || (p < end && *p == '+')) p++;
        if (p == end || !nuni_dec_digit(*p)) return NULL;
        int64_t exponent = 0;
        do {
            int d = *p++ - '0';
            if (exponent <= (INT64_MAX - d) / 10) exponent = 10 * exponent + d;
            else exponent = INT64_MAX;
        } while (p < end && nuni_dec_digit(*p));
        order += minus ? -exponent : exponent;
    }
    double x = 0;
    if (w && order >= -324)
        x = order > 308 ? INFINITY : nuni_decimal_value(w, (int)order + 1 - kept, tail, first, sig_end, (int)order);
    *out = negative ? -x : x;
    return p;
}

static const char *nuni_double_read(const char *p, const char *end, double *out) {
    return nuni_read_decimal(p, end, out, 1);
}

/* A float's text (eval.float.format). */

/* The number d1.d2...dk x 10^e of `digits`, in decimal form when -6 <= e < 21, in exponent form
 * otherwise, written to `out`; its length. */
static int nuni_place(char *out, const char *digits, int k, int e) {
    char *o = out;
    if (e < -6 || e >= 21) {
        *o++ = digits[0];
        if (k > 1) *o++ = '.';
        for (int i = 1; i < k; i++) *o++ = digits[i];
        *o++ = 'e';
        *o++ = e < 0 ? '-' : '+';
        int mag = abs(e);
        if (mag >= 100) *o++ = (char)('0' + mag / 100);
        if (mag >= 10) *o++ = (char)('0' + mag / 10 % 10);
        *o++ = (char)('0' + mag % 10);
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


/* Floor of w * 2^e * 10^q and whether it was an integer. The chosen decimal
 * scale keeps the significant bits well inside the product (shift 6..65). */
static uint64_t nuni_grid(uint64_t w, int e, int q, nuni_power p, int *exact) {
    nuni_u128 v = nuni_decimal_product(w, p);
    int shift = -(e + p.e + 64);
    uint64_t n = (uint64_t)(v >> shift);
    *exact = 0;
    if ((v + 4) >> shift == n && v != ((nuni_u128)n << shift)) return n;
    /* At an integer boundary check divisibility first. Otherwise expand
     * exactly and take the digits up to the scaled point. */
    if (e + q + __builtin_ctzll(w) >= 0) {
        uint64_t rest = w;
        int k = q;
        while (k < 0 && rest % 5 == 0) { rest /= 5; k++; }
        if (k >= 0) {
            *exact = 1;
            return (uint64_t)((v + 4) >> shift);
        }
    }
    nuni_decimal z;
    nuni_expand(&z, w, e);
    n = 0;
    for (int i = 0; i < z.point + q; i++)
        n = 10 * n + (i < z.n ? (unsigned)(z.digits[i] - '0') : 0);
    return n;
}

/* Emit digits from right to left, two at a time. */
static char *nuni_dec_digits(char *end, uint64_t n) {
    static const char pairs[] =
        "00010203040506070809101112131415161718192021222324252627282930313233343536373839404142434445464748"
        "49505152535455565758596061626364656667686970717273747576777879808182838485868788899091929394959697"
        "9899";
    while (n >= 100) {
        end -= 2;
        memcpy(end, pairs + n % 100 * 2, 2);
        n /= 100;
    }
    if (n >= 10) {
        end -= 2;
        memcpy(end, pairs + n * 2, 2);
    } else {
        *--end = (char)('0' + n);
    }
    return end;
}

/* General interval search for asymmetric spacings and ambiguous boundaries. */
static __attribute__((noinline)) uint64_t nuni_dec_slow(uint64_t m, int e, int closer, int *scale) {
    int b = e + 63 - __builtin_clzll(m);
    int q = 16 - ((b * 78913) >> 18);
    nuni_power p = nuni_power10(q);
    /* Boundaries halfway to the two neighbors. A power of two above the
     * smallest normal has a closer predecessor. Even mantissas own ties. */
    int a, c, h;
    uint64_t lo = nuni_grid(4 * m - 2 + closer, e - 2, q, p, &a);
    uint64_t hi = nuni_grid(4 * m + 2, e - 2, q, p, &c);
    uint64_t twice = nuni_grid(m, e + 1, q, p, &h);
    lo += !a || (m & 1);
    hi -= c && (m & 1);
    /* Start with at least 17 significant places. Keep removing digits as
     * long as some multiple of the coarser unit still lies in the interval. */
    uint64_t unit = 1;
    /* A multiple of a coarser unit is one of a finer: eight and four digits may go at once. */
#define NUNI_COARSER(by, digits) \
    if ((lo + ((by) - 1)) / (by) <= hi / (by)) { \
        lo = (lo + ((by) - 1)) / (by); \
        hi /= (by); \
        unit *= (by); \
        q -= (digits); \
    }
    NUNI_COARSER(100000000, 8)
    NUNI_COARSER(10000, 4)
#undef NUNI_COARSER
    while ((lo + 9) / 10 <= hi / 10) {
        lo = (lo + 9) / 10;
        hi /= 10;
        unit *= 10;
        q--;
    }
    uint64_t n = (twice / 2) / unit;
    uint64_t half = (2 * n + 1) * unit;
    if (twice > half || (twice == half && (!h || (n & 1)))) n++;
    if (n < lo) n = lo;
    if (n > hi) n = hi;
    *scale = q;
    return n;
}

/* Scale the distance between adjacent binary64 values to [1, 10).
 * A uniform rounding interval now contains an integer, and at most one
 * multiple of ten. Test that multiple first. If it fits, dropping its
 * trailing zeros finds the coarsest grid. Otherwise round to an integer.
 *
 * Keep 59 fractional bits: a decimal digit and its fraction fit in int64.
 * The product error is < 4 before dropping another 1..4 bits. The center
 * is within 3 units of the truncated value and the radius within 2.
 * Send possible ties, and powers of two with a closer predecessor, to
 * the general search. */
static inline uint64_t nuni_dec_short(uint64_t m, int e, int closer, int *scale) {
    if (closer) return nuni_dec_slow(m, e, closer, scale);
    int q = -((e * 78913) >> 18);
    nuni_power p = nuni_power10(q);
    int shift = -(e + p.e + 64) - 59;
    const uint64_t one = UINT64_C(1) << 59;
    nuni_u128 v = nuni_decimal_product(m, p) >> shift;
    uint64_t n = (uint64_t)(v >> 59), frac = (uint64_t)v & (one - 1);
    uint64_t radius = (uint64_t)(p.m >> (65 + shift));
    uint64_t rem = (n % 10) * one + frac;
    uint64_t distance = rem < 5 * one ? rem : 10 * one - rem;
    if (distance - radius + 5 <= 10 || frac - one / 2 + 3 <= 6)
        return nuni_dec_slow(m, e, 0, scale);
    if (distance < radius) {
        n = (n + 5) / 10;
        q--;
        while (n % 10000 == 0) { n /= 10000; q -= 4; }
        while (n % 10 == 0) { n /= 10; q--; }
    } else {
        n += frac > one / 2;
    }
    *scale = q;
    return n;
}

/* Write one JSON number without a terminator. Nonfinite JSON values become
 * null. String.fromFloat's spellings are handled in nuni_from_float. */
static size_t nuni_double_write(char *out, double x) {
    if (!isfinite(x)) { memcpy(out, "null", 4); return 4; }
    if (x == 0) { out[0] = '0'; return 1; }
    char *at = out;
    if (x < 0) { *at++ = '-'; x = -x; }
    char buf[20], *end = buf + sizeof buf;
    if (x <= 0x1p53 && (double)(uint64_t)x == x) {
        char *digits = nuni_dec_digits(end, (uint64_t)x);
        memcpy(at, digits, (size_t)(end - digits));
        return (size_t)(at - out + (end - digits));
    }
    uint64_t bits;
    memcpy(&bits, &x, sizeof bits);
    int biased = (int)(bits >> 52);
    uint64_t m = bits & ((UINT64_C(1) << 52) - 1);
    int closer = biased > 1 && !m;
    if (biased) m |= UINT64_C(1) << 52;
    int e = biased ? biased - 1075 : -1074;
    int q;
    uint64_t n = nuni_dec_short(m, e, closer, &q);
    char *digits = nuni_dec_digits(end, n);
    int count = (int)(end - digits);
    return (size_t)(at - out) + (size_t)nuni_place(at, digits, count, count - 1 - q);
}
