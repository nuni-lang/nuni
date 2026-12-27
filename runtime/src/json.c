/* JSON (library/core/src/Json/Decode.nuni and Encode.nuni), as RFC 8259 has it.
 *
 * A text is read once, into an index: a string of nodes, one for each value and each name, in the order of
 * the text. A decoder walks the index, and takes from the text only what it wants. A container's node is
 * followed by those of what is in it, for an object each name before its value; and it says how many nodes it
 * takes in all, so that passing a value by is an addition. */

/* What a node is of. The numbers are known to Decode.nuni. */
enum {
    NUNI_J_NULL,
    NUNI_J_BOOL,
    NUNI_J_INT,
    NUNI_J_FLOAT,
    NUNI_J_STRING,
    NUNI_J_ESCAPED, /* A string with a `\`. */
    NUNI_J_ARRAY,
    NUNI_J_OBJECT
};

typedef struct {
    /* Where it starts in the text, a string after its quote. For an object, where in its nodes to look first for
     * a name: after the last that was found, as names mostly come in the order they are asked for. */
    uint32_t at;
    /* The kind in the upper 3 bits. Below, a string's or number's bytes, a container's nodes with its own, or
     * whether a Bool is True. */
    uint32_t size;
} nuni_json;

#define NUNI_J_SIZE 0x1FFFFFFFu
/* A text has more bytes than values, so that both fit. */
#define NUNI_J_MOST ((int64_t)NUNI_J_SIZE)
#define NUNI_J_DEPTH 500

static inline uint32_t nuni_json_kind(nuni_json n) { return n.size >> 29; }
static inline uint32_t nuni_json_size(nuni_json n) { return n.size & NUNI_J_SIZE; }
static inline nuni_json *nuni_json_nodes(nuni_w index) { return (nuni_json *)(NUNI_F(index) + 1); }
/* How many nodes the value or name `n` takes. */
static inline uint32_t nuni_json_span(nuni_json n) {
    return nuni_json_kind(n) >= NUNI_J_ARRAY ? nuni_json_size(n) : 1;
}

/* Why the last text was refused, and where. */
NUNI_OWN struct {
    int64_t line, column;
    const char *reason;
} nuni_json_wrong;

/* Which of eight bytes end a run of a string's plain bytes: a byte's upper bit is set where it is below 32,
 * a quote or a `\`. Those above the first such may be wrong, as a borrow goes up. */
static inline uint64_t nuni_json_stops(uint64_t w) {
    const uint64_t one = UINT64_C(0x0101010101010101);
    uint64_t quote = w ^ (one * '"'), slash = w ^ (one * '\\');
    return (((w - one * 32) & ~w) | ((quote - one) & ~quote) | ((slash - one) & ~slash)) & (one << 7);
}

/* The first byte from `p` on that ends a run of a string's plain bytes: a quote, a `\` or a control. */
static inline const char *nuni_json_plain(const char *p, const char *end) {
#ifdef __SSE2__
    for (; end - p >= 16; p += 16) {
        nuni_v16 v = nuni_load16(p);
        unsigned stop = nuni_bits16((nuni_v16)(v == '"') | (nuni_v16)(v == '\\') | (nuni_v16)(v < 32));
        if (stop) return p + __builtin_ctz(stop);
    }
#endif
    for (; end - p >= 8; p += 8) {
        uint64_t w;
        memcpy(&w, p, 8);
        uint64_t stop = nuni_json_stops(w);
        if (stop) return p + __builtin_ctzll(stop) / 8;
    }
    while (p < end && (unsigned char)*p >= 32 && *p != '"' && *p != '\\') p++;
    return p;
}

static inline int nuni_json_is_space(char c) { return c == ' ' || c == '\n' || c == '\r' || c == '\t'; }

