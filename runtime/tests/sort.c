/* Sort a tail with offsets and shared or unique blocks. The first word points
 * to the original position, so it also checks stability and ownership. */
static void check_sort(size_t n, uint64_t mask, int share, int floats) {
    nuni_w block = NUNI_EMPTY;
    int64_t keys[260];
    for (size_t i = 0; i < n + 3; i++) {
        nuni_w id = nuni_con(0, 0, 1);
        NUNI_F(id)[0] = i;
        uint64_t bits = (i % 73) * UINT64_C(0x9e3779b97f4a7c15);
        /* Of no bits: the two zeros, which are equal. */
        keys[i] = mask ? (int64_t)(bits & mask) : i % 3 == 0 ? INT64_MIN : 0;
        block = nuni_list_add(block, (nuni_w[]){id, ~i, (nuni_w)keys[i]}, 3, 1);
    }
    if (share) nuni_dup(block);
    nuni_list xs = (floats ? nuni_list_sort_float : nuni_list_sort_int)((nuni_list){block, 3}, 2, 0);
    size_t prev = 0;
    for (size_t i = 0; i < n; i++) {
        nuni_w *row = nuni_list_words(xs.block, xs.at + i, 3);
        size_t id = NUNI_F(row[0])[0];
        if (id < 3 || id >= n + 3 || row[1] != ~id || row[2] != (nuni_w)keys[id]) abort();
        if (i > 0) {
            int64_t a = keys[prev], b = keys[id];
            int64_t order = floats ? nuni_float_compare(nuni_bits_float(a), nuni_bits_float(b)) : nuni_int_compare(a, b);
            if (order == NUNI_GT || (order == NUNI_EQ && id <= prev)) abort();
        }
        prev = id;
    }
    nuni_drop(xs.block);
    if (share) {
        for (size_t i = 0; i < n + 3; i++)
            if (NUNI_F(nuni_list_item(block, i, 0, 3))[0] != i) abort();
        nuni_drop(block);
    }
}

static void nuni_program(void) {
    for (size_t n = 1; n <= 257; n++) {
        for (int share = 0; share <= 1; share++) {
            for (int floats = 0; floats <= 1; floats++) {
                check_sort(n, UINT64_MAX, share, floats);
                check_sort(n, UINT64_C(0x80000000000000ff), share, floats);
                check_sort(n, UINT64_C(0xff00), share, floats);
                check_sort(n, 0, share, floats);
                /* The infinities and many NaNs. */
                check_sort(n, UINT64_C(0xfff0000000000001), share, floats);
            }
        }
    }
    printf("%zu left\n", nuni_live_objects());
}
