/* JSON: what is read and written again is the same, what is none is refused at its place, and a string ends
 * where it does, wherever that is in the 8 or 16 bytes that are looked at together. */
static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static uint64_t seed = 3;
static uint32_t rnd(uint32_t n) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return (uint32_t)(seed >> 33) % n;
}

static nuni_w text(const char *b) { return nuni_str_of(b, (int64_t)strlen(b)); }

static char *put(char *to, const char *b) {
    size_t n = strlen(b);
    memcpy(to, b, n);
    return to + n;
}

static char *spaces(char *to) {
    static const char *some[] = {"", "", "", " ", "\n", "\r\n\t", "\n                      "};
    return put(to, some[rnd(7)]);
}

/* Each of these as it may be written, and as we write it. */
static const char *strings[][2] = {
    {"\"\"", "\"\""}, {"\"a\"", "\"a\""}, {"\"\\u0041b\"", "\"Ab\""}, {"\"\\/\"", "\"/\""},
    {"\"\\uD83C\\uDF4B\"", "\"\xF0\x9F\x8D\x8B\""}, {"\"\\b\\f\\n\\r\\t\"", "\"\\b\\f\\n\\r\\t\""},
    {"\"\\\"\\\\\"", "\"\\\"\\\\\""}, {"\"exactly 16 bytes\"", "\"exactly 16 bytes\""}, {"\"\\u00e9\"", "\"\xC3\xA9\""},
};
static const char *numbers[][2] = {
    {"0", "0"}, {"-0", "0"}, {"9223372036854775807", "9223372036854775807"}, {"-9223372036854775808", "-9223372036854775808"},
    {"1.5", "1.5"}, {"25e-1", "2.5"}, {"0.1", "0.1"}, {"12345678.12345678", "12345678.12345678"}, {"5e-324", "5e-324"},
};

/* A value made at random, in both ways. */
static void make(char **to, char **want, int depth) {
    uint32_t kind = rnd(depth ? 7 : 5), n = rnd(5);
    *to = spaces(*to);
    if (kind < 3) {
        const char **one = kind == 0 ? strings[rnd(9)] : numbers[rnd(9)];
        *to = put(*to, one[0]);
        *want = put(*want, one[1]);
    } else if (kind < 5) {
        const char *one = ((const char *[]){"true", "false", "null"})[rnd(3)];
        *to = put(*to, one);
        *want = put(*want, one);
    } else {
        *(*to)++ = *(*want)++ = kind == 5 ? '[' : '{';
        for (uint32_t i = 0; i < n; i++) {
            if (i) *(*to)++ = *(*want)++ = ',';
            if (kind == 6) {
                char name[8];
                snprintf(name, sizeof name, "\"n%u\"", i);
                *to = put(put(spaces(*to), name), " :");
                *want = put(put(*want, name), ":");
            }
            make(to, want, depth - 1);
        }
        *to = spaces(*to);
        *(*to)++ = *(*want)++ = kind == 5 ? ']' : '}';
    }
    *to = spaces(*to);
}

/* Writes the value at `at` as a decoder walks through the index. */
static nuni_w written(nuni_w out, nuni_w source, nuni_w index, int64_t at) {
    int64_t kind = nuni_json_kind_at(index, at), end = nuni_json_next(index, at);
    switch (kind) {
        case NUNI_J_NULL: return nuni_str_append(out, text("null"));
        case NUNI_J_BOOL: return nuni_str_append(out, text(nuni_json_bool_at(index, at) ? "true" : "false"));
        case NUNI_J_INT:
            expect(nuni_json_fits(source, index, at), "a number that fits");
            return nuni_json_push_int(out, nuni_json_int(source, index, at));
        case NUNI_J_FLOAT: return nuni_json_push_float(out, nuni_json_float(source, index, at));
        case NUNI_J_STRING: case NUNI_J_ESCAPED:
            return nuni_json_push_string(out, nuni_json_text(source, index, at));
    }
    out = nuni_str_push(out, kind == NUNI_J_ARRAY ? '[' : '{');
    for (int64_t i = at + 1; i < end; i = nuni_json_next(index, i)) {
        if (i > at + 1) out = nuni_str_push(out, ',');
        if (kind == NUNI_J_OBJECT) {
            nuni_w name = nuni_json_text(source, index, i);
            expect(nuni_json_find(source, index, at, name) == i + 1, "a name is found");
            out = nuni_str_push(nuni_json_push_string(out, name), ':');
            i++;
        }
        out = written(out, source, index, i);
    }
    return nuni_str_push(out, kind == NUNI_J_ARRAY ? ']' : '}');
}