static inline const char *nuni_json_space(const char *p, const char *end) {
    if (p == end || (unsigned char)*p > ' ') return p;
    /* One space, or a line's end and its indentation. */
    if (nuni_json_is_space(*p) && ++p < end && (unsigned char)*p > ' ') return p;
#ifdef __SSE2__
    for (; end - p >= 16; p += 16) {
        nuni_v16 v = nuni_load16(p);
        unsigned space = nuni_bits16((nuni_v16)(v == ' ') | (nuni_v16)(v == '\n') | (nuni_v16)(v == '\r') | (nuni_v16)(v == '\t'));
        if (space != 0xFFFF) return p + __builtin_ctz(~space);
    }
#endif
    while (p < end && nuni_json_is_space(*p)) p++;
    return p;
}

/* The four hexadecimal digits at `p`, or -1. */
static int32_t nuni_json_hex(const char *p, const char *end) {
    if (end - p < 4) return -1;
    int32_t x = 0;
    for (int i = 0; i < 4; i++) {
        unsigned char c = (unsigned char)p[i];
        int d = c >= '0' && c <= '9' ? c - '0' : (c | 32) >= 'a' && (c | 32) <= 'f' ? (c | 32) - 'a' + 10 : -1;
        if (d < 0) return -1;
        x = x << 4 | d;
    }
    return x;
}

/* What follows the escape whose `\` is at `p`; NULL if it is none. */
static const char *nuni_json_escape(const char *p, const char *end) {
    if (end - p < 2) return NULL;
    if (p[1] != 'u') return p[1] != 0 && strchr("\"\\/bfnrt", p[1]) ? p + 2 : NULL;
    int32_t unit = nuni_json_hex(p + 2, end);
    if (unit < 0 || (unit & 0xFC00) == 0xDC00) return NULL;
    if ((unit & 0xFC00) != 0xD800) return p + 6;
    /* Half of a pair, whose other half has to follow. */
    if (end - p < 12 || p[6] != '\\' || p[7] != 'u') return NULL;
    int32_t low = nuni_json_hex(p + 8, end);
    return low >= 0 && (low & 0xFC00) == 0xDC00 ? p + 12 : NULL;
}

/* The `n` bytes at `p` of a string without their escapes, which are right, into `out`; their number. */
static size_t nuni_json_unescape(const char *p, size_t n, char *out) {
    const char *end = p + n;
    char *o = out;
    while (p < end) {
        const char *slash = memchr(p, '\\', (size_t)(end - p));
        size_t run = (size_t)((slash ? slash : end) - p);
        memcpy(o, p, run);
        o += run;
        if (!slash) break;
        p = slash + 2;
        switch (slash[1]) {
            case 'b': *o++ = '\b'; break;
            case 'f': *o++ = '\f'; break;
            case 'n': *o++ = '\n'; break;
            case 'r': *o++ = '\r'; break;
            case 't': *o++ = '\t'; break;
            case 'u': {
                int64_t c = nuni_json_hex(p, end);
                p += 4;
                if ((c & 0xFC00) == 0xD800) {
                    c = 0x10000 + ((c & 0x3FF) << 10) + (nuni_json_hex(p + 2, end) & 0x3FF);
                    p += 6;
                }
                o += nuni_utf8_encode(c, o);
                break;
            }
            default: *o++ = slash[1];
        }
    }
    return (size_t)(o - out);
}

/* The names of one object. */
typedef struct {
    const char *p;
    uint32_t n;
    uint64_t hash;
} nuni_name;

/* Of all bytes up to 16, of the first and last 8 above: only a first guess. */
static inline uint64_t nuni_name_hash(const char *p, uint32_t n) {
    uint64_t a = 0, b = 0;
    if (n >= 8) {
        memcpy(&a, p, 8);
        memcpy(&b, p + n - 8, 8);
    } else if (n >= 4) {
        uint32_t x, y;
        memcpy(&x, p, 4);
        memcpy(&y, p + n - 4, 4);
        a = x;
        b = y;
    } else if (n) {
        a = (unsigned char)p[0] | (uint64_t)(unsigned char)p[n / 2] << 8 | (uint64_t)(unsigned char)p[n - 1] << 16;
    }
    a = (a ^ n) * UINT64_C(0x9E3779B97F4A7C15);
    a = (a ^ a >> 32 ^ b) * UINT64_C(0xD6E8FEB86659FD93);
    return a ^ a >> 32;
}

