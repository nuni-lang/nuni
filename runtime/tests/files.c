/* Files that are copied and replaced, temporary directories, and trees that are removed. All of it is in one directory made here, and
 * nothing outside of it is ever asked to be removed: what is refused is only shown to `nuni_may_remove`, which looks at the text. */

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static char base[4096];

/* A path below `base`; four may be in use at once. */
static char *at(const char *name) {
    static char paths[4][5000];
    static int next;
    char *path = paths[next++ % 4];
    snprintf(path, sizeof paths[0], "%s/%s", base, name);
    return path;
}

static void put(const char *name, const char *text, mode_t mode) {
    int fd = open(at(name), O_WRONLY | O_CREAT | O_TRUNC, 0600);
    expect(fd >= 0 && write(fd, text, strlen(text)) == (ssize_t)strlen(text) && fchmod(fd, mode) == 0, "a file");
    close(fd);
}

static int holds(const char *name, const char *text) {
    char found[100];
    int fd = open(at(name), O_RDONLY);
    if (fd < 0) return 0;
    ssize_t n = read(fd, found, sizeof found);
    close(fd);
    return n == (ssize_t)strlen(text) && memcmp(found, text, (size_t)n) == 0;
}

static int there(const char *name) {
    struct stat s;
    return lstat(at(name), &s) == 0;
}

static int mode(const char *name) {
    struct stat s;
    return stat(at(name), &s) == 0 ? (int)(s.st_mode & 07777) : -1;
}

static void to(const char *target, const char *name) { expect(symlink(target, at(name)) == 0, "a link"); }

static int64_t copied(const char *from, const char *into) {
    nuni_job j = {.path = strdup(at(from)), .data = strdup(at(into))};
    int64_t code = nuni_copy_file(&j);
    free(j.path);
    free((char *)j.data);
    return code;
}

static int64_t replaced(const char *name, const char *text) {
    nuni_job j = {.path = strdup(at(name)), .data = text, .size = strlen(text)};
    int64_t code = nuni_replace_file(&j);
    free(j.path);
    return code;
}

static int entries(const char *path) {
    DIR *d = opendir(path);
    int n = -2;
    expect(d != NULL, "a directory to look into");
    while (readdir(d)) n++;
    closedir(d);
    return n;
}

static void copies(void) {
    put("one", "the first", 0750);
    put("two", "a longer text that has to go", 0600);
    expect(copied("one", "two") == 0 && holds("two", "the first") && mode("two") == 0600, "over an old one, which keeps its permissions");
    expect(copied("one", "three") == 0 && holds("three", "the first") && mode("three") == 0750, "a new one");
    to("one", "same");
    expect(link(at("one"), at("other")) == 0, "a second name");
    expect(copied("one", "one") == EINVAL && copied("one", "same") == EINVAL && copied("other", "one") == EINVAL && holds("one", "the first"),
           "a file onto itself");
    expect(mkdir(at("dir"), 0777) == 0 && mkfifo(at("pipe"), 0600) == 0, "a directory and a pipe");
    expect(copied("dir", "x") == -EISDIR && copied("pipe", "x") == -EINVAL && copied("none", "x") == -ENOENT && !there("x"), "what is no file");
    expect(copied("one", "dir") == EISDIR && copied("one", "none/x") == ENOENT, "where it cannot be");
    nuni_job j = {.path = (char *)"/proc/self/status", .data = at("status")};
    struct stat s;
    expect(nuni_copy_file(&j) == 0 && stat(at("status"), &s) == 0 && s.st_size > 100, "one whose size the system does not know");
    j = (nuni_job){.path = at("status"), .data = "/dev/full"};
    expect(nuni_copy_file(&j) == ENOSPC, "a full disk");
    size_t size = 300001;
    char *big = malloc(size), *back = malloc(size + 1);
    for (size_t i = 0; i < size; i++) big[i] = (char)(i * 7 + i / 1000);
    int fd = open(at("big"), O_WRONLY | O_CREAT, 0600);
    expect(nuni_write_out(fd, big, size) == 0, "a big file");
    close(fd);
    expect(copied("big", "big2") == 0, "copying it");
    fd = open(at("big2"), O_RDONLY);
    expect(read(fd, back, size + 1) == (ssize_t)size && memcmp(big, back, size) == 0, "a big file is another one");
    close(fd);
    free(big);
    free(back);
}

