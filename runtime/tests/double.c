/* The raw JSON functions need no terminator. Compare to the platform conversion
 * independently of String.toFloat and check the shortest output at boundaries. */
static void expect(int yes) {
    if (!yes) elmx_internal("decimal conversion");
}

static void roundtrip(double x, const char *expected) {
    char buffer[32];
    memset(buffer, '?', sizeof buffer);
    size_t n = elmx_double_write(buffer, x);
    expect(n < sizeof buffer && buffer[n] == '?');
    if (expected) expect(n == strlen(expected) && !memcmp(expected, buffer, n));
    if (!isfinite(x)) return;
    double y;
    expect(elmx_double_read(buffer, buffer + n, &y) == buffer + n);
    expect(elmx_float_word(y) == elmx_float_word(x == 0 ? 0 : x));
    buffer[n] = 0;
    expect(elmx_float_word(y) == elmx_float_word(strtod(buffer, NULL)));
}

static void elmx_program(void) {
    const char bounded[] = {'-', '0', '.', '0', 'e', '+', '3', ','};
    double y;
    expect(elmx_double_read(bounded, bounded + sizeof bounded, &y) == bounded + 7 && y == 0 && signbit(y));
    const char *bad[] = {"", " 3", "00", "-01", "1.", ".5", "+1", "-", "-.", "1e", "2E+", "NaN", "Infinity"};
    for (size_t i = 0; i < sizeof bad / sizeof *bad; i++)
        expect(!elmx_double_read(bad[i], bad[i] + strlen(bad[i]), &y));
    const char *hard[] = {
        "1.00000000000000011102230246251565404236316680908203125",
        "1.00000000000000011102230246251565404236316680908203125000001",
        "1.00000000000000033306690738754696212708950042724609375",
        "9007199254740993", "-9223372036854775809", "1.7976931348623159e308",
        "2.2250738585072012e-308", "2.4703282292062327e-324", "2.4703282292062328e-324",
        "-1e-999999999999999999999999999999999999"
    };
    for (size_t i = 0; i < sizeof hard / sizeof *hard; i++) {
        const char *end = hard[i] + strlen(hard[i]);
        expect(elmx_double_read(hard[i], end, &y) == end);
        expect(elmx_float_word(y) == elmx_float_word(strtod(hard[i], NULL)));
    }
    roundtrip(-0.0, "0");
    roundtrip(NAN, "null");
    roundtrip(-INFINITY, "null");
    roundtrip(INFINITY, "null");
    roundtrip(0x1p-1074, "5e-324");
    roundtrip(0x1p-1022, "2.2250738585072014e-308");
    roundtrip(0x1.fffffffffffffp1023, "1.7976931348623157e+308");
    roundtrip(1e-6, "0.000001");
    roundtrip(1e-7, "1e-7");
    roundtrip(1e20, "100000000000000000000");
    roundtrip(1e21, "1e+21");
    /* Halfway decimals, a carry into a shorter representation, and
     * adjacent values on each side of an asymmetric interval. */
    roundtrip(0x1.0000000000001p+50, "1125899906842624.2");
    roundtrip(0x1.0000000000003p+50, "1125899906842624.8");
    roundtrip(0x1.fffffffffffffp-1, "0.9999999999999999");
    roundtrip(0x1.0000000000001p0, "1.0000000000000002");
    roundtrip(0x1p-100, "7.888609052210118e-31");
    roundtrip(1e23, "1e+23");
    roundtrip(0x1p-1073, "1e-323");
    uint64_t state = 123456789;
    for (int i = 0; i < 100000; i++) {
        state = state * UINT64_C(6364136223846793005) + 1;
        roundtrip(elmx_word_float(state), NULL);
    }
    elmx_write(1, "ok\n", 3);
}
