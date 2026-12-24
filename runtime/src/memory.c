/* The memory a program may use (language.md, What stops a program; Part III, Memory): one
 * number, found once at start, shared between the runtime, the stack and live data. */

/* The size `text` writes, decimal digits then optionally K, M or G (powers of 1024), into
 * `bytes`: NULL, or why `text` is not one. */
static const char *elmx_parse_size(const char *text, size_t *bytes) {
    size_t n = 0;
    const char *c = text;
    for (; *c >= '0' && *c <= '9'; c++)
        if (__builtin_mul_overflow(n, 10, &n) || __builtin_add_overflow(n, (size_t)(*c - '0'), &n))
            return "too large";
    int shift = *c == 'K' ? 10 : *c == 'M' ? 20 : *c == 'G' ? 30 : 0;
    if (c == text || c[shift != 0] != 0) return "not a size (bytes, or a count of K, M or G)";
    if (n > SIZE_MAX >> shift) return "too large";
    if (n == 0) return "zero";
    *bytes = n << shift;
    return NULL;
}

/* The size of `limit`, a cgroup's memory.max, into `*memory` if smaller: `max`, a file that
 * cannot be read or a text that is no size set no limit. */
static void elmx_cgroup_file(const char *limit, size_t *memory) {
    FILE *f = fopen(limit, "r");
    if (f == NULL) return;
    char line[32];
    size_t bytes;
    if (fgets(line, sizeof line, f) != NULL) {
        line[strcspn(line, "\n")] = 0;
        if (elmx_parse_size(line, &bytes) == NULL && bytes < *memory) *memory = bytes;
    }
    fclose(f);
}

/* The same of a cgroup's cpu.max, `quota period`: the cores that is, a part of one counted whole. */
static void elmx_cgroup_quota(const char *limit, size_t *cores) {
    FILE *f = fopen(limit, "r");
    if (f == NULL) return;
    unsigned long long quota, period;
    if (fscanf(f, "%llu %llu", &quota, &period) == 2 && period > 0 && quota > 0) {
        size_t n = (size_t)((quota - 1) / period + 1);
        if (n < *cores) *cores = n;
    }
    fclose(f);
}

/* The smallest limit `ask` finds in the files `name` of the cgroup v2 group `self` (a
 * /proc/<pid>/cgroup file) names and of every group above it, under the hierarchy mounted at
 * `root`; SIZE_MAX for none. */
static size_t elmx_cgroup_least(const char *self, const char *root, const char *name,
                                void (*ask)(const char *, size_t *)) {
    size_t least = SIZE_MAX;
    FILE *f = fopen(self, "r");
    if (f == NULL) return least;
    char line[4096], path[4096 + 64];
    while (fgets(line, sizeof line, f) != NULL) {
        if (strncmp(line, "0::/", 4) != 0) continue;
        line[strcspn(line, "\n")] = 0;
        int n = snprintf(path, sizeof path, "%s%s", root, line + 3);
        size_t top = strlen(root);
        if (n < 0 || (size_t)n >= sizeof path) break;
        for (size_t end = (size_t)n;;) {
            while (end > top && path[end - 1] == '/') end--;
            strcpy(path + end, name);
            ask(path, &least);
            if (end == top) break;
            while (end > top && path[end - 1] != '/') end--;
        }
        break;
    }
    fclose(f);
    return least;
}

static size_t elmx_cgroup_memory(const char *self, const char *root) {
    return elmx_cgroup_least(self, root, "/memory.max", elmx_cgroup_file);
}

static size_t elmx_cgroup_cores(const char *self, const char *root) {
    return elmx_cgroup_least(self, root, "/cpu.max", elmx_cgroup_quota);
}

/* The smallest of the limits the environment sets on the process (its cgroups', RLIMIT_AS
 * and RLIMIT_DATA) and its machine's physical memory. */
static size_t elmx_machine_memory(void) {
    size_t memory = elmx_cgroup_memory("/proc/self/cgroup", "/sys/fs/cgroup");
    long pages = sysconf(_SC_PHYS_PAGES), page = sysconf(_SC_PAGESIZE);
    if (pages > 0 && page > 0 && (size_t)pages <= SIZE_MAX / (size_t)page && (size_t)pages * (size_t)page < memory)
        memory = (size_t)pages * (size_t)page;
    for (int i = 0; i < 2; i++) {
        struct rlimit limit;
        if (getrlimit(i == 0 ? RLIMIT_AS : RLIMIT_DATA, &limit) == 0 && limit.rlim_cur != RLIM_INFINITY &&
            limit.rlim_cur < memory)
            memory = (size_t)limit.rlim_cur;
    }
    return memory;
}

/* The program's memory: `ELMX_MEMORY` when set and not empty, else the machine's. A
 * malformed `ELMX_MEMORY` stops the program before it runs. */
static size_t elmx_memory(void) {
    const char *text = getenv("ELMX_MEMORY");
    if (text == NULL || *text == 0) return elmx_machine_memory();
    size_t memory;
    const char *why = elmx_parse_size(text, &memory);
    if (why != NULL) {
        elmx_say("ELMX_MEMORY: ", why, strlen(why));
        _exit(2);
    }
    return memory;
}

/* The shares of the memory: an eighth is the runtime's own, an eighth, at most 1 GiB, the
 * stack's, and live data may fill three quarters. */

#define ELMX_STACK_MAX ((size_t)1 << 30)

static size_t elmx_live_limit;
static size_t elmx_stack_bytes;

static void elmx_share_memory(void) {
    size_t memory = elmx_memory();
    elmx_live_limit = memory - memory / 4;
    elmx_stack_bytes = memory / 8 < ELMX_STACK_MAX ? memory / 8 : ELMX_STACK_MAX;
}