static void replaces(void) {
    expect(mkdir(at("r"), 0777) == 0, "a directory");
    expect(replaced("r/new", "a") == 0 && holds("r/new", "a") && mode("r/new") == 0644, "a new file");
    put("r/old", "secret", 0600);
    expect(replaced("r/old", "other") == 0 && holds("r/old", "other") && mode("r/old") == 0600, "it keeps its permissions");
    put("r/run", "x", 0751);
    expect(replaced("r/run", "") == 0 && holds("r/run", "") && mode("r/run") == 0751, "also those to run it");
    to("old", "r/link");
    struct stat s;
    expect(replaced("r/link", "by a link") == 0 && holds("r/old", "by a link") && lstat(at("r/link"), &s) == 0 && S_ISLNK(s.st_mode), "a link stays one");
    to("nowhere", "r/broken");
    expect(replaced("r/broken", "x") == -ENOENT && !there("r/nowhere"), "a link to nothing");
    expect(replaced("r", "x") == -EISDIR && replaced("none/x", "x") == -ENOENT && replaced("r/old/x", "x") == -ENOTDIR && replaced("pipe", "x") == -EINVAL,
           "where no file can be");
    /* It cannot be written: the old one is as it was, and nothing is left beside it. */
    struct rlimit before, small;
    getrlimit(RLIMIT_FSIZE, &before);
    small = before;
    small.rlim_cur = 10;
    signal(SIGXFSZ, SIG_IGN);
    setrlimit(RLIMIT_FSIZE, &small);
    int64_t code = replaced("r/old", "more than ten bytes of text");
    setrlimit(RLIMIT_FSIZE, &before);
    expect(code == -EFBIG && holds("r/old", "by a link"), "a text that does not fit");
    expect(entries(at("r")) == 5, "something is left beside them");
    char *was = getcwd(NULL, 0);
    expect(chdir(at("r")) == 0, "going there");
    nuni_job j = {.path = (char *)"plain", .data = "p", .size = 1};
    expect(nuni_replace_file(&j) == 0 && holds("r/plain", "p"), "a name without a directory");
    expect(chdir(was) == 0, "going back");
    free(was);
}

static void temporaries(void) {
    nuni_job made[2] = {{.path = base}, {.path = base}};
    char path[2][5000];
    for (int i = 0; i < 2; i++) {
        struct stat s;
        expect(nuni_temporary_directory(&made[i]) == 0, "a temporary directory");
        snprintf(path[i], sizeof path[i], "%.*s", (int)made[i].len, made[i].bytes);
        free(made[i].bytes);
        expect(stat(path[i], &s) == 0 && S_ISDIR(s.st_mode) && (s.st_mode & 0777) == 0700, "others may look into it");
    }
    expect(strcmp(path[0], path[1]) != 0, "they are the same");
    expect(rmdir(path[0]) == 0 && rmdir(path[1]) == 0, "it is not empty");
    nuni_job none = {.path = at("none")};
    expect(nuni_temporary_directory(&none) == -ENOENT && none.len == 0, "in one that is not there");
}

/* Removes `name` of `base`. */
static int64_t gone(const char *name) {
    char *path = at(name);
    expect(*base == '/' && strncmp(path, base, strlen(base)) == 0 && strstr(path, "..") == NULL, "outside of the test's directory");
    return nuni_remove_all(path);
}

static int may(const char *path) {
    char own[100];
    snprintf(own, sizeof own, "%s", path);
    return nuni_may_remove(own);
}

static void refused(void) {
    static const char *const never[] = {"", "/", "//", "///", ".", "..", "./", "../", "/.", "/..", "/./", "a/.", "a/..", "a/../", "a//..//", "../.."};
    static const char *const fine[] = {"a", "/a", "/a/", "a//", ".a", "..a", "a.", "/...", "../a", "./a"};
    for (size_t i = 0; i < sizeof never / sizeof *never; i++) expect(!may(never[i]), "what must never be removed");
    for (size_t i = 0; i < sizeof fine / sizeof *fine; i++) expect(may(fine[i]), "what may be");
}

