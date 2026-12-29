/* What the compiler of C has to do right across functions. GCC 16.2 takes the first number of `across_piece` for 0 in all calls, as one
 * is 0 and the others come from a comparison with 0 (Command.Cc has the flag against it). */
static __attribute__((noinline)) int64_t across_piece(int64_t from, int64_t to) { return to - from; }

static __attribute__((noinline)) int64_t across_slice(int64_t from, int64_t to, int64_t size) {
    if (from < 0) from = 0;
    if (to > size) to = size;
    return from >= to ? 0 : across_piece(from, to);
}

static void nuni_program(void) {
    int64_t n = (int64_t)nuni_argc + 1;
    printf("%lld %lld %lld\n", (long long)across_slice(0, 1, n), (long long)across_slice(1, 2, n), (long long)across_slice(4, 6, n + 9));
    printf("%zu left\n", nuni_live_objects());
}
