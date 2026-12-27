/* Traps: `nuni: trap <kind>` on stderr and one exit code per kind. */

static void nuni_write(int fd, const char *bytes, size_t n) {
    while (n > 0) {
        ssize_t k = write(fd, bytes, n);
        if (k <= 0) return;
        bytes += k;
        n -= (size_t)k;
    }
}

/* Writes the `count` parts of one line together, so that threads do not mix theirs. */
static void nuni_write_line(int fd, struct iovec *part, int count) {
    while (count > 0) {
        ssize_t k = writev(fd, part, count);
        if (k < 0) return;
        for (; count > 0 && (size_t)k >= part->iov_len; count--) k -= (ssize_t)(part++)->iov_len;
        if (count == 0) return;
        if (k == 0 && part->iov_len == 0) continue;
        part->iov_base = (char *)part->iov_base + k;
        part->iov_len -= (size_t)k;
    }
}

/* `nuni: <prefix><what>`, `what` being `n` bytes, as one line on stderr. */
static void nuni_say(const char *prefix, const char *what, size_t n) {
    struct iovec line[] = {{"nuni: ", 6}, {(char *)prefix, strlen(prefix)}, {(char *)what, n}, {"\n", 1}};
    nuni_write_line(2, line, 4);
}

/* Writes what the program printed (host.c). */
static void nuni_flush(void);
static void nuni_flush_last(void);
/* Has the terminal show what is typed again, if it does not (host.c). */
static void nuni_show(void);

/* Waits until this thread's part of a list comes first (parallel.c). */
#ifdef NUNI_TEAM
static void nuni_turn(void);
#else
static inline void nuni_turn(void) {}
#endif

/* Names the functions of the program it is in (where.c). */
static void nuni_say_where(void);

static _Noreturn void nuni_trap_now(const char *kind, int code) {
    /* Several threads may run out of memory together: one says so, and ends the others. */
    static atomic_flag ending = ATOMIC_FLAG_INIT;
    while (atomic_flag_test_and_set(&ending)) pause();
    nuni_show();
    nuni_flush();
    nuni_say("trap ", kind, strlen(kind));
    nuni_say_where();
    _exit(code);
}

static _Noreturn void nuni_trap(const char *kind, int code) {
    nuni_turn();
    nuni_trap_now(kind, code);
}

/* At once: those before may need memory too. */
static _Noreturn void nuni_out_of_memory(void) { nuni_trap_now("out-of-memory", 21); }

/* The incomplete-match trap, a value of any type to its caller. */
static _Noreturn nuni_w nuni_fail(void) { nuni_trap("incomplete-match", 13); }

/* Code no Low program reaches: a broken invariant, never a trap. */
static _Noreturn void nuni_internal(const char *what) {
    nuni_show();
    nuni_say("internal error: ", what, strlen(what));
    abort();
}