static void there_and_back(void) {
    static char b[1 << 20], w[1 << 20];
    char *to = b, *want = w;
    make(&to, &want, 4);
    nuni_w source = nuni_str_of(b, to - b), index = nuni_json_parse(source);
    expect(nuni_str_len(index) > 0, "a text that is JSON is refused");
    nuni_w out = written(nuni_json_start(0), source, index, 0);
    expect(nuni_str_len(out) == want - w && memcmp(nuni_str_bytes(out), w, (size_t)(want - w)) == 0, "read and written");
    nuni_drop(out);
    nuni_drop(index);
    /* Without its end, an array or an object is none. */
    while (to > b && (unsigned char)to[-1] <= ' ') to--;
    if (to[-1] == ']' || to[-1] == '}') {
        for (int64_t n = 0; n < to - b; n += 1 + (n > 60 ? rnd(40) : 0)) {
            nuni_w start = nuni_str_of(b, n);
            index = nuni_json_parse(start);
            expect(nuni_str_len(index) == 0, "the beginning of a value is a value");
            nuni_drop(index);
            nuni_drop(start);
        }
    }
    nuni_drop(source);
}

static void refused(const char *b, int64_t line, int64_t column, const char *reason) {
    nuni_w source = text(b), index = nuni_json_parse(source), why = nuni_json_reason(0);
    expect(nuni_str_len(index) == 0, b);
    expect((size_t)nuni_str_len(why) == strlen(reason) && !memcmp(nuni_str_bytes(why), reason, strlen(reason)), b);
    expect(nuni_json_problem(0) == line && nuni_json_problem(1) == column, b);
    nuni_drop(why);
    nuni_drop(index);
    nuni_drop(source);
}

/* A string of each length, with each byte at each place of it. */
static void ends_of_strings(void) {
    char b[80];
    for (int n = 1; n < 36; n++) {
        for (int at = 0; at < n; at++) {
            for (int c = 1; c < 128; c++) {
                memset(b, 'x', sizeof b);
                b[0] = b[n + 1] = '"';
                b[at + 1] = (char)c;
                nuni_w source = nuni_str_of(b, n + 2), index = nuni_json_parse(source);
                int right = c >= 32 && c != '"' && c != '\\';
                if (c == '\\' && at + 1 < n) right = 0;
                expect((nuni_str_len(index) > 0) == right, "where a string ends");
                if (right) expect(nuni_json_size(nuni_json_nodes(index)[0]) == (uint32_t)n, "how long a string is");
                nuni_drop(index);
                nuni_drop(source);
            }
        }
    }
}

/* Texts of each length with each byte at each place, as we write them: read again they are the same, and there is no
 * control character in what we write. */
static void every_text(void) {
    char b[40];
    for (int n = 1; n < 36; n++) {
        for (int at = 0; at < n; at++) {
            for (int c = 1; c < 128; c++) {
                memset(b, 'x', sizeof b);
                b[at] = (char)c;
                b[n - 1 - at] = (char)c;
                nuni_w source = nuni_json_push_string(nuni_json_start(0), nuni_str_of(b, n)), index = nuni_json_parse(source);
                expect(nuni_str_len(index) == sizeof(nuni_json), "a text that we write is JSON");
                nuni_w back = nuni_json_text(source, index, 0);
                expect(nuni_str_len(back) == n && memcmp(nuni_str_bytes(back), b, (size_t)n) == 0, "a text written and read");
                for (int64_t i = 0; i < nuni_str_len(source); i++) expect(nuni_str_bytes(source)[i] >= 32, "a control character is written");
                nuni_drop(back);
                nuni_drop(index);
                nuni_drop(source);
            }
        }
    }
}

/* Objects of up to 300 names, for which there are three ways to look: all different, then with one of them twice,
 * which may be written in another way. */