static inline int nuni_name_same(const nuni_name *a, const nuni_name *b) {
    return a->hash == b->hash && a->n == b->n && memcmp(a->p, b->p, a->n) == 0;
}

static int nuni_name_order(const void *x, const void *y) {
    const nuni_name *a = x, *b = y;
    if (a->n != b->n) return a->n < b->n ? -1 : 1;
    return memcmp(a->p, b->p, a->n);
}

/* Whether a name is twice among `n`. Whatever the names, the work is bounded: by the table's size up to 256
 * of them, by sorting above. */
static int nuni_names_repeat(nuni_name *names, size_t n) {
    if (n <= 12) {
        for (size_t i = 1; i < n; i++)
            for (size_t j = 0; j < i; j++)
                if (__builtin_expect(names[i].hash == names[j].hash, 0) && nuni_name_same(&names[i], &names[j])) return 1;
        return 0;
    }
    if (n <= 256) {
        uint16_t table[512];
        size_t mask = 32;
        while (mask < 2 * n) mask *= 2;
        memset(table, 0, mask * sizeof *table);
        mask--;
        for (size_t i = 0; i < n; i++) {
            size_t k = names[i].hash & mask;
            for (; table[k]; k = (k + 1) & mask)
                if (nuni_name_same(&names[i], &names[table[k] - 1])) return 1;
            table[k] = (uint16_t)(i + 1);
        }
        return 0;
    }
    qsort(names, n, sizeof *names, nuni_name_order);
    for (size_t i = 1; i < n; i++)
        if (nuni_name_order(&names[i - 1], &names[i]) == 0) return 1;
    return 0;
}

/* Whether the object at `nodes`, of `pairs` names, has a name twice. */
static int nuni_json_repeats(const char *text, const nuni_json *nodes, size_t pairs) {
    nuni_name few[12], *names = few;
    char *plain = NULL;
    if (pairs > 12 && !(names = malloc(pairs * sizeof *names))) nuni_out_of_memory();
    uint32_t end = nuni_json_size(nodes[0]);
    size_t k = 0, escaped = 0;
    for (uint32_t i = 1; i < end; k++) {
        names[k].p = text + nodes[i].at;
        names[k].n = nuni_json_size(nodes[i]);
        if (nuni_json_kind(nodes[i]) == NUNI_J_ESCAPED) {
            escaped += names[k].n;
            names[k].hash = 1;
        } else {
            names[k].hash = 0;
        }
        i++;
        i += nuni_json_span(nodes[i]);
    }
    if (escaped) {
        char *to = plain = malloc(escaped);
        if (!plain) nuni_out_of_memory();
        for (size_t i = 0; i < k; i++) {
            if (!names[i].hash) continue;
            names[i].n = (uint32_t)nuni_json_unescape(names[i].p, names[i].n, to);
            names[i].p = to;
            to += names[i].n;
        }
    }
    for (size_t i = 0; i < k; i++) names[i].hash = nuni_name_hash(names[i].p, names[i].n);
    int twice = nuni_names_repeat(names, k);
    if (names != few) free(names);
    free(plain);
    return twice;
}

static __attribute__((cold)) nuni_w nuni_json_refuse(const char *text, const char *at, const char *reason) {
    int64_t line = 1, column = 1;
    for (const char *p = text; p < at; p++) {
        if (*p == '\n') {
            line++;
            column = 1;
        } else {
            column += nuni_utf8_starts(*p);
        }
    }
    nuni_json_wrong.line = line;
    nuni_json_wrong.column = column;
    nuni_json_wrong.reason = reason;
    return nuni_str_of("", 0);
}

