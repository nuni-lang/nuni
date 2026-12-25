/* Enough room for a float directly, a tight fit, growth and a shared prefix. */
static void nuni_program(void) {
    for (int n = 220; n <= 256; n++) {
        for (int alias = 0; alias <= 1; alias++) {
            nuni_w s = nuni_json_start(0);
            for (int i = 0; i < n; i++) s = nuni_str_push(s, ' ');
            if (alias) nuni_dup(s);
            nuni_w result = nuni_json_push_float(s, -1.25);
            if (nuni_str_len(result) != n + 5 || memcmp(nuni_str_bytes(result) + n, "-1.25", 5))
                nuni_internal("float at buffer end");
            if (alias) {
                if (s == result || nuni_str_len(s) != n) nuni_internal("shared JSON prefix");
                nuni_drop(s);
            }
            nuni_drop(result);
        }
    }
    nuni_write(1, "ok\n", 3);
}
