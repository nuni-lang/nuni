/* The runtime's memory: counts, iterative freeing, partial applications, immortal values and
 * the live limit. Compiled after the runtime; prints a line per check passed, and
 * ends in the out-of-memory trap. */

static void expect(int ok, const char *what) {
    if (!ok) elmx_internal(what);
}

/* Every object freed. */
static void expect_empty(const char *what) {
    expect(elmx_live_objects() == 0, what);
    elmx_write(1, what, strlen(what));
    elmx_write(1, "\n", 1);
}

static elmx_w text(const char *s) { return elmx_str_of(s, (int64_t)strlen(s)); }

/* Use many blocks so a recursive drop would still overflow the test thread's stack. */
static elmx_list int_list(int64_t n) {
    elmx_list list = ELMX_NO_LIST;
    while (n > 0) {
        int64_t start = n > 64 ? n - 64 : 0;
        elmx_w block = elmx_list_block((size_t)(n - start), 0, 1, 0);
        for (elmx_w i = (elmx_w)start; i < (elmx_w)n; i++)
            block = elmx_list_add(block, &i, 1, 0);
        list = elmx_list_end(block, list);
        n = start;
    }
    return list;
}

static struct {
    elmx_w h;
    elmx_w len;
    char b[3];
} hi = {ELMX_STATIC_HDR(ELMX_STRING, 0, 0), 2, "hi"};

static void static_objects_and_immediates_are_not_counted(void) {
    elmx_w s = (elmx_w)&hi;
    elmx_dup(s);
    elmx_drop(s);
    elmx_drop(s);
    elmx_drop(ELMX_EMPTY);
    expect(ELMX_H(s)->rc == 0, "a static object keeps no count");
    expect_empty("static objects and immediates are not counted");
}

static void the_last_drop_frees_what_only_it_held(void) {
    elmx_w shared = text("shared");
    elmx_w b = text("b");
    elmx_list tail = elmx_list_cons(&b, ELMX_NO_LIST, 1, 1);
    elmx_list list = elmx_list_end(elmx_list_add(ELMX_EMPTY, &shared, 1, 1), tail);
    elmx_dup(shared);
    elmx_dup(list.block);
    elmx_drop(list.block);
    expect(elmx_live_objects() == 4, "a shared list survives one drop");
    elmx_drop(list.block);
    expect(elmx_live_objects() == 1 && ELMX_H(shared)->rc == 1, "a shared head survives its list");
    elmx_drop(shared);
    expect_empty("the last drop frees what only it held");
}

/* On a thread of its own, which has a heap of its own: it frees what it made. */
static void *make_and_drop_list(void *unused) {
    (void)unused;
    elmx_heap_start();
    elmx_drop((elmx_w)int_list(10000000).block);
    expect_empty("a list of 10^7 is freed on a stack of 64 KiB");
    free(elmx_dead.items);
    elmx_heap_end();
    return NULL;
}

static void a_long_list_is_freed_on_a_small_stack(void) {
    pthread_attr_t attr;
    pthread_t thread;
    if (pthread_attr_init(&attr) != 0 || pthread_attr_setstacksize(&attr, (size_t)1 << 16) != 0 ||
        pthread_create(&thread, &attr, make_and_drop_list, NULL) != 0 || pthread_join(thread, NULL) != 0)
        elmx_internal("a thread of 64 KiB");
}

/* A function of a `String` and an `Int` captured, then a `String`, an `Int`, a `Float` and a
 * `List Int`: as compiled closure code, it consumes itself and its arguments. */
static elmx_w mixed_code(elmx_w self, const elmx_w *a);

static const elmx_info mixed = {mixed_code, 5, (const uint8_t[]){1, 0, 0, 1, 0}};