/* The index of a text in UTF-8; "" if it is not JSON (nuni_json_wrong). */
static nuni_w nuni_json_parse(nuni_w source) {
    const char *text = nuni_str_bytes(source), *p = text, *end = text + nuni_str_len(source);
    if (end - text > NUNI_J_MOST) return nuni_json_refuse(text, text, "a text of more than 512 MB");
    /* Room for texts of short values; it grows for those of shorter ones. */
    size_t room = (size_t)(end - text) / 6 + 8, used = 0;
    nuni_w index = nuni_str_reserve(nuni_str_of("", 0), room * sizeof(nuni_json));
    nuni_json *nodes = nuni_json_nodes(index);
    const char *reason;
    /* The containers it is in, and how many names each has. */
    uint32_t open[NUNI_J_DEPTH], pairs[NUNI_J_DEPTH];
    int depth = 0;

    /* Two nodes at most are added between two of these. */
#define NUNI_J_ROOM \
    if (__builtin_expect(used + 2 > room, 0)) { \
        NUNI_F(index)[0] = used * sizeof(nuni_json); \
        room *= 2; \
        index = nuni_str_reserve(index, room * sizeof(nuni_json)); \
        nodes = nuni_json_nodes(index); \
    }
#define NUNI_J_WRONG(why) do { reason = (why); goto wrong; } while (0)

value:
    p = nuni_json_space(p, end);
    NUNI_J_ROOM
    if (p == end) NUNI_J_WRONG("the text ends where a value is expected");
    switch (*p) {
        case '"': {
            const char *start = ++p;
            uint32_t kind = NUNI_J_STRING;
            while ((p = nuni_json_plain(p, end)) < end && *p == '\\') {
                const char *next = nuni_json_escape(p, end);
                if (!next) NUNI_J_WRONG("no such escape in a string");
                kind = NUNI_J_ESCAPED;
                p = next;
            }
            if (p == end) NUNI_J_WRONG("a string without an end");
            if (*p != '"') NUNI_J_WRONG("a control character in a string");
            nodes[used++] = (nuni_json){(uint32_t)(start - text), kind << 29 | (uint32_t)(p - start)};
            p++;
            goto after;
        }
        case '-': case '0': case '1': case '2': case '3': case '4': case '5': case '6': case '7': case '8': case '9': {
            const char *start = p, *power = NULL;
            uint32_t kind = NUNI_J_INT;
            double x;
            if (*p == '-') p++;
            if (p == end || (unsigned)(*p - '0') > 9) NUNI_J_WRONG("a number without digits");
            if (*p == '0') {
                p++;
                if (p < end && (unsigned)(*p - '0') <= 9) NUNI_J_WRONG("a number that starts with 0");
            } else {
                while (p < end && (unsigned)(*p - '0') <= 9) p++;
            }
            if (p < end && *p == '.') {
                kind = NUNI_J_FLOAT;
                p++;
                if (p == end || (unsigned)(*p - '0') > 9) NUNI_J_WRONG("a number without digits after its point");
                while (p < end && (unsigned)(*p - '0') <= 9) p++;
            }
            if (p < end && (*p | 32) == 'e') {
                kind = NUNI_J_FLOAT;
                p++;
                if (p < end && (*p == '+' || *p == '-')) p++;
                power = p;
                if (p == end || (unsigned)(*p - '0') > 9) NUNI_J_WRONG("a number without digits in its exponent");
                while (p < end && (unsigned)(*p - '0') <= 9) p++;
            }
            /* Only one with three digits in its exponent, or as many before it, can pass 1.8e308. */
            if (__builtin_expect((power && p - power > 2) || p - start > 200, 0) &&
                nuni_double_read(start, p, &x) && isinf(x)) {
                p = start;
                NUNI_J_WRONG("a number too large for a Float");
            }
            nodes[used++] = (nuni_json){(uint32_t)(start - text), kind << 29 | (uint32_t)(p - start)};
            goto after;
        }
        case 't':
            if (end - p < 4 || memcmp(p, "true", 4) != 0) NUNI_J_WRONG("no value starts like this");
            nodes[used++] = (nuni_json){(uint32_t)(p - text), (uint32_t)NUNI_J_BOOL << 29 | 1};
            p += 4;
            goto after;
        case 'f':
            if (end - p < 5 || memcmp(p, "false", 5) != 0) NUNI_J_WRONG("no value starts like this");
            nodes[used++] = (nuni_json){(uint32_t)(p - text), (uint32_t)NUNI_J_BOOL << 29};
            p += 5;
            goto after;
        case 'n':
            if (end - p < 4 || memcmp(p, "null", 4) != 0) NUNI_J_WRONG("no value starts like this");
            nodes[used++] = (nuni_json){(uint32_t)(p - text), (uint32_t)NUNI_J_NULL << 29};
            p += 4;
            goto after;
        case '[':
            if (depth == NUNI_J_DEPTH) NUNI_J_WRONG("more than 500 arrays and objects in each other");
            open[depth++] = (uint32_t)used;
            nodes[used++] = (nuni_json){(uint32_t)(p - text), (uint32_t)NUNI_J_ARRAY << 29};
            p = nuni_json_space(p + 1, end);
            if (p < end && *p == ']') goto close;
            goto value;
        case '{':
            if (depth == NUNI_J_DEPTH) NUNI_J_WRONG("more than 500 arrays and objects in each other");
            pairs[depth] = 0;
            open[depth++] = (uint32_t)used;
            nodes[used++] = (nuni_json){1, (uint32_t)NUNI_J_OBJECT << 29};
            p = nuni_json_space(p + 1, end);
            if (p < end && *p == '}') goto close;
            goto name;
        default: NUNI_J_WRONG("no value starts like this");
    }

name:
    if (p == end || *p != '"') NUNI_J_WRONG("a name in quotes is expected");
    {
        const char *start = ++p;
        uint32_t kind = NUNI_J_STRING;
        while ((p = nuni_json_plain(p, end)) < end && *p == '\\') {
            const char *next = nuni_json_escape(p, end);
            if (!next) NUNI_J_WRONG("no such escape in a string");
            kind = NUNI_J_ESCAPED;
            p = next;
        }
        if (p == end) NUNI_J_WRONG("a string without an end");
        if (*p != '"') NUNI_J_WRONG("a control character in a string");
        NUNI_J_ROOM
        nodes[used++] = (nuni_json){(uint32_t)(start - text), kind << 29 | (uint32_t)(p - start)};
        pairs[depth - 1]++;
        p = nuni_json_space(p + 1, end);
        if (p == end || *p != ':') NUNI_J_WRONG("a colon is expected after a name");
        p++;
        goto value;
    }

after:
    p = nuni_json_space(p, end);
    if (depth == 0) {
        if (p != end) NUNI_J_WRONG("more text after the value");
        NUNI_F(index)[0] = used * sizeof(nuni_json);
        return index;
    }
    int object = nuni_json_kind(nodes[open[depth - 1]]) == NUNI_J_OBJECT;
    if (p == end) NUNI_J_WRONG(object ? "an object without an end" : "an array without an end");
    if (*p == ',') {
        p++;
        if (!object) goto value;
        p = nuni_json_space(p, end);
        goto name;
    }
    if (*p != (object ? '}' : ']')) NUNI_J_WRONG(object ? "a comma or } is expected" : "a comma or ] is expected");

close:
    {
        uint32_t at = open[--depth];
        nodes[at].size |= (uint32_t)(used - at);
        p++;
        if (nuni_json_kind(nodes[at]) == NUNI_J_OBJECT && pairs[depth] > 1 && nuni_json_repeats(text, nodes + at, pairs[depth])) {
            p--;
            NUNI_J_WRONG("an object that ends here has a name twice");
        }
        goto after;
    }

wrong:
    nuni_drop(index);
    return nuni_json_refuse(text, p, reason);
#undef NUNI_J_ROOM
#undef NUNI_J_WRONG
}

