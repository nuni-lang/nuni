/* Append to the runtime translation unit. Check numeric corner cases that
 * otherwise depend on how the compiler types or folds literals. */
static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static void integer_is(int64_t value, const char *expected) {
    nuni_w s = nuni_from_int(value);
    expect((size_t)nuni_str_len(s) == strlen(expected) &&
           !memcmp(nuni_str_bytes(s), expected, strlen(expected)), expected);
    nuni_drop(s);
}

static void format_is(double value, const char *expected) {
    nuni_w s = nuni_from_float(value);
    expect((size_t)nuni_str_len(s) == strlen(expected) &&
           !memcmp(nuni_str_bytes(s), expected, strlen(expected)), expected);
    nuni_drop(s);
}

static void parse_is(const char *text, double expected) {
    nuni_w s = nuni_str_of(text, (int64_t)strlen(text));
    nuni_w result = nuni_parse_float(s);
    nuni_drop(s);
    expect(nuni_tag(result) == NUNI_JUST, text);
    double actual = nuni_word_float(NUNI_F(result)[0]);
    expect(isnan(expected) ? isnan(actual) : NUNI_F(result)[0] == nuni_float_word(expected), text);
    nuni_drop(result);
}

static void parse_fails(const char *text) {
    nuni_w s = nuni_str_of(text, (int64_t)strlen(text));
    expect(nuni_parse_float(s) == NUNI_NOTHING_WORD, text);
    nuni_drop(s);
}

static void strings(void) {
    char bytes[512];
    for (size_t i = 0; i < sizeof bytes; i++) bytes[i] = (char)('a' + i % 26);
    nuni_w root = nuni_str_of(bytes, 512);
    nuni_w tail = nuni_str_slice(100, 512, root);
    nuni_w middle = nuni_str_slice(1, -1, tail);
    expect(NUNI_H(middle)->kind == NUNI_SLICE && NUNI_F(middle)[1] == root,
           "view of view retains the flat root");
    nuni_w tiny = nuni_str_slice(0, 40, middle);
    expect(NUNI_H(tiny)->kind == NUNI_STRING, "a small piece releases the large parent");
    nuni_drop(root);
    nuni_drop(tail);
    expect(!memcmp(nuni_str_bytes(middle), bytes + 101, 410), "view survives both parents");
    nuni_w flat = nuni_str_of(bytes + 101, 410);
    expect(nuni_str_eq(flat, middle) == NUNI_TRUE &&
           nuni_str_compare(flat, middle) == NUNI_EQ, "flat and view compare equally");
    nuni_w grown = nuni_str_push(middle, 0x1F34B);
    nuni_dup(grown);
    nuni_w changed = nuni_str_push(grown, '!');
    expect(nuni_str_len(grown) == 414 && nuni_str_len(changed) == 415 &&
           nuni_str_at(grown, 410) == 0x1F34B, "push preserves shared values");
    nuni_drop(changed);
    nuni_w same = nuni_str_append(grown, nuni_str_of("x", 1));
    expect(same == grown, "unique append uses spare capacity");
    nuni_dup(same);
    changed = nuni_str_append(same, nuni_str_of("y", 1));
    expect(changed != same && nuni_str_len(same) == 415, "shared prefix preserved");
    nuni_drop(changed);
    nuni_w view = nuni_str_piece(same, 0, 128);
    changed = nuni_str_append(same, view);
    expect(changed != same && !memcmp(nuni_str_bytes(changed) + 415, bytes + 101, 128),
           "append a view of the prefix");
    nuni_drop(changed);
    same = nuni_str_append(nuni_str_of("a", 1), nuni_str_of("b", 1));
    nuni_w e = nuni_str_of("e", 1);
    nuni_list rest = nuni_list_cons(&e, NUNI_NO_LIST, 1, 1);
    grown = nuni_str_append_many(same, nuni_str_of("c", 1), nuni_str_of("d", 1), rest);
    expect(same == grown && nuni_str_len(grown) == 5 &&
           !memcmp(nuni_str_bytes(grown), "abcde", 5), "chain reuses the unique prefix");
    nuni_dup(grown);
    grown = nuni_str_append(grown, grown);
    expect(nuni_str_len(grown) == 10 && !memcmp(nuni_str_bytes(grown), "abcdeabcde", 10),
           "aliased append");
    nuni_drop(grown);
    nuni_drop(flat);
    nuni_drop(tiny);
    for (int n = 0; n < 34; ++n) {
        nuni_w a = nuni_str_of(bytes, n);
        nuni_w b = nuni_str_of(bytes, n);
        nuni_dup(a);
        nuni_dup(b);
        nuni_w both = nuni_str_append(a, b);
        expect(nuni_str_len(both) == 2*n && !memcmp(nuni_str_bytes(both), bytes, n) &&
               !memcmp(nuni_str_bytes(both) + n, bytes, n), "short append");
        expect(nuni_str_compare(a, b) == NUNI_EQ, "short comparison");
        for (int i = 0; i < n; ++i) {
            char *p = (char *)(NUNI_F(b) + 1);
            p[i]++;
            expect(nuni_str_compare(a, b) == NUNI_LT && nuni_str_compare(b, a) == NUNI_GT &&
                   nuni_str_eq(a, b) == NUNI_FALSE, "short key mismatch");
            p[i]--;
        }
        nuni_drop(both);
        nuni_drop(a);
        nuni_drop(b);
    }
}

