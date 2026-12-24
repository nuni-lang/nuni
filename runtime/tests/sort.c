/* Sort a tail with offsets and shared or unique blocks. The first word points
 * to the original position, so it also checks stability and ownership. */
static void check_sort(size_t n, uint64_t mask, int share) {
    elmx_w block = ELMX_EMPTY;
    int64_t keys[260];
    for (size_t i = 0; i < n + 3; i++) {
        elmx_w id = elmx_con(0, 0, 1);
        ELMX_F(id)[0] = i;
        uint64_t bits = (i % 73) * UINT64_C(0x9e3779b97f4a7c15);
        keys[i] = (int64_t)(bits & mask);
        block = elmx_list_add(block, (elmx_w[]){id, ~i, (elmx_w)keys[i]}, 3, 1);
    }
    if (share) elmx_dup(block);
    elmx_list xs = elmx_list_sort_int((elmx_list){block, 3}, 2, 0);
    int64_t last = INT64_MIN;
    size_t prev = 0;
    for (size_t i = 0; i < n; i++) {
        elmx_w *row = elmx_list_words(xs.block, xs.at + i, 3);
        size_t id = ELMX_F(row[0])[0];
        if (id < 3 || id >= n + 3 || row[1] != ~id || row[2] != (elmx_w)keys[id]) abort();
        if (keys[id] < last || (keys[id] == last && id <= prev)) abort();
        last = keys[id];
        prev = id;
    }
    elmx_drop(xs.block);
    if (share) {
        for (size_t i = 0; i < n + 3; i++)
            if (ELMX_F(elmx_list_item(block, i, 0, 3))[0] != i) abort();
        elmx_drop(block);
    }
}

static void elmx_program(void) {
    for (size_t n = 1; n <= 257; n++) {
        for (int share = 0; share <= 1; share++) {
            check_sort(n, UINT64_MAX, share);
            check_sort(n, UINT64_C(0x80000000000000ff), share);
            check_sort(n, UINT64_C(0xff00), share);
        }
    }
    printf("%zu left\n", elmx_live_objects());
}