static int64_t nuni_json_problem(int64_t column) { return column ? nuni_json_wrong.column : nuni_json_wrong.line; }
static nuni_w nuni_json_reason(int64_t unused) {
    (void)unused;
    return nuni_str_of(nuni_json_wrong.reason, (int64_t)strlen(nuni_json_wrong.reason));
}

/* What the node at `at` is of. */
static inline int64_t nuni_json_kind_at(nuni_w index, int64_t at) { return nuni_json_kind(nuni_json_nodes(index)[at]); }
/* Whether a Bool is True. */
static inline int64_t nuni_json_bool_at(nuni_w index, int64_t at) {
    return nuni_bool(nuni_json_size(nuni_json_nodes(index)[at]) != 0);
}
/* The node after a value or name. */
static inline int64_t nuni_json_next(nuni_w index, int64_t at) { return at + nuni_json_span(nuni_json_nodes(index)[at]); }

static __attribute__((noinline)) int nuni_json_is_escaped_name(const char *p, uint32_t n, nuni_w name) {
    if (n < nuni_str_len(name)) return 0;
    char few[256], *plain = n <= sizeof few ? few : malloc(n);
    if (!plain) nuni_out_of_memory();
    size_t m = nuni_json_unescape(p, n, plain);
    int same = (int64_t)m == nuni_str_len(name) && memcmp(plain, nuni_str_bytes(name), m) == 0;
    if (plain != few) free(plain);
    return same;
}

