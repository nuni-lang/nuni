/* Append to the runtime translation unit. Check numeric corner cases that
 * otherwise depend on how the compiler types or folds literals. */
static void expect(int ok, const char *what) {
    if (!ok) elmx_internal(what);
}

static void integer_is(int64_t value, const char *expected) {
    elmx_w s = elmx_from_int(value);
    expect((size_t)elmx_str_len(s) == strlen(expected) &&
           !memcmp(elmx_str_bytes(s), expected, strlen(expected)), expected);
    elmx_drop(s);
}

static void format_is(double value, const char *expected) {
    elmx_w s = elmx_from_float(value);
    expect((size_t)elmx_str_len(s) == strlen(expected) &&
           !memcmp(elmx_str_bytes(s), expected, strlen(expected)), expected);
    elmx_drop(s);
}

static void parse_is(const char *text, double expected) {
    elmx_w s = elmx_str_of(text, (int64_t)strlen(text));
    elmx_w result = elmx_parse_float(s);
    elmx_drop(s);
    expect(elmx_tag(result) == ELMX_JUST, text);
    double actual = elmx_word_float(ELMX_F(result)[0]);
    expect(isnan(expected) ? isnan(actual) : ELMX_F(result)[0] == elmx_float_word(expected), text);
    elmx_drop(result);
}

static void parse_fails(const char *text) {
    elmx_w s = elmx_str_of(text, (int64_t)strlen(text));
    expect(elmx_parse_float(s) == ELMX_NOTHING_WORD, text);
    elmx_drop(s);
}

static void strings(void) {
    char bytes[512];
    for (size_t i = 0; i < sizeof bytes; i++) bytes[i] = (char)('a' + i % 26);
    elmx_w root = elmx_str_of(bytes, 512);
    elmx_w tail = elmx_str_slice(100, 512, root);
    elmx_w middle = elmx_str_slice(1, -1, tail);
    expect(ELMX_H(middle)->kind == ELMX_SLICE && ELMX_F(middle)[1] == root,
           "view of view retains the flat root");
    elmx_w tiny = elmx_str_slice(0, 40, middle);
    expect(ELMX_H(tiny)->kind == ELMX_STRING, "a small piece releases the large parent");
    elmx_drop(root);
    elmx_drop(tail);
    expect(!memcmp(elmx_str_bytes(middle), bytes + 101, 410), "view survives both parents");
    elmx_w flat = elmx_str_of(bytes + 101, 410);
    expect(elmx_str_eq(flat, middle) == ELMX_TRUE &&
           elmx_str_compare(flat, middle) == ELMX_EQ, "flat and view compare equally");
    elmx_w grown = elmx_str_push(middle, 0x1F34B);
    elmx_dup(grown);
    elmx_w changed = elmx_str_push(grown, '!');
    expect(elmx_str_len(grown) == 414 && elmx_str_len(changed) == 415 &&
           elmx_str_at(grown, 410) == 0x1F34B, "push preserves shared values");
    elmx_drop(changed);
    elmx_w same = elmx_str_append(grown, elmx_str_of("x", 1));
    expect(same == grown, "unique append uses spare capacity");
    elmx_dup(same);
    changed = elmx_str_append(same, elmx_str_of("y", 1));
    expect(changed != same && elmx_str_len(same) == 415, "shared prefix preserved");
    elmx_drop(changed);
    elmx_w view = elmx_str_piece(same, 0, 128);
    changed = elmx_str_append(same, view);
    expect(changed != same && !memcmp(elmx_str_bytes(changed) + 415, bytes + 101, 128),
           "append a view of the prefix");
    elmx_drop(changed);
    same = elmx_str_append(elmx_str_of("a", 1), elmx_str_of("b", 1));
    elmx_w e = elmx_str_of("e", 1);
    elmx_list rest = elmx_list_cons(&e, ELMX_NO_LIST, 1, 1);
    grown = elmx_str_append_many(same, elmx_str_of("c", 1), elmx_str_of("d", 1), rest);
    expect(same == grown && elmx_str_len(grown) == 5 &&
           !memcmp(elmx_str_bytes(grown), "abcde", 5), "chain reuses the unique prefix");
    elmx_dup(grown);
    grown = elmx_str_append(grown, grown);
    expect(elmx_str_len(grown) == 10 && !memcmp(elmx_str_bytes(grown), "abcdeabcde", 10),
           "aliased append");
    elmx_drop(grown);
    elmx_drop(flat);
    elmx_drop(tiny);
    for (int n = 0; n < 34; ++n) {
        elmx_w a = elmx_str_of(bytes, n);
        elmx_w b = elmx_str_of(bytes, n);
        elmx_dup(a);
        elmx_dup(b);
        elmx_w both = elmx_str_append(a, b);
        expect(elmx_str_len(both) == 2*n && !memcmp(elmx_str_bytes(both), bytes, n) &&
               !memcmp(elmx_str_bytes(both) + n, bytes, n), "short append");
        expect(elmx_str_compare(a, b) == ELMX_EQ, "short comparison");
        for (int i = 0; i < n; ++i) {
            char *p = (char *)(ELMX_F(b) + 1);
            p[i]++;
            expect(elmx_str_compare(a, b) == ELMX_LT && elmx_str_compare(b, a) == ELMX_GT &&
                   elmx_str_eq(a, b) == ELMX_FALSE, "short key mismatch");
            p[i]--;
        }
        elmx_drop(both);
        elmx_drop(a);
        elmx_drop(b);
    }
}