static nuni_w text(const char *s) { return nuni_str_of(s, (int64_t)strlen(s)); }

static void pieces_are(nuni_list pieces, const char **expected, int64_t count) {
    expect(pieces.at == 0 && nuni_list_length(pieces) == count, "piece count and position");
    nuni_list l = pieces;
    for (int64_t i = 0; i < count; i++, l = nuni_list_rest(l)) {
        nuni_w piece = *nuni_list_words(l.block, l.at, 1);
        size_t n = strlen(expected[i]);
        expect(nuni_str_len(piece) == (int64_t)n && !memcmp(nuni_str_bytes(piece), expected[i], n),
               "piece in order");
    }
    nuni_drop(pieces.block);
}

static nuni_w index_at(nuni_list positions, int64_t i) {
    nuni_list at = nuni_list_seek(positions, i);
    return nuni_list_item(at.block, at.at, 0, 1);
}

static void list_primitives(void) {
    nuni_w empty = text(""), comma = text(","), s = text(",é,,🍋,");
    pieces_are(nuni_str_split(empty, empty), NULL, 0);
    pieces_are(nuni_str_split(empty, s), (const char *[]){",", "é", ",", ",", "🍋", ","}, 6);
    pieces_are(nuni_str_split(comma, s), (const char *[]){"", "é", "", "🍋", ""}, 5);
    pieces_are(nuni_str_lines(empty), (const char *[]){""}, 1);
    nuni_list positions = nuni_str_indexes(comma, s);
    expect(positions.at == 0 && nuni_list_length(positions) == 4 &&
           index_at(positions, 0) == 0 && index_at(positions, 3) == 5,
           "scalar indexes in a block");
    nuni_drop(positions.block);
    expect(nuni_list_empty(nuni_str_indexes(empty, s)), "no indexes for the empty substring");
    nuni_drop(empty);
    nuni_drop(comma);
    nuni_drop(s);

    s = text("x\r\ny\rz\n\r");
    nuni_list lines = nuni_str_lines(s);
    nuni_drop(s);
    pieces_are(lines, (const char *[]){"x", "y", "z", "", ""}, 5);

    /* Grow past the initial block and follow two different interior positions. */
    nuni_w sep = text("::");
    s = text("skip::e::f::g::h::i::j");
    nuni_list fields = nuni_str_split(sep, s);
    positions = nuni_str_indexes(sep, s);
    nuni_drop(s);
    nuni_drop(sep);
    expect(nuni_list_length(positions) == 6 && index_at(positions, 5) == 19,
           "index block grows");
    nuni_drop(positions.block);
    nuni_w skip = text("skip"), d = text("d");
    nuni_w front = nuni_list_add(NUNI_EMPTY, &skip, 1, 1);
    front = nuni_list_add(front, &d, 1, 1);
    nuni_list rest = nuni_list_end(front, nuni_list_rest(fields));
    nuni_dup(rest.block);
    nuni_w joined = nuni_str_append_many(text("a"), text("b"), text("c"), nuni_list_rest(rest));
    expect(nuni_str_len(joined) == 10 && !memcmp(nuni_str_bytes(joined), "abcdefghij", 10),
           "append from an interior position through a shared tail");
    nuni_drop(joined);
    pieces_are(rest, (const char *[]){"skip", "d", "e", "f", "g", "h", "i", "j"}, 8);
}

/* Exercise word boundaries, the counter's 31-word batches, and growth
 * through both page cells and large buffers. The final view is unaligned. */
static void utf8_growth(void) {
    nuni_w s = nuni_str_of("", 0);
    int64_t scalars[] = { 'x', 0x7FF, 0x800, 0x10FFFF, 0 };
    for (int i = 0; i < 2048; i++) {
        s = nuni_str_push(s, scalars[i % 5]);
        expect(nuni_str_char_count(s) == i + 1, "UTF-8 length across buffer growth");
    }
    nuni_w view = nuni_str_piece(s, 1, nuni_str_len(s));
    nuni_drop(s);
    expect(nuni_str_char_count(view) == 2047, "UTF-8 length of an unaligned slice");
    int64_t offset = 0;
    for (int i = 1; i < 2048; i++) {
        int64_t c = nuni_str_at(view, offset);
        expect(c == scalars[i % 5], "UTF-8 prefix survived growth");
        offset += nuni_char_width(c);
    }
    expect(offset == nuni_str_len(view), "UTF-8 cursor ends at byte length");
    nuni_drop(view);
}

