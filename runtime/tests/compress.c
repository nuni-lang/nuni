/* Compressed and back, whole and in parts of any size, in each format; and what is cut short, damaged, too large or
 * followed by something else. */
static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static uint64_t seed = 9;
static uint32_t rnd(uint32_t n) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return (uint32_t)(seed >> 33) % n;
}

static const int formats[] = {NUNI_GZIP_FORMAT, NUNI_ZLIB_FORMAT, 0 /* deflate alone */, NUNI_ZSTD_FORMAT};

static nuni_w packed(int format, nuni_w s) { return format == NUNI_ZSTD_FORMAT ? nuni_zstd_whole(s) : nuni_deflate_whole(format, s); }
static nuni_w unpacked(int format, int64_t limit, nuni_w s) {
    return format == NUNI_ZSTD_FORMAT ? nuni_unzstd_whole(limit, s) : nuni_inflate_whole(format, limit, s);
}

/* Of few or many different bytes, or all the same. */
static nuni_w any(int64_t n) {
    char *to;
    nuni_w s = nuni_str_new(n, &to);
    uint32_t kinds = (uint32_t[]){1, 3, 256}[rnd(3)];
    for (int64_t i = 0; i < n; i++) to[i] = (char)(rnd(4) && i > 9 ? to[i - 9] : (char)rnd(kinds));
    return s;
}

static int same(nuni_w a, nuni_w b) { return nuni_str_eq(a, b) == NUNI_TRUE; }

/* All that a stream makes of `s`, given in parts of at most `most` bytes; `*why` is 0, or why it stopped. */
static nuni_w streamed(int format, int packs, nuni_w s, uint32_t most, int64_t *why) {
    int64_t packer = format == NUNI_ZSTD_FORMAT ? nuni_zstd_open(packs) : nuni_deflate_open(format, packs);
    int64_t n = nuni_str_len(s), at = 0;
    nuni_w out = nuni_str_of("", 0);
    *why = 0;
    for (int ends = 0; !ends && *why == 0;) {
        int64_t size = 1 + rnd(most);
        ends = size >= n - at;
        if (ends) size = n - at;
        nuni_w part = nuni_str_of(nuni_str_bytes(s) + at, size);
        for (int64_t from = 0; from >= 0;) {
            out = nuni_str_append(out, nuni_pack_step(packer, part, from, ends));
            from = nuni_pack_at(packer);
            if (from < -1) *why = -1 - from;
        }
        nuni_drop(part);
        at += size;
    }
    nuni_pack_close(packer);
    return out;
}

static void refused(int format, int64_t limit, nuni_w s, int64_t why, const char *what) {
    nuni_w none = unpacked(format, limit, s);
    expect(nuni_str_len(none) == 0 && nuni_pack_problem(0) == why, what);
    nuni_drop(none);
}

static void one(int format, int64_t n) {
    int64_t why;
    nuni_w s = any(n), small = packed(format, s), back = unpacked(format, n, small);
    expect(same(back, s) && nuni_pack_problem(0) == 0, "whole, and back");
    nuni_drop(back);

    nuni_w parts = streamed(format, 1, s, rnd(2) ? 50 : 100000, &why);
    expect(why == 0, "a stream that compresses");
    back = unpacked(format, n, parts);
    expect(same(back, s), "in parts, and back as a whole");
    nuni_drop(back);
    back = streamed(format, 0, parts, rnd(2) ? 50 : 100000, &why);
    expect(same(back, s) && why == 0, "in parts, and back in parts");
    nuni_drop(back);
    nuni_drop(parts);

    if (n > 0) refused(format, n - 1, small, NUNI_TOO_LARGE, "larger than the limit");
    int64_t size = nuni_str_len(small);
    nuni_w cut = nuni_str_of(nuni_str_bytes(small), rnd((uint32_t)size));
    refused(format, n, cut, NUNI_CUT_SHORT, "cut short");
    nuni_drop(streamed(format, 0, cut, 100, &why));
    expect(why == NUNI_CUT_SHORT, "a stream that is cut short");
    nuni_drop(cut);

    /* Two after the other are one for gzip and zstd, and else a mistake. */
    nuni_dup(small);
    nuni_w two = nuni_str_append(small, small);
    back = unpacked(format, 2 * n, two);
    if (format == NUNI_GZIP_FORMAT || format == NUNI_ZSTD_FORMAT) {
        nuni_dup(s);
        nuni_dup(s);
        nuni_w twice = nuni_str_append(s, s);
        expect(same(back, twice) && nuni_pack_problem(0) == 0, "two after the other");
        nuni_drop(twice);
        nuni_drop(streamed(format, 0, two, 60, &why));
        expect(why == 0, "two after the other in parts");
    } else {
        expect(nuni_str_len(back) == 0 && nuni_pack_problem(0) == NUNI_DAMAGED, "more after the end");
    }
    nuni_drop(back);

    /* A byte that is another. gzip and zlib have a checksum, the others may give something else, but nothing breaks. */
    ((char *)(NUNI_F(two) + 1))[rnd((uint32_t)size)] ^= (char)(1 + rnd(255));
    nuni_w half = nuni_str_piece(two, 0, size);
    back = unpacked(format, 4 * n + 100, half);
    if (format == NUNI_ZLIB_FORMAT) expect(nuni_pack_problem(0) != 0 || same(back, s), "damaged, and nobody said so");
    nuni_drop(back);
    nuni_drop(streamed(format, 0, half, 60, &why));
    nuni_drop(half);
    nuni_drop(two);
    nuni_drop(s);
}

static void nuni_program(void) {
    for (int f = 0; f < 4; f++) {
        for (int64_t n = 0; n < 200; n++) one(formats[f], n);
        for (int i = 0; i < 40; i++) one(formats[f], 200 + rnd(300000));
    }
    nuni_w s = nuni_str_of("123456789", 9), first = nuni_str_of("1234", 4), rest = nuni_str_of("56789", 5);
    expect(nuni_crc32(0, s) == 0xCBF43926 && nuni_crc32(nuni_crc32(0, first), rest) == 0xCBF43926, "CRC-32");
    nuni_drop(rest);
    nuni_drop(first);
    nuni_drop(s);
    printf("%zu left\n", nuni_live_objects());
}