static elmx_w text(const char *s) { return elmx_str_of(s, (int64_t)strlen(s)); }

static void pieces_are(elmx_list pieces, const char **expected, int64_t count) {
    expect(pieces.at == 0 && elmx_list_length(pieces) == count, "piece count and position");
    elmx_list l = pieces;
    for (int64_t i = 0; i < count; i++, l = elmx_list_rest(l)) {
        elmx_w piece = *elmx_list_words(l.block, l.at, 1);
        size_t n = strlen(expected[i]);
        expect(elmx_str_len(piece) == (int64_t)n && !memcmp(elmx_str_bytes(piece), expected[i], n),
               "piece in order");
    }
    elmx_drop(pieces.block);
}

static elmx_w index_at(elmx_list positions, int64_t i) {
    elmx_list at = elmx_list_seek(positions, i);
    return elmx_list_item(at.block, at.at, 0, 1);
}

static void list_primitives(void) {
    elmx_w empty = text(""), comma = text(","), s = text(",é,,🍋,");
    pieces_are(elmx_str_split(empty, empty), NULL, 0);
    pieces_are(elmx_str_split(empty, s), (const char *[]){",", "é", ",", ",", "🍋", ","}, 6);
    pieces_are(elmx_str_split(comma, s), (const char *[]){"", "é", "", "🍋", ""}, 5);
    pieces_are(elmx_str_lines(empty), (const char *[]){""}, 1);
    elmx_list positions = elmx_str_indexes(comma, s);
    expect(positions.at == 0 && elmx_list_length(positions) == 4 &&
           index_at(positions, 0) == 0 && index_at(positions, 3) == 5,
           "scalar indexes in a block");
    elmx_drop(positions.block);
    expect(elmx_list_empty(elmx_str_indexes(empty, s)), "no indexes for the empty substring");
    elmx_drop(empty);
    elmx_drop(comma);
    elmx_drop(s);

    s = text("x\r\ny\rz\n\r");
    elmx_list lines = elmx_str_lines(s);
    elmx_drop(s);
    pieces_are(lines, (const char *[]){"x", "y", "z", "", ""}, 5);

    /* Grow past the initial block and follow two different interior positions. */
    elmx_w sep = text("::");
    s = text("skip::e::f::g::h::i::j");
    elmx_list fields = elmx_str_split(sep, s);
    positions = elmx_str_indexes(sep, s);
    elmx_drop(s);
    elmx_drop(sep);
    expect(elmx_list_length(positions) == 6 && index_at(positions, 5) == 19,
           "index block grows");
    elmx_drop(positions.block);
    elmx_w skip = text("skip"), d = text("d");
    elmx_w front = elmx_list_add(ELMX_EMPTY, &skip, 1, 1);
    front = elmx_list_add(front, &d, 1, 1);
    elmx_list rest = elmx_list_end(front, elmx_list_rest(fields));
    elmx_dup(rest.block);
    elmx_w joined = elmx_str_append_many(text("a"), text("b"), text("c"), elmx_list_rest(rest));
    expect(elmx_str_len(joined) == 10 && !memcmp(elmx_str_bytes(joined), "abcdefghij", 10),
           "append from an interior position through a shared tail");
    elmx_drop(joined);
    pieces_are(rest, (const char *[]){"skip", "d", "e", "f", "g", "h", "i", "j"}, 8);
}

/* Exercise word boundaries, the counter's 31-word batches, and growth
 * through both page cells and large buffers. The final view is unaligned. */
static void utf8_growth(void) {
    elmx_w s = elmx_str_of("", 0);
    int64_t scalars[] = { 'x', 0x7FF, 0x800, 0x10FFFF, 0 };
    for (int i = 0; i < 2048; i++) {
        s = elmx_str_push(s, scalars[i % 5]);
        expect(elmx_str_char_count(s) == i + 1, "UTF-8 length across buffer growth");
    }
    elmx_w view = elmx_str_piece(s, 1, elmx_str_len(s));
    elmx_drop(s);
    expect(elmx_str_char_count(view) == 2047, "UTF-8 length of an unaligned slice");
    int64_t offset = 0;
    for (int i = 1; i < 2048; i++) {
        int64_t c = elmx_str_at(view, offset);
        expect(c == scalars[i % 5], "UTF-8 prefix survived growth");
        offset += elmx_char_width(c);
    }
    expect(offset == elmx_str_len(view), "UTF-8 cursor ends at byte length");
    elmx_drop(view);
}

