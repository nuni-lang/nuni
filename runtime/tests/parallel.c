/* A list made by all cores: whatever the size and however uneven the work, each element is there once, what the results
 * share with what was there before is counted, and the heaps of the other threads become ours. */

#define SHARED 50

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static nuni_w before[SHARED];
static int64_t uneven;
/* The parts in the order in which they had their turn. */
static int64_t turns[1 << 16];
static int64_t took;

/* The part from `args[0]` on, `args[1]` long: a list of objects, each with its number and one of those that were there. */
static nuni_w make(nuni_w self, const nuni_w *args) {
    int64_t start = (int64_t)args[0], count = (int64_t)args[1];
    nuni_w held = NUNI_F(self)[1];
    nuni_dup(held);
    nuni_drop(self);
    nuni_w to = NUNI_EMPTY, own = nuni_str_of("its own", 7);
    for (int64_t i = start; i < start + count; i++) {
        /* Some take much longer, and leave holes in the heap. */
        for (int64_t k = uneven && i % 97 == 0 ? 2000 : i % 3; k > 0; k--) nuni_drop(nuni_con(0, 0, 1 + (size_t)(k % 30)));
        nuni_w x = nuni_con(1, 3, 4);
        NUNI_F(x)[0] = NUNI_BLOCK(held)->at[i % SHARED];
        NUNI_F(x)[1] = own;
        NUNI_F(x)[2] = i % 5 ? 1 : before[(i / 5) % SHARED];
        NUNI_F(x)[3] = (nuni_w)i;
        for (int k = 0; k < 3; k++) nuni_dup(NUNI_F(x)[k]);
        to = nuni_list_add(to, &x, 1, 1);
    }
    nuni_drop(own);
    nuni_drop(held);
    nuni_turn();
    turns[took++] = start;
    return to;
}
static const uint8_t pointer[2] = {0, 0};
static const nuni_info info = {make, 2, 1, pointer};

/* Every page that was used is full, or in the list of its size, or empty in the pool; and with no other thread at work all that
 * is held is ours. */
static void whole(void) {
    size_t out = 0, found = 0;
    for (nuni_segment *s = nuni_segments; s != NULL; s = s->next)
        for (size_t i = 1; i < (s == nuni_segments ? nuni_segment_used : NUNI_PAGES); i++) {
            /* A heap that grows leaves some out on its way to large ones. */
            out += s->pages[i].words != 0;
            found += s->pages[i].used > 0 && s->pages[i].full;
        }
    for (size_t i = 0; i <= NUNI_SMALL; i++)
        for (nuni_page *p = nuni_sizes[i]; p != NULL && p != &nuni_no_page; p = p->next) found++;
    for (nuni_page *p = nuni_pool.first; p != NULL; p = p->next) found += p->words != 0;
    expect(out == found, "a page is lost");
    expect(nuni_live_bytes == nuni_all_live(), "bytes are counted wrongly");
}

static uint64_t seed = 5;
static uint32_t rnd(uint32_t n) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return (uint32_t)(seed >> 33) % n;
}

static void nuni_program(void) {
    nuni_w to = NUNI_EMPTY;
    for (int i = 0; i < SHARED; i++) {
        before[i] = nuni_con(0, 0, 1);
        NUNI_F(before[i])[0] = (nuni_w)i;
        nuni_dup(before[i]);
        to = nuni_list_add(to, &before[i], 1, 1);
    }
    nuni_w work = nuni_closure(&info, 1, 1);
    NUNI_F(work)[1] = to;
    size_t live = nuni_live_objects();
    expect(nuni_list_parts(0, work) == 0 && nuni_list_parts(1, work) == 0, "parts of one element");
    for (int round = 0; round < 300; round++) {
        int64_t size = round < 40 ? 2 + round : round % 50 == 0 ? 200000 : 2 + rnd(3000), next = 0;
        uneven = round % 2;
        took = 0;
        int64_t parts = nuni_list_parts(size, work);
        if (parts == 0) continue; /* There is one core. */
        expect(took == parts, "a part is made twice, or not");
        for (int64_t i = 1; i < took; i++) expect(turns[i - 1] < turns[i], "out of turn");
        nuni_w made[2048];
        expect(parts <= 2048, "too many cores for this test");
        for (int64_t p = 0; p < parts; p++) made[p] = nuni_list_part(p);
        int64_t counts[SHARED] = {0};
        for (int64_t p = 0; p < parts; p++) {
            nuni_block *b = NUNI_BLOCK(made[p]);
            for (int64_t i = 0; i < b->end; i++, next++) {
                nuni_w x = b->at[i];
                expect((int64_t)NUNI_F(x)[3] == next && NUNI_F(x)[0] == before[next % SHARED] && nuni_rc(x) == 1, "another element");
                expect(nuni_str_len(NUNI_F(x)[1]) == 7, "another text");
                expect(!((NUNI_H(x)->large | NUNI_H(NUNI_F(x)[1])->large) & (NUNI_LOCAL | NUNI_SEEN)), "a mark is left");
                counts[next % SHARED]++;
                if (next % 5 == 0) counts[(next / 5) % SHARED]++;
            }
        }
        expect(next == size, "another size");
        whole();
        for (int i = 0; i < SHARED; i++) expect(nuni_rc(before[i]) == 2 + counts[i], "what was there is counted wrongly");
        /* In any order, among other work: the pages of the others are ours. */
        for (int64_t p = parts - 1; p >= 0; p--) {
            nuni_drop(nuni_con(0, 0, 1 + (size_t)rnd(40)));
            nuni_drop(made[p]);
        }
        for (int i = 0; i < SHARED; i++) expect(nuni_rc(before[i]) == 2, "a count is left");
        expect(nuni_live_objects() == live, "an object is left");
        whole();
    }
    nuni_drop(work);
    for (int i = 0; i < SHARED; i++) nuni_drop(before[i]);
    printf("%zu left\n", nuni_live_objects());
}