/* The value of `name` in the object at `at`, or -1. Its first look is after the last it found. */
static int64_t nuni_json_find(nuni_w text, nuni_w index, int64_t at, nuni_w name) {
    nuni_json *object = nuni_json_nodes(index) + at;
    uint32_t end = nuni_json_size(*object), first = object->at, i = first;
    const char *t = nuni_str_bytes(text), *wanted = nuni_str_bytes(name);
    int64_t n = nuni_str_len(name);
    if (end == 1) return -1;
    if (i >= end) i = first = 1;
    do {
        nuni_json key = object[i];
        uint32_t next = i + 1 + nuni_json_span(object[i + 1]);
        if (key.size == ((uint32_t)NUNI_J_STRING << 29 | (uint32_t)n) ? memcmp(t + key.at, wanted, (size_t)n) == 0
            : nuni_json_kind(key) == NUNI_J_ESCAPED && nuni_json_is_escaped_name(t + key.at, nuni_json_size(key), name)) {
            object->at = next;
            return at + i + 1;
        }
        i = next < end ? next : 1;
    } while (i != first);
    return -1;
}

/* A string or name. A long one is a view of the text, if that is not much longer. */
static nuni_w nuni_json_text(nuni_w text, nuni_w index, int64_t at) {
    nuni_json node = nuni_json_nodes(index)[at];
    uint32_t n = nuni_json_size(node);
    if (__builtin_expect(nuni_json_kind(node) == NUNI_J_STRING, 1)) return nuni_str_piece(text, node.at, (int64_t)node.at + n);
    char few[512], *plain = n <= sizeof few ? few : malloc(n);
    if (!plain) nuni_out_of_memory();
    nuni_w s = nuni_str_of(plain, (int64_t)nuni_json_unescape(nuni_str_bytes(text) + node.at, n, plain));
    if (plain != few) free(plain);
    return s;
}

/* Reads a whole number: whether it fits 64 bits. */
static inline int nuni_json_read_int(nuni_w text, nuni_w index, int64_t at, int64_t *out) {
    nuni_json node = nuni_json_nodes(index)[at];
    const char *p = nuni_str_bytes(text) + node.at, *end = p + nuni_json_size(node);
    int below = *p == '-';
    p += below;
    /* It has no zeros in front: nineteen digits fit 64 bits without a sign, and twenty no Int. */
    if (end - p > 19) return 0;
    uint64_t x = 0;
    for (; p < end; p++) x = x * 10 + (uint64_t)(*p - '0');
    if (x > (uint64_t)INT64_MAX + (uint64_t)below) return 0;
    *out = (int64_t)(below ? 0 - x : x);
    return 1;
}

