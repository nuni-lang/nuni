/* The count determines exactly how many slots lines writes. Exercise CRLF
 * across vector and accumulator boundaries, including a full lane of ends. */
static void check_lines(const char *b, int64_t n) {
    elmx_w s = elmx_str_of(b, n);
    elmx_list all = elmx_str_lines(s), rest = all;
    elmx_drop(s);
    for (int64_t i = 0;;) {
        int64_t start = i;
        while (i < n && b[i] != '\r' && b[i] != '\n') i++;
        if (elmx_list_empty(rest)) elmx_internal("missing line");
        elmx_w line = elmx_list_item(rest.block, rest.at, 0, 1);
        if (elmx_str_len(line) != i - start || memcmp(elmx_str_bytes(line), b + start, (size_t)(i - start)))
            elmx_internal("line bytes");
        rest = elmx_list_rest(rest);
        if (i == n) break;
        if (b[i++] == '\r' && i < n && b[i] == '\n') i++;
    }
    if (!elmx_list_empty(rest)) elmx_internal("extra line");
    elmx_drop(all.block);
}

static void elmx_program(void) {
    char b[8200];
    memset(b, '\n', sizeof b);
    check_lines(b, sizeof b);
    for (size_t i = 0; i < sizeof b; i++) b[i] = "abc\r\n\rdefg\n"[i % 11];
    for (int i = 0; i < 64; i++) {
        check_lines(b, i);
        check_lines(b + i, 8128 + i % 8);
    }
    if (elmx_live_objects()) elmx_internal("lines kept");
    elmx_write(1, "ok\n", 3);
}
