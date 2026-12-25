/* Enough room for a float directly, a tight fit, growth and a shared prefix. */
static void elmx_program(void) {
    for (int n = 220; n <= 256; n++) {
        for (int alias = 0; alias <= 1; alias++) {
            elmx_w s = elmx_json_start(0);
            for (int i = 0; i < n; i++) s = elmx_str_push(s, ' ');
            if (alias) elmx_dup(s);
            elmx_w result = elmx_json_push_float(s, -1.25);
            if (elmx_str_len(result) != n + 5 || memcmp(elmx_str_bytes(result) + n, "-1.25", 5))
                elmx_internal("float at buffer end");
            if (alias) {
                if (s == result || elmx_str_len(s) != n) elmx_internal("shared JSON prefix");
                elmx_drop(s);
            }
            elmx_drop(result);
        }
    }
    elmx_write(1, "ok\n", 3);
}