static void list_writes(void) {
    nuni_list a = {nuni_list_block(1, 0, 1, 0), 0};
    nuni_w block = a.block;
    a = nuni_list_push(a, &(nuni_w){42}, 1, 0);
    expect(a.block == block, "unique push reuses buffer");
    a = nuni_list_set(a, 0, &(nuni_w){99}, 1, 0);
    expect(a.block == block, "unique set reuses buffer");
    nuni_dup(a.block);
    nuni_list b = nuni_list_set(a, 0, &(nuni_w){77}, 1, 0);
    expect(a.block != b.block && index_at(a, 0) == 99 && index_at(b, 0) == 77,
           "shared set copies");
    nuni_drop(b.block);
    for (nuni_w i = 1; i < 1000000; ++i) a = nuni_list_push(a, &i, 1, 0);
    expect(nuni_list_length(a) == 1000000 && index_at(a, 999999) == 999999, "growth");
    nuni_drop(a.block);

    /* Share a pointer element with both versions, replace it, and retain the last reference. */
    a = NUNI_NO_LIST;
    for (int i = 0; i < 500; ++i) {
        nuni_w s = text("kept");
        a = nuni_list_push(a, &s, 1, 1);
    }
    nuni_dup(a.block);
    nuni_w first = index_at(a, 0);
    nuni_dup(first);
    b = nuni_list_push(a, &first, 1, 1);
    nuni_drop(a.block);
    nuni_w other = text("other");
    b = nuni_list_set(b, 0, &other, 1, 1);
    nuni_w item = index_at(b, 500);
    nuni_dup(item);
    nuni_drop(b.block);
    expect(nuni_str_len(item) == 4 && !memcmp(nuni_str_bytes(item), "kept", 4),
           "get keeps the element alive");
    nuni_drop(item);
}

static void nuni_program(void) {
    list_writes();
    strings();
    list_primitives();
    utf8_growth();
    expect(nuni_div(INT64_MIN, -1) == INT64_MIN && nuni_remainder_by(-1, INT64_MIN) == 0,
           "minimum signed integer divided by -1");
    expect(nuni_mod_by(INT64_MIN, 1) == INT64_MIN + 1, "minimum modulus");
    expect(nuni_pow(-1, INT64_MIN) == 1 && nuni_pow(2, INT64_MAX) == 0, "large exponents");
    expect(nuni_div(INT64_MIN, 0) == 0 && nuni_mod_by(0, -7) == 0 &&
           nuni_remainder_by(0, 7) == 0, "zero divisors");
    expect(nuni_shift_left(-1, 1) == INT64_MIN && nuni_shift_right_logical(32, -1) == UINT32_MAX &&
           nuni_shift_right_logical(65, -1) == INT64_MAX && nuni_shift_right(63, INT64_MIN) == -1 &&
           nuni_shift_left(64, INT64_MIN) == INT64_MIN, "masked 64-bit shifts");
    expect(nuni_complement(INT64_MIN) == INT64_MAX && nuni_bit_and(-1, INT64_MIN) == INT64_MIN &&
           nuni_bit_or(1, INT64_MIN) == INT64_MIN + 1 && nuni_bit_xor(-1, INT64_MAX) == INT64_MIN,
           "full-width bit operations");
    expect(nuni_round(nextafter(0.5, 0)) == 0 && nuni_round(-0.5) == 0 &&
           nuni_round(nextafter(-0.5, -1)) == -1 && nuni_round(-2.5) == -2, "rounding");
    expect(nuni_floor(NAN) == 0 && nuni_ceiling(INFINITY) == INT64_MAX &&
           nuni_truncate(-INFINITY) == INT64_MIN && nuni_round(0x1p63) == INT64_MAX, "saturation");
    expect(isnan(nuni_float_pow(1, NAN)) && isnan(nuni_float_pow(-1, INFINITY)), "Math.pow");
    integer_is(0, "0");
    integer_is(-10, "-10");
    integer_is(1000000000, "1000000000");
    integer_is(INT64_MIN, "-9223372036854775808");
    integer_is(INT64_MAX, "9223372036854775807");
    format_is(-0.0, "0");
    format_is(0x1p-1074, "5e-324");
    format_is(0x1p-25, "2.9802322387695312e-8");
    format_is(0x1.fffffffffffffp1023, "1.7976931348623157e+308");
    char long_decimal[130];
    memset(long_decimal, '0', sizeof long_decimal);
    long_decimal[128] = '7';
    long_decimal[129] = 0;
    parse_is(long_decimal, 7);
    nuni_w digits = nuni_str_of(long_decimal, 129);
    nuni_w integer = nuni_parse_int(digits);
    expect(nuni_tag(integer) == NUNI_JUST && NUNI_F(integer)[0] == 7, "leading zeros");
    nuni_drop(digits);
    nuni_drop(integer);
    parse_is("-0", -0.0);
    parse_is("1.e2", 100);
    parse_is("-.5", -0.5);
    parse_fails("0X1000000000000081");
    parse_fails("0Xb");
    parse_fails("0xFF");
    parse_is("NaN", NAN);
    parse_is("+Infinity", INFINITY);
    parse_is("1e400", INFINITY);
    expect(nuni_live_objects() == 0, "primitive results released");
    nuni_write(1, "ok\n", 3);
}