static int64_t nuni_json_fits(nuni_w text, nuni_w index, int64_t at) {
    int64_t x;
    return nuni_bool(nuni_json_size(nuni_json_nodes(index)[at]) < 19 || nuni_json_read_int(text, index, at, &x));
}

static int64_t nuni_json_int(nuni_w text, nuni_w index, int64_t at) {
    int64_t x = 0;
    nuni_json_read_int(text, index, at, &x);
    return x;
}

static double nuni_json_float(nuni_w text, nuni_w index, int64_t at) {
    nuni_json node = nuni_json_nodes(index)[at];
    const char *start = nuni_str_bytes(text) + node.at, *end = start + nuni_json_size(node), *p = start;
    double x = 0;
    /* It is a number: its digits need no more tests. Most have no exponent and at most 19 of them. */
    int below = *p == '-';
    if (end - (p += below) <= 20) {
        uint64_t w = 0;
        while (p < end && (unsigned)(*p - '0') <= 9) w = w * 10 + (uint64_t)(*p++ - '0');
        int places = 0;
        if (p < end && *p == '.') {
            const char *point = ++p;
            while (end - p >= 8) {
                uint64_t eight;
                memcpy(&eight, p, 8);
                /* No letter among them: only a digit has 3 in its upper half. */
                if ((eight & UINT64_C(0xF0F0F0F0F0F0F0F0)) != UINT64_C(0x3030303030303030)) break;
                w = w * 100000000 + nuni_eight_digits(p);
                p += 8;
            }
            while (p < end && (unsigned)(*p - '0') <= 9) w = w * 10 + (uint64_t)(*p++ - '0');
            places = (int)(p - point);
        }
        if (p == end && end - start - below - (places != 0) <= 19) {
            /* Clinger's: both are exact, and one division is rounded once. */
            static const double ten[] = {1, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18};
            if (w <= UINT64_C(1) << 53) x = (double)w / ten[places];
            else if (!nuni_decimal_quick(w, -places, &x)) nuni_double_read(start + below, end, &x);
            return below ? -x : x;
        }
    }
    nuni_double_read(start, end, &x);
    return x;
}

/* Writing. Each takes a text and gives it with something at its end. */

/* Room for `more` bytes at the end of `s`, whose length is then to be set. */
static char *nuni_json_end(nuni_w *s, size_t more) {
    size_t n = (size_t)nuni_str_len(*s);
    if (more > (size_t)INT64_MAX - n) nuni_out_of_memory();
    *s = nuni_str_reserve(*s, n + more);
    return (char *)(NUNI_F(*s) + 1) + n;
}

/* An empty text with room for a short one, so that it is not moved at every doubling from 8 bytes. */
static nuni_w nuni_json_start(int64_t unused) {
    (void)unused;
    nuni_w s = nuni_str_reserve(nuni_str_of("", 0), 256);
    NUNI_F(s)[0] = 0;
    return s;
}

/* Copies `n` bytes, at most 16, if all are plain. Its two loads overlap. */
static inline int nuni_json_copy_short(char *o, const char *p, size_t n) {
    uint64_t a, b;
    if (n >= 8) {
        memcpy(&a, p, 8);
        memcpy(&b, p + n - 8, 8);
        if (nuni_json_stops(a) | nuni_json_stops(b)) return 0;
        memcpy(o, &a, 8);
        memcpy(o + n - 8, &b, 8);
    } else if (n >= 4) {
        uint32_t x, y;
        memcpy(&x, p, 4);
        memcpy(&y, p + n - 4, 4);
        if (nuni_json_stops(x | (uint64_t)y << 32)) return 0;
        memcpy(o, &x, 4);
        memcpy(o + n - 4, &y, 4);
    } else {
        for (size_t i = 0; i < n; i++) {
            if ((unsigned char)p[i] < 32 || p[i] == '"' || p[i] == '\\') return 0;
            o[i] = p[i];
        }
    }
    return 1;
}