static void list_writes(void) {
    elmx_list a = {elmx_list_block(1, 0, 1, 0), 0};
    elmx_w block = a.block;
    a = elmx_list_push(a, &(elmx_w){42}, 1, 0);
    expect(a.block == block, "unique push reuses buffer");
    a = elmx_list_set(a, 0, &(elmx_w){99}, 1, 0);
    expect(a.block == block, "unique set reuses buffer");
    elmx_dup(a.block);
    elmx_list b = elmx_list_set(a, 0, &(elmx_w){77}, 1, 0);
    expect(a.block != b.block && index_at(a, 0) == 99 && index_at(b, 0) == 77,
           "shared set copies");
    elmx_drop(b.block);
    for (elmx_w i = 1; i < 1000000; ++i) a = elmx_list_push(a, &i, 1, 0);
    expect(elmx_list_length(a) == 1000000 && index_at(a, 999999) == 999999, "growth");
    elmx_drop(a.block);

    /* Share a pointer element with both versions, replace it, and retain the last reference. */
    a = ELMX_NO_LIST;
    for (int i = 0; i < 500; ++i) {
        elmx_w s = text("kept");
        a = elmx_list_push(a, &s, 1, 1);
    }
    elmx_dup(a.block);
    elmx_w first = index_at(a, 0);
    elmx_dup(first);
    b = elmx_list_push(a, &first, 1, 1);
    elmx_drop(a.block);
    elmx_w other = text("other");
    b = elmx_list_set(b, 0, &other, 1, 1);
    elmx_w item = index_at(b, 500);
    elmx_dup(item);
    elmx_drop(b.block);
    expect(elmx_str_len(item) == 4 && !memcmp(elmx_str_bytes(item), "kept", 4),
           "get keeps the element alive");
    elmx_drop(item);
}

static void elmx_program(void) {
    list_writes();
    strings();
    list_primitives();
    utf8_growth();
    expect(elmx_div(INT64_MIN, -1) == INT64_MIN && elmx_remainder_by(-1, INT64_MIN) == 0,
           "minimum signed integer divided by -1");
    expect(elmx_mod_by(INT64_MIN, 1) == INT64_MIN + 1, "minimum modulus");
    expect(elmx_pow(-1, INT64_MIN) == 1 && elmx_pow(2, INT64_MAX) == 0, "large exponents");
    expect(elmx_div(INT64_MIN, 0) == 0 && elmx_mod_by(0, -7) == 0 &&
           elmx_remainder_by(0, 7) == 0, "zero divisors");
    expect(elmx_shift_left(-1, 1) == INT64_MIN && elmx_shift_right_logical(32, -1) == UINT32_MAX &&
           elmx_shift_right_logical(65, -1) == INT64_MAX && elmx_shift_right(63, INT64_MIN) == -1 &&
           elmx_shift_left(64, INT64_MIN) == INT64_MIN, "masked 64-bit shifts");
    expect(elmx_complement(INT64_MIN) == INT64_MAX && elmx_bit_and(-1, INT64_MIN) == INT64_MIN &&
           elmx_bit_or(1, INT64_MIN) == INT64_MIN + 1 && elmx_bit_xor(-1, INT64_MAX) == INT64_MIN,
           "full-width bit operations");
    expect(elmx_round(nextafter(0.5, 0)) == 0 && elmx_round(-0.5) == 0 &&
           elmx_round(nextafter(-0.5, -1)) == -1 && elmx_round(-2.5) == -2, "rounding");
    expect(elmx_floor(NAN) == 0 && elmx_ceiling(INFINITY) == INT64_MAX &&
           elmx_truncate(-INFINITY) == INT64_MIN && elmx_round(0x1p63) == INT64_MAX, "saturation");
    expect(isnan(elmx_float_pow(1, NAN)) && isnan(elmx_float_pow(-1, INFINITY)), "Math.pow");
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
    elmx_w digits = elmx_str_of(long_decimal, 129);
    elmx_w integer = elmx_parse_int(digits);
    expect(elmx_tag(integer) == ELMX_JUST && ELMX_F(integer)[0] == 7, "leading zeros");
    elmx_drop(digits);
    elmx_drop(integer);
    parse_is("-0", -0.0);
    parse_is("1.e2", 100);
    parse_is("-.5", -0.5);
    parse_fails("0X1000000000000081");
    parse_fails("0Xb");
    parse_fails("0xFF");
    parse_is("NaN", NAN);
    parse_is("+Infinity", INFINITY);
    parse_is("1e400", INFINITY);
    expect(elmx_live_objects() == 0, "primitive results released");
    elmx_write(1, "ok\n", 3);
}
