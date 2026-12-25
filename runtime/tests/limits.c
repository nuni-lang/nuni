/* The memory a program may use: the sizes NUNI_MEMORY writes, and the cgroup limits read up
 * the tree. Compiled after the runtime; prints a line per check passed. */

#include <sys/stat.h>

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static void passed(const char *what) {
    nuni_write(1, what, strlen(what));
    nuni_write(1, "\n", 1);
}

/* Whether `text` is the size `bytes`. */
static int size_is(const char *text, size_t bytes) {
    size_t read = 0;
    return nuni_parse_size(text, &read) == NULL && read == bytes;
}

/* Whether `text` is no size, for `why`. */
static int no_size(const char *text, const char *why) {
    size_t read = 0;
    const char *got = nuni_parse_size(text, &read);
    return got != NULL && strcmp(got, why) == 0;
}

static void sizes_are_bytes_or_powers_of_1024(void) {
    expect(size_is("4096", 4096) && size_is("1K", 1024) && size_is("3M", (size_t)3 << 20) &&
               size_is("2G", (size_t)2 << 30) && size_is("17179869183G", (size_t)17179869183 << 30),
           "sizes");
    const char *junk = "not a size (bytes, or a count of K, M or G)";
    expect(no_size("", junk) && no_size("x", junk) && no_size("K", junk) && no_size("1T", junk) &&
               no_size("1KB", junk) && no_size(" 1", junk) && no_size("-1", junk),
           "junk");
    expect(no_size("0", "zero") && no_size("0G", "zero"), "zero");
    expect(no_size("18446744073709551616", "too large") && no_size("17179869184G", "too large"), "overflow");
    passed("sizes are bytes or powers of 1024, and anything else is no size");
}

static char dir[] = "/tmp/nuni-limits-XXXXXX";

/* `text` written to `name` under the test's directory. */
static void write_file(const char *name, const char *text) {
    char path[256];
    snprintf(path, sizeof path, "%s/%s", dir, name);
    FILE *f = fopen(path, "w");
    expect(f != NULL && fputs(text, f) >= 0 && fclose(f) == 0, path);
}

static void make_dir(const char *name) {
    char path[256];
    snprintf(path, sizeof path, "%s/%s", dir, name);
    expect(mkdir(path, 0700) == 0, path);
}

static size_t cgroup_memory(void) {
    char self[256], root[256];
    snprintf(self, sizeof self, "%s/self", dir);
    snprintf(root, sizeof root, "%s/fs", dir);
    return nuni_cgroup_memory(self, root);
}

static void a_cgroup_limit_is_the_smallest_up_the_tree(void) {
    expect(mkdtemp(dir) != NULL, "a directory");
    expect(cgroup_memory() == SIZE_MAX, "no cgroup file, no limit");
    make_dir("fs");
    make_dir("fs/a");
    make_dir("fs/a/b");
    make_dir("fs/a/b/c");
    write_file("self", "1:name=systemd:/elsewhere\n0::/a/b/c\n");
    expect(cgroup_memory() == SIZE_MAX, "no memory.max, no limit");
    write_file("fs/a/b/c/memory.max", "2097152\n");
    write_file("fs/a/b/memory.max", "max\n");
    write_file("fs/a/memory.max", "1048576\n");
    expect(cgroup_memory() == 1048576, "an ancestor's limit");
    write_file("fs/a/memory.max", "max\n");
    expect(cgroup_memory() == 2097152, "the group's own limit");
    write_file("fs/memory.max", "4096\n");
    expect(cgroup_memory() == 4096, "the root's limit");
    write_file("self", "0::/\n");
    expect(cgroup_memory() == 4096, "a group at the root");
    passed("a cgroup's memory limit is the smallest of its group's and its ancestors'");
    const char *made[] = {"fs/a/b/c/memory.max", "fs/a/b/memory.max", "fs/a/memory.max", "fs/memory.max",
                          "self", "fs/a/b/c", "fs/a/b", "fs/a", "fs", ""};
    for (size_t i = 0; i < sizeof made / sizeof *made; i++) {
        char path[256];
        snprintf(path, sizeof path, "%s/%s", dir, made[i]);
        expect(remove(path) == 0, path);
    }
}

static void nuni_program(void) {
    sizes_are_bytes_or_powers_of_1024();
    a_cgroup_limit_is_the_smallest_up_the_tree();
}