/* Adds `piece` in quotes, a comma before it if `comma`, and a colon after it if `colon`. */
static inline nuni_w nuni_json_quote(nuni_w s, nuni_w piece, int comma, int colon) {
    const char *p = nuni_str_bytes(piece), *end = p + nuni_str_len(piece);
    /* Room for a piece without escapes. */
    size_t left = (size_t)(end - p);
    char *o = nuni_json_end(&s, left + 4);
    if (comma) *o++ = ',';
    *o++ = '"';
    if (left <= 16 && nuni_json_copy_short(o, p, left)) {
        o += left;
        goto done;
    }
    for (;;) {
        const char *stop = nuni_json_plain(p, end);
        size_t run = (size_t)(stop - p);
        memcpy(o, p, run);
        o += run;
        if (stop == end) break;
        NUNI_F(s)[0] = (nuni_w)(o - (char *)(NUNI_F(s) + 1));
        p = stop + 1;
        o = nuni_json_end(&s, (size_t)(end - p) + 8);
        unsigned char c = (unsigned char)*stop;
        char letter = c == '"' || c == '\\' ? (char)c : c == '\n' ? 'n' : c == '\t' ? 't' : c == '\r' ? 'r' : c == '\b' ? 'b' : c == '\f' ? 'f' : 0;
        *o++ = '\\';
        if (letter) {
            *o++ = letter;
        } else {
            static const char hex[] = "0123456789abcdef";
            memcpy(o, "u00", 3);
            o[3] = hex[c >> 4];
            o[4] = hex[c & 15];
            o += 5;
        }
    }
done:
    *o++ = '"';
    if (colon) *o++ = ':';
    NUNI_F(s)[0] = (nuni_w)(o - (char *)(NUNI_F(s) + 1));
    nuni_drop(piece);
    return s;
}

static nuni_w nuni_json_push_string(nuni_w s, nuni_w piece) { return nuni_json_quote(s, piece, 0, 0); }
static nuni_w nuni_json_push_name(nuni_w s, int64_t first, nuni_w name) { return nuni_json_quote(s, name, first != NUNI_TRUE, 1); }

static nuni_w nuni_json_push_int(nuni_w s, int64_t x) {
    uint64_t n = x < 0 ? 0 - (uint64_t)x : (uint64_t)x;
    char digits[24], *end = digits + sizeof digits, *p = nuni_dec_digits(end, n);
    if (x < 0) *--p = '-';
    nuni_w length = (nuni_w)nuni_str_len(s) + (nuni_w)(end - p);
    memcpy(nuni_json_end(&s, (size_t)(end - p)), p, (size_t)(end - p));
    NUNI_F(s)[0] = length;
    return s;
}

/* JSON has no NaN and no infinity. */
/* A whole number is written as it is, and not as the shortest that a Float is read from: `1000000000000000128` for `1000000000000000100`,
 * which would be another Int. */
static size_t nuni_json_write_float(char *out, double x) {
    if (!(fabs(x) > 0x1p53 && fabs(x) <= 0x1p63)) return nuni_double_write(out, x);
    char *at = out, buf[20], *end = buf + sizeof buf;
    if (x < 0) *at++ = '-';
    char *digits = nuni_dec_digits(end, (uint64_t)fabs(x));
    memcpy(at, digits, (size_t)(end - digits));
    return (size_t)(at - out) + (size_t)(end - digits);
}

static nuni_w nuni_json_push_float(nuni_w s, double x) {
    /* Write directly when the full scratch allowance already fits. Near
     * the end, reserve only the actual length to avoid premature growth. */
    size_t used = (size_t)nuni_str_len(s);
    unsigned shift = NUNI_H(s)->tag;
    if (shift && used + 32 <= ((size_t)1 << shift) && nuni_unique(s)) {
        char *out = (char *)(NUNI_F(s) + 1) + used;
        NUNI_F(s)[0] = used + nuni_json_write_float(out, x);
        return s;
    }
    char text[32];
    size_t n = nuni_json_write_float(text, x);
    nuni_w length = (nuni_w)nuni_str_len(s) + n;
    memcpy(nuni_json_end(&s, n), text, n);
    NUNI_F(s)[0] = length;
    return s;
}
