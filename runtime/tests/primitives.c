/* Append to the runtime translation unit. Check numeric corner cases that
 * otherwise depend on how the compiler types or folds literals. */
static void expect(int ok, const char *what) {
    if (!ok) elmx_internal(what);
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
    elmx_w rest = elmx_cons_word(elmx_str_of("e", 1), ELMX_NIL_WORD);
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

static void arrays(void) {
    elmx_w a = elmx_array_new(1);
    expect(a == elmx_array_push(a, 42, 0), "unique push reuses buffer");
    expect(a == elmx_array_set(a, 0, 99, 0), "unique set reuses buffer");
    elmx_dup(a);
    elmx_w b = elmx_array_set(a, 0, 77, 0);
    expect(a != b && elmx_array_get(a, 0) == 99 && elmx_array_get(b, 0) == 77,
           "shared set copies");
    elmx_drop(b);
    for (int i = 1; i < 100000; ++i) a = elmx_array_push(a, i, 0);
    expect(elmx_array_length(a) == 100000 && elmx_array_get(a, 99999) == 99999, "growth");
    elmx_drop(a);
    a = elmx_array_new(0);
    for (int i = 0; i < 500; ++i) a = elmx_array_push(a, elmx_array_new(0), 1);
    elmx_dup(a);
    b = elmx_array_push(a, elmx_array_get(a, 0), 1);
    elmx_drop(a);
    b = elmx_array_set(b, 0, elmx_array_new(0), 1);
    elmx_w item = elmx_array_get(b, 500);
    elmx_drop(b);
    expect(elmx_array_length(item) == 0, "get keeps the element alive");
    elmx_drop(item);
}

static void elmx_program(void) {
    arrays();
    strings();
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