static elmx_w mixed_code(elmx_w self, const elmx_w *a) {
    const elmx_w k[] = {ELMX_F(self)[1], ELMX_F(self)[2]};
    elmx_take_captures(self);
    int64_t sum = elmx_str_len(k[0]) + (int64_t)k[1] + elmx_str_len(a[0]) + (int64_t)a[1] +
                  (int64_t)elmx_word_float(a[2]) + elmx_list_length((elmx_list){a[3], (int64_t)a[4]});
    elmx_drop(k[0]);
    elmx_drop(a[0]);
    elmx_drop(a[3]);
    return (elmx_w)sum;
}

/* The closure of `mixed` holding "abc" and 10, applied to "de", 20 and 1.5. */
static elmx_w mixed_pap(void) {
    elmx_w c = elmx_closure(&mixed, 1, 2);
    ELMX_F(c)[1] = text("abc");
    ELMX_F(c)[2] = 10;
    const elmx_w args[] = {text("de"), 20, elmx_float_word(1.5)};
    return elmx_apply(c, 3, args);
}

static void partial_applications_own_what_they_hold(void) {
    elmx_w p = mixed_pap();
    expect(ELMX_H(p)->kind == ELMX_PAP && elmx_live_objects() == 4, "a partial application");
    elmx_drop(p);
    expect_empty("a partial application's drop frees its pointer-like arguments only");
    p = mixed_pap();
    elmx_dup(p);
    elmx_list tail = elmx_list_rest(int_list(4));
    const elmx_w last[] = {tail.block, (elmx_w)tail.at};
    expect(elmx_apply(p, 2, last) == 3 + 10 + 2 + 20 + 1 + 3, "a shared partial application applied");
    expect(elmx_live_objects() == 4, "a shared partial application survives its application");
    elmx_drop(p);
    expect_empty("applying a shared partial application consumes its reference");
}

static void top_level_values_are_immortal_until_released(void) {
    elmx_w x = text("x");
    elmx_list list = elmx_list_cons(&x, ELMX_NO_LIST, 1, 1);
    elmx_w first = elmx_immortal(list.block);
    elmx_w second = elmx_con(0, 2, 3);
    ELMX_F(second)[0] = first;
    ELMX_F(second)[1] = text("y");
    ELMX_F(second)[2] = (elmx_w)list.at;
    elmx_immortal(second);
    elmx_dup(first);
    elmx_drop(first);
    elmx_drop(second);
    expect(ELMX_H(first)->rc == 0 && elmx_live_objects() == 4, "immortal values are not counted");
    elmx_release_globals();
    expect_empty("top-level values are immortal until released");
}

/* A count that would pass 2^31 - 1 stops counting: the object is never freed. */
static void a_count_that_overflows_sticks(void) {
    elmx_w s = text("stuck");
    ELMX_H(s)->rc = INT32_MAX;
    elmx_dup(s);
    expect(ELMX_H(s)->rc == 0 && elmx_stuck == 1, "a count that overflows sticks");
    elmx_drop(s);
    expect(elmx_live_objects() == 1, "a stuck object is never freed");
    elmx_free(ELMX_H(s));
    elmx_stuck = 0;
    expect_empty("a count that overflows sticks");
}

/* Out of memory is live data past the live limit, never what a program allocated over its
 * life. */
static void the_live_limit_holds_live_bytes(void) {
    char *bytes;
    for (int i = 0; i < 4; i++) elmx_drop(elmx_str_new((int64_t)(elmx_live_limit / 2), &bytes));
    expect_empty("allocating twice the live limit, freeing as it goes, fits");
    elmx_str_new((int64_t)(elmx_live_limit / 2), &bytes);
    elmx_str_new((int64_t)(elmx_live_limit / 2), &bytes);
    elmx_internal("past the live limit, yet no trap");
}

static void elmx_program(void) {
    static_objects_and_immediates_are_not_counted();
    the_last_drop_frees_what_only_it_held();
    a_long_list_is_freed_on_a_small_stack();
    partial_applications_own_what_they_hold();
    top_level_values_are_immortal_until_released();
    a_count_that_overflows_sticks();
    the_live_limit_holds_live_bytes();
}
