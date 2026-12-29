/* The runtime's memory: counts, iterative freeing, partial applications, immortal values and
 * the live limit. Compiled after the runtime; prints a line per check passed, and
 * ends in the out-of-memory trap. */

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

/* Every object freed. */
static void expect_empty(const char *what) {
    expect(nuni_live_objects() == 0, what);
    nuni_write(1, what, strlen(what));
    nuni_write(1, "\n", 1);
}

static nuni_w text(const char *s) { return nuni_str_of(s, (int64_t)strlen(s)); }

/* Use many blocks so a recursive drop would still overflow the test thread's stack. */
static nuni_list int_list(int64_t n) {
    nuni_list list = NUNI_NO_LIST;
    while (n > 0) {
        int64_t start = n > 64 ? n - 64 : 0;
        nuni_w block = nuni_list_block((size_t)(n - start), 0, 1, 0);
        for (nuni_w i = (nuni_w)start; i < (nuni_w)n; i++)
            block = nuni_list_add(block, &i, 1, 0);
        list = nuni_list_end(block, list);
        n = start;
    }
    return list;
}

static struct {
    nuni_w h;
    nuni_w len;
    char b[3];
} hi = {NUNI_STATIC_HDR(NUNI_STRING, 0, 0), 2, "hi"};

static void static_objects_and_immediates_are_not_counted(void) {
    nuni_w s = (nuni_w)&hi;
    nuni_dup(s);
    nuni_drop(s);
    nuni_drop(s);
    nuni_drop(NUNI_EMPTY);
    expect(NUNI_H(s)->rc == 0, "a static object keeps no count");
    expect_empty("static objects and immediates are not counted");
}

static void the_last_drop_frees_what_only_it_held(void) {
    nuni_w shared = text("shared");
    nuni_w b = text("b");
    nuni_list tail = nuni_list_cons(&b, NUNI_NO_LIST, 1, 1);
    nuni_list list = nuni_list_end(nuni_list_add(NUNI_EMPTY, &shared, 1, 1), tail);
    nuni_dup(shared);
    nuni_dup(list.block);
    nuni_drop(list.block);
    expect(nuni_live_objects() == 4, "a shared list survives one drop");
    nuni_drop(list.block);
    expect(nuni_live_objects() == 1 && NUNI_H(shared)->rc == 1, "a shared head survives its list");
    nuni_drop(shared);
    expect_empty("the last drop frees what only it held");
}

/* On a thread of its own, which has a heap of its own: it frees what it made. */
static void *make_and_drop_list(void *unused) {
    (void)unused;
    nuni_heap_start();
    nuni_drop((nuni_w)int_list(10000000).block);
    expect_empty("a list of 10^7 is freed on a small stack");
    free(nuni_dead.items);
    nuni_heap_end();
    return NULL;
}

static void a_long_list_is_freed_on_a_small_stack(void) {
    pthread_attr_t attr;
    pthread_t thread;
    /* ARM wants 128 KiB. */
    size_t least = (size_t)PTHREAD_STACK_MIN, stack = least > (size_t)1 << 16 ? least : (size_t)1 << 16;
    if (pthread_attr_init(&attr) != 0 || pthread_attr_setstacksize(&attr, stack) != 0 ||
        pthread_create(&thread, &attr, make_and_drop_list, NULL) != 0 || pthread_join(thread, NULL) != 0)
        nuni_internal("a thread with a small stack");
}

/* What elements leave to be freed goes before the list, which else would be under it all until its end. */
static void a_list_of_objects_takes_little_of_the_dead_stack(void) {
    nuni_list list = {1, 0};
    for (int i = 0; i < 1000; i++) {
        nuni_w node = nuni_con(0, 3, 3);
        for (int k = 0; k < 3; k++) NUNI_F(node)[k] = text("held");
        list = nuni_list_cons(&node, list, 1, 1);
    }
    nuni_drop(list.block);
    expect(nuni_dead.cap <= 64, "a list of objects takes little of the dead stack");
    expect_empty("a list of objects is freed");
}

/* A function of a `String` and an `Int` captured, then a `String`, an `Int`, a `Float` and a
 * `List Int`: as compiled closure code, it consumes itself and its arguments. */
static nuni_w mixed_code(nuni_w self, const nuni_w *a);

static const nuni_info mixed = {mixed_code, 5, 0, (const uint8_t[]){1, 0, 0, 1, 0}};

static nuni_w mixed_code(nuni_w self, const nuni_w *a) {
    const nuni_w k[] = {NUNI_F(self)[1], NUNI_F(self)[2]};
    nuni_take_captures(self);
    int64_t sum = nuni_str_len(k[0]) + (int64_t)k[1] + nuni_str_len(a[0]) + (int64_t)a[1] +
                  (int64_t)nuni_word_float(a[2]) + nuni_list_length((nuni_list){a[3], (int64_t)a[4]});
    nuni_drop(k[0]);
    nuni_drop(a[0]);
    nuni_drop(a[3]);
    return (nuni_w)sum;
}

