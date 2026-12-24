/* Traps: `elmx: trap <kind>` on stderr and one exit code per kind (language.md, What stops a
 * program). */

static void elmx_write(int fd, const char *bytes, size_t n) {
    while (n > 0) {
        ssize_t k = write(fd, bytes, n);
        if (k <= 0) return;
        bytes += k;
        n -= (size_t)k;
    }
}

/* `elmx: <prefix><what>`, `what` being `n` bytes, as one line on stderr. */
static void elmx_say(const char *prefix, const char *what, size_t n) {
    elmx_write(2, "elmx: ", 6);
    elmx_write(2, prefix, strlen(prefix));
    elmx_write(2, what, n);
    elmx_write(2, "\n", 1);
}

/* Writes what the program printed (host.c). */
static void elmx_flush(void);

static _Noreturn void elmx_trap(const char *kind, int code) {
    elmx_flush();
    elmx_say("trap ", kind, strlen(kind));
    _exit(code);
}

static _Noreturn void elmx_out_of_memory(void) { elmx_trap("out-of-memory", 21); }

/* The incomplete-match trap, a value of any type to its caller. */
static _Noreturn elmx_w elmx_fail(void) { elmx_trap("incomplete-match", 13); }

/* Code no Low program reaches: a broken invariant, never a trap. */
static _Noreturn void elmx_internal(const char *what) {
    elmx_say("internal error: ", what, strlen(what));
    abort();
}