static void names_that_repeat(void) {
    static char b[8000];
    for (int n = 2; n < 300; n += n < 20 ? 1 : 1 + (int)rnd(20)) {
        for (int again = -1; again < n; again = again < 0 ? 0 : again + 1 + n / 8) {
            for (int escaped = 0; escaped < 2; escaped++) {
                char *to = put(b, "{");
                for (int i = 0; i < n; i++) to += sprintf(to, "\"name%d\":[%d],", i, i);
                to += again < 0 ? sprintf(to, "\"other\":0}") : sprintf(to, "\"%s%d\":0}", escaped ? "n\\u0061me" : "name", again);
                nuni_w source = nuni_str_of(b, to - b), index = nuni_json_parse(source);
                expect((nuni_str_len(index) > 0) == (again < 0), "a name that is there twice");
                if (again < 0) {
                    /* From the end to the start, against the order in which they are looked for. */
                    for (int i = n - 1; i >= 0; i--) {
                        char one[16];
                        snprintf(one, sizeof one, "name%d", i);
                        nuni_w name = text(one);
                        int64_t at = nuni_json_find(source, index, 0, name);
                        expect(at > 0 && nuni_json_int(source, index, at + 1) == i, "the value of a name");
                        nuni_drop(name);
                    }
                    nuni_w none = text("name");
                    expect(nuni_json_find(source, index, 0, none) == -1, "a name that is not there");
                    nuni_drop(none);
                }
                nuni_drop(index);
                nuni_drop(source);
            }
        }
    }
}

static void deep(int n, int right) {
    static char b[2000];
    memset(b, '[', (size_t)n);
    memset(b + n, ']', (size_t)n);
    nuni_w source = nuni_str_of(b, 2 * n), index = nuni_json_parse(source);
    expect((nuni_str_len(index) > 0) == right, "how deep a value is");
    nuni_drop(index);
    nuni_drop(source);
}

static void nuni_program(void) {
    for (int i = 0; i < 30000; i++) there_and_back();
    ends_of_strings();
    every_text();
    names_that_repeat();
    deep(500, 1);
    deep(501, 0);
    refused("", 1, 1, "the text ends where a value is expected");
    refused("[1,\n 2,\n]", 3, 1, "no value starts like this");
    refused("[\"\xC3\xA9\xF0\x9F\x8D\x8B\", x]", 1, 8, "no value starts like this");
    refused("01", 1, 2, "a number that starts with 0");
    refused("-", 1, 2, "a number without digits");
    refused("1.", 1, 3, "a number without digits after its point");
    refused("1e+", 1, 4, "a number without digits in its exponent");
    refused("1e999", 1, 1, "a number too large for a Float");
    refused("\"\\x\"", 1, 2, "no such escape in a string");
    refused("\"\\uD83C\"", 1, 2, "no such escape in a string");
    refused("\"\\uDF4B\"", 1, 2, "no such escape in a string");
    refused("\"\\uD83C\\u0041\"", 1, 2, "no such escape in a string");
    refused("\"a\nb\"", 1, 3, "a control character in a string");
    refused("\"a", 1, 3, "a string without an end");
    refused("{\"a\" 1}", 1, 6, "a colon is expected after a name");
    refused("{\"a\":1,}", 1, 8, "a name in quotes is expected");
    refused("{\"a\":1 2}", 1, 8, "a comma or } is expected");
    refused("[1 2]", 1, 4, "a comma or ] is expected");
    refused("[1", 1, 3, "an array without an end");
    refused("1 2", 1, 3, "more text after the value");
    refused("{\"a\":1,\n\"a\":2}", 2, 6, "an object that ends here has a name twice");
    /* Whole numbers that no Int has. */
    const char *large[] = {"9223372036854775808", "-9223372036854775809", "18446744073709551616", "100000000000000000000"};
    for (int i = 0; i < 4; i++) {
        nuni_w source = text(large[i]), index = nuni_json_parse(source);
        expect(nuni_str_len(index) > 0 && !nuni_json_fits(source, index, 0), "a number that no Int has");
        nuni_drop(index);
        nuni_drop(source);
    }
    printf("%zu left\n", nuni_live_objects());
}