/* The closure of `mixed` holding "abc" and 10, applied to "de", 20 and 1.5. */
static nuni_w mixed_pap(void) {
    nuni_w c = nuni_closure(&mixed, 1, 2);
    NUNI_F(c)[1] = text("abc");
    NUNI_F(c)[2] = 10;
    const nuni_w args[] = {text("de"), 20, nuni_float_word(1.5)};
    return nuni_apply(c, 3, args);
}

static void partial_applications_own_what_they_hold(void) {
    nuni_w p = mixed_pap();
    expect(NUNI_H(p)->kind == NUNI_PAP && nuni_live_objects() == 4, "a partial application");
    nuni_drop(p);
    expect_empty("a partial application's drop frees its pointer-like arguments only");
    p = mixed_pap();
    nuni_dup(p);
    nuni_list tail = nuni_list_rest(int_list(4));
    const nuni_w last[] = {tail.block, (nuni_w)tail.at};
    expect(nuni_apply(p, 2, last) == 3 + 10 + 2 + 20 + 1 + 3, "a shared partial application applied");
    expect(nuni_live_objects() == 4, "a shared partial application survives its application");
    nuni_drop(p);
    expect_empty("applying a shared partial application consumes its reference");
}

static void top_level_values_are_immortal_until_released(void) {
    nuni_w x = text("x");
    nuni_list list = nuni_list_cons(&x, NUNI_NO_LIST, 1, 1);
    nuni_w first = nuni_immortal(list.block);
    nuni_w second = nuni_con(0, 2, 3);
    NUNI_F(second)[0] = first;
    NUNI_F(second)[1] = text("y");
    NUNI_F(second)[2] = (nuni_w)list.at;
    nuni_immortal(second);
    nuni_dup(first);
    nuni_drop(first);
    nuni_drop(second);
    expect(NUNI_H(first)->rc == 0 && nuni_live_objects() == 4, "immortal values are not counted");
    nuni_release_globals();
    expect_empty("top-level values are immortal until released");
}

/* A count that would pass 2^31 - 1 stops counting: the object is never freed. */
static void a_count_that_overflows_sticks(void) {
    nuni_w s = text("stuck");
    NUNI_H(s)->rc = INT32_MAX;
    nuni_dup(s);
    expect(NUNI_H(s)->rc == 0 && nuni_stuck == 1, "a count that overflows sticks");
    nuni_drop(s);
    expect(nuni_live_objects() == 1, "a stuck object is never freed");
    nuni_free(NUNI_H(s));
    nuni_stuck = 0;
    expect_empty("a count that overflows sticks");
}

/* Out of memory is live data past the live limit, never what a program allocated over its
 * life. */
static void the_live_limit_holds_live_bytes(void) {
    char *bytes;
    for (int i = 0; i < 4; i++) nuni_drop(nuni_str_new((int64_t)(nuni_live_limit / 2), &bytes));
    expect_empty("allocating twice the live limit, freeing as it goes, fits");
    nuni_str_new((int64_t)(nuni_live_limit / 2), &bytes);
    nuni_str_new((int64_t)(nuni_live_limit / 2), &bytes);
    nuni_internal("past the live limit, yet no trap");
}

/* An object of several threads counts below 0, and goes with its last holder as any other. */
static void a_shared_object_is_freed_by_its_last_holder(void) {
    nuni_w held = nuni_shared_obj(NUNI_STRING, 0, 0, 3);
    NUNI_F(held)[0] = 0;
    nuni_dup(held);
    nuni_dup(held);
    expect(NUNI_H(held)->rc == -3 && nuni_shared_objects == 1, "a shared object counts below 0");
    nuni_drop(held);
    nuni_drop(held);
    expect(NUNI_H(held)->rc == -1 && nuni_shared_objects == 1, "a shared object is held once more");
    nuni_drop(held);
    expect(nuni_shared_objects == 0, "a shared object is freed");
    expect_empty("a shared object is freed by its last holder");
}

static void nuni_program(void) {
    static_objects_and_immediates_are_not_counted();
    the_last_drop_frees_what_only_it_held();
    a_long_list_is_freed_on_a_small_stack();
    a_list_of_objects_takes_little_of_the_dead_stack();
    partial_applications_own_what_they_hold();
    top_level_values_are_immortal_until_released();
    a_count_that_overflows_sticks();
    a_shared_object_is_freed_by_its_last_holder();
    the_live_limit_holds_live_bytes();
}