static void trees(void) {
    expect(mkdir(at("keep"), 0777) == 0 && mkdir(at("t"), 0777) == 0 && mkdir(at("t/a"), 0777) == 0, "directories");
    put("keep/safe", "safe", 0600);
    put("t/a/file", "x", 0400);
    put("t/.hidden", "x", 0600);
    to("../../keep", "t/a/link");
    to("nowhere", "t/broken");
    expect(mkfifo(at("t/pipe"), 0600) == 0, "a pipe");
    char deep[600];
    size_t n = (size_t)sprintf(deep, "t/d");
    for (int i = 0; i < 200; i++) {
        expect(mkdir(at(deep), 0777) == 0, "a level");
        n += (size_t)sprintf(deep + n, "/d");
    }
    for (int i = 0; i < 2000; i++) {
        char name[32];
        sprintf(name, "t/a/%d", i);
        put(name, "", 0600);
    }
    to("keep", "link");
    expect(gone("link/") == 0 && !there("link") && holds("keep/safe", "safe"), "a link was followed");
    expect(gone("t//") == 0 && !there("t") && holds("keep/safe", "safe"), "a tree with links, a pipe and 200 levels");
    expect(gone("t") == 0 && gone("no/such") == 0, "nothing there is fine");
    expect(gone("keep/safe/x") == -ENOTDIR && holds("keep/safe", "safe"), "below a file");
    if (geteuid() != 0) {
        expect(chmod(at("keep"), 0500) == 0 && gone("keep") == -EACCES && holds("keep/safe", "safe"), "one that may not be changed");
        chmod(at("keep"), 0700);
    }
    expect(gone("keep/safe") == 0 && !there("keep/safe") && there("keep") && gone("keep") == 0 && !there("keep"), "a file, and an empty directory");
}

/* Another thread has a link to `outside` in the place of a directory, again and again, while that is removed. */
static atomic_int stop, linked;
static void *swaps(void *unused) {
    char inside[5000], aside[5000], outside[5000];
    snprintf(inside, sizeof inside, "%s/race/in", base);
    snprintf(aside, sizeof aside, "%s/aside", base);
    snprintf(outside, sizeof outside, "%s/outside", base);
    while (!stop) {
        mkdir(inside, 0700);
        rename(inside, aside);
        if (symlink(outside, inside) == 0) {
            linked++;
            unlink(inside);
        }
        rename(aside, inside);
    }
    return NULL;
}

static void races(void) {
    expect(mkdir(at("outside"), 0777) == 0, "a directory");
    put("outside/precious", "gold", 0600);
    pthread_t t;
    expect(!pthread_create(&t, NULL, swaps, NULL), "a thread");
    for (int i = 0; i < 100000 && (i < 3000 || linked < 1000); i++) {
        mkdir(at("race"), 0700);
        gone("race");
        expect(holds("outside/precious", "gold"), "a link that came meanwhile was followed");
    }
    stop = 1;
    pthread_join(t, NULL);
    expect(linked >= 1000, "there was hardly a link");
    expect(gone("aside") == 0 && gone("race") == 0 && gone("outside") == 0, "what is left of it");
}

/* Two remove the same tree: what the other one was sooner with is no mistake. */
static void *removes(void *path) { return (void *)(intptr_t)nuni_remove_all(path); }

static void together(void) {
    for (int round = 0; round < 30; round++) {
        expect(mkdir(at("both"), 0777) == 0, "a directory");
        for (int i = 0; i < 100; i++) {
            char name[32];
            sprintf(name, i % 2 ? "both/%d" : "both/d%d", i);
            if (i % 2) put(name, "", 0600);
            else expect(mkdir(at(name), 0777) == 0, "a directory in it");
        }
        char other[5000];
        snprintf(other, sizeof other, "%s/both", base);
        pthread_t t;
        void *code;
        expect(!pthread_create(&t, NULL, removes, other), "a thread");
        int64_t own = gone("both");
        pthread_join(t, &code);
        expect(own == 0 && code == NULL && !there("both"), "two at once");
    }
}

static void nuni_program(void) {
    umask(022);
    nuni_job top = {.path = (char *)"/tmp"};
    expect(nuni_temporary_directory(&top) == 0, "a place for the test");
    snprintf(base, sizeof base, "%.*s", (int)top.len, top.bytes);
    free(top.bytes);
    int open_before = entries("/proc/self/fd");
    copies();
    replaces();
    temporaries();
    refused();
    trees();
    races();
    together();
    expect(entries("/proc/self/fd") == open_before, "a descriptor is left open");
    static const char *const files[] = {"one", "two", "three", "same", "other", "pipe", "status", "big", "big2",
                                        "r/new", "r/old", "r/run", "r/link", "r/broken", "r/plain"};
    for (size_t i = 0; i < sizeof files / sizeof *files; i++) expect(unlink(at(files[i])) == 0, files[i]);
    expect(rmdir(at("r")) == 0 && rmdir(at("dir")) == 0 && rmdir(base) == 0, "something else is there");
    printf("%zu left\n", nuni_live_objects());
}
