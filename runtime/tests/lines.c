/* The count determines exactly how many slots lines writes. Exercise CRLF
 * across vector and accumulator boundaries, including a full lane of ends. */
static void check_lines(const char *b, int64_t n) {
    nuni_w s = nuni_str_of(b, n);
    nuni_list all = nuni_str_lines(s), rest = all;
    nuni_drop(s);
    for (int64_t i = 0;;) {
        int64_t start = i;
        while (i < n && b[i] != '\r' && b[i] != '\n') i++;
        if (nuni_list_empty(rest)) nuni_internal("missing line");
        nuni_w line = nuni_list_item(rest.block, rest.at, 0, 1);
        if (nuni_str_len(line) != i - start || memcmp(nuni_str_bytes(line), b + start, (size_t)(i - start)))
            nuni_internal("line bytes");
        rest = nuni_list_rest(rest);
        if (i == n) break;
        if (b[i++] == '\r' && i < n && b[i] == '\n') i++;
    }
    if (!nuni_list_empty(rest)) nuni_internal("extra line");
    nuni_drop(all.block);
}

static void nuni_program(void) {
    char b[8200];
    memset(b, '\n', sizeof b);
    check_lines(b, sizeof b);
    for (size_t i = 0; i < sizeof b; i++) b[i] = "abc\r\n\rdefg\n"[i % 11];
    for (int i = 0; i < 64; i++) {
        check_lines(b, i);
        check_lines(b + i, 8128 + i % 8);
    }
    if (nuni_live_objects()) nuni_internal("lines kept");
    nuni_write(1, "ok\n", 3);
}
