/* What takes several steps with files (library/core/src/File.nuni). These run on threads of the pool, as jobs of host.c. */

/* A directory that is being emptied. */
typedef struct {
    DIR *entries;
    /* Its name in the one above, NULL for the first. */
    char *name;
    /* How often it was gone through: others may add to it meanwhile. */
    int rounds;
} nuni_emptied;

/* Opens directory `name` of `at`, and no link to one. */
static DIR *nuni_open_directory(int at, const char *name) {
    int fd = openat(at, name, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
    if (fd < 0) return NULL;
    DIR *d = fdopendir(fd);
    if (d == NULL) {
        int error = errno;
        close(fd);
        errno = error;
    }
    return d;
}

/* Removes `name` of `at` if it is no directory: 0, or an error, EISDIR if it is one. */
static int nuni_remove_other(int at, const char *name) {
    struct stat s;
    if (fstatat(at, name, &s, AT_SYMLINK_NOFOLLOW) != 0) return errno;
    if (S_ISDIR(s.st_mode)) return EISDIR;
    return unlinkat(at, name, 0) == 0 ? 0 : errno;
}

/* Whether a tree at this path may be removed, by its text alone: not the root, nor what ends in `.` or `..`, which the system
 * would refuse only after all in it is gone. Slashes at the end are taken off, as they would have a link followed. */
static int nuni_may_remove(char *path) {
    size_t len = strlen(path);
    while (len > 0 && path[len - 1] == '/') path[--len] = 0;
    const char *last = strrchr(path, '/');
    last = last ? last + 1 : path;
    return *last != 0 && strcmp(last, ".") != 0 && strcmp(last, "..") != 0;
}

/* Removes what is at the path with all that is in it; nothing there is fine. Links are removed and not followed, also if a
 * directory becomes one meanwhile: each is opened from the one above, by its name there. */
static int64_t nuni_remove_all(char *path) {
    if (!nuni_may_remove(path)) return -EINVAL;
    int error = nuni_remove_other(AT_FDCWD, path);
    if (error != EISDIR) return error == ENOENT ? 0 : -(int64_t)error;

    nuni_emptied *all = NULL;
    size_t deep = 0, room = 0;
    error = 0;
    DIR *next = nuni_open_directory(AT_FDCWD, path);
    char *name = NULL;
    if (next == NULL) return errno == ENOENT ? 0 : -(int64_t)errno;
    for (;;) {
        if (next) {
            if (deep == room) all = nuni_need(realloc(all, (room = room ? 2 * room : 16) * sizeof *all));
            all[deep++] = (nuni_emptied){next, name, 0};
            next = NULL;
        }
        nuni_emptied *now = &all[deep - 1];
        int here = dirfd(now->entries);
        errno = 0;
        struct dirent *e = readdir(now->entries);
        if (e == NULL && errno) {
            error = errno;
            break;
        }
        if (e) {
            if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
            error = nuni_remove_other(here, e->d_name);
            if (error == EISDIR) {
                error = 0;
                next = nuni_open_directory(here, e->d_name);
                if (next) name = nuni_need(strdup(e->d_name));
                else if (errno != ENOENT) error = errno;
            }
            if (error == ENOENT) error = 0;
            if (error) break;
            continue;
        }
        int removed = deep == 1 ? rmdir(path) : unlinkat(dirfd(all[deep - 2].entries), now->name, AT_REMOVEDIR);
        if (removed != 0 && (errno == ENOTEMPTY || errno == EEXIST) && now->rounds++ < 8) {
            rewinddir(now->entries);
            continue;
        }
        if (removed != 0 && errno != ENOENT) {
            error = errno;
            break;
        }
        closedir(now->entries);
        free(now->name);
        if (--deep == 0) break;
    }
    while (deep > 0) {
        closedir(all[--deep].entries);
        free(all[deep].name);
    }
    free(all);
    return -(int64_t)error;
}

/* Writes all of it: 0 or an error. */
static int nuni_write_out(int fd, const char *bytes, size_t size) {
    while (size > 0) {
        ssize_t n = write(fd, bytes, size);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) return errno;
        bytes += n;
        size -= (size_t)n;
    }
    return 0;
}

/* Copies what is in file `path` to file `data`, which gets its permissions if it is new. An error of the first is negative,
 * and one of the second positive. */
static int64_t nuni_copy_file(nuni_job *j) {
    struct stat from = {0}, to = {0};
    /* A pipe without a writer would be waited for. */
    int in = open(j->path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (in < 0) return -(int64_t)errno;
    if (fstat(in, &from) != 0 || !S_ISREG(from.st_mode)) {
        close(in);
        return S_ISDIR(from.st_mode) ? -EISDIR : -EINVAL;
    }
    int out = open(j->data, O_WRONLY | O_CREAT | O_CLOEXEC, from.st_mode & 0777);
    int64_t error = out < 0 || fstat(out, &to) != 0 ? errno : 0;
    /* Emptied only now: it may be the same file by another name. */
    if (!error && from.st_dev == to.st_dev && from.st_ino == to.st_ino) error = EINVAL;
    if (!error && S_ISREG(to.st_mode) && ftruncate(out, 0) != 0) error = errno;
    /* The system copies by itself where it can. It gives nothing for files whose size it does not know, as in /proc. */
    int alone = 1;
    char *buffer = NULL;
    while (!error) {
        ssize_t n = alone ? copy_file_range(in, NULL, out, NULL, (size_t)1 << 30, 0) : read(in, buffer, 1 << 17);
        if (n < 0 && errno == EINTR) continue;
        if (alone && n <= 0) {
            alone = 0;
            buffer = nuni_need(malloc(1 << 17));
            continue;
        }
        if (n < 0) error = -(int64_t)errno;
        if (n <= 0) break;
        if (!alone) error = nuni_write_out(out, buffer, (size_t)n);
    }
    free(buffer);
    close(in);
    if (out >= 0 && close(out) != 0 && !error && errno != EINTR) error = errno;
    return error;
}

/* Has the bytes at the path, or what was there before: they are written beside it, are on the disk, and then get its name.
 * A link stays one, and an old file's permissions and owner stay as far as the system allows. */
static int64_t nuni_replace_file(nuni_job *j) {
    char *real = realpath(j->path, NULL);
    struct stat old;
    int is = real != NULL && stat(real, &old) == 0;
    if (real == NULL) {
        struct stat link;
        if (errno != ENOENT) return -(int64_t)errno;
        if (lstat(j->path, &link) == 0) return -ENOENT; /* It leads to nothing. */
        real = nuni_need(strdup(j->path));
    }
    if (is && !S_ISREG(old.st_mode)) {
        free(real);
        return S_ISDIR(old.st_mode) ? -EISDIR : -EINVAL;
    }
    const char *slash = strrchr(real, '/');
    int above = slash ? (int)(slash - real) + 1 : 0;
    char *new = nuni_need(malloc((size_t)above + 32));
    int fd;
    do {
        uint64_t some;
        while (getrandom(&some, sizeof some, 0) != (ssize_t)sizeof some) {}
        snprintf(new, (size_t)above + 32, "%.*s.nuni-%016llx", above, real, (unsigned long long)some);
        fd = open(new, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, is ? old.st_mode & 0700 : 0666);
    } while (fd < 0 && errno == EEXIST);
    int error = fd < 0 ? errno : 0;
    if (!error) {
        if (is) {
            /* The owner first, as that takes some permissions away. Who may not give a file away keeps it. */
            struct stat made;
            int same = fstat(fd, &made) == 0 && made.st_uid == old.st_uid && made.st_gid == old.st_gid;
            int given = same || fchown(fd, old.st_uid, old.st_gid) == 0 || fchown(fd, (uid_t)-1, old.st_gid) == 0;
            /* What the old group may do is not for another one. */
            if (fchmod(fd, old.st_mode & (given ? 0777 : 0707)) != 0) error = errno;
        }
        if (!error) error = nuni_write_out(fd, j->data, j->size);
        if (!error && fsync(fd) != 0) error = errno;
        if (close(fd) != 0 && !error && errno != EINTR) error = errno;
        if (!error && rename(new, real) != 0) error = errno;
        if (error) unlink(new);
    }
    if (!error) {
        /* The name is on the disk only with its directory. The file is replaced already, so this is no error. */
        new[above] = 0;
        fd = open(above ? new : ".", O_RDONLY | O_DIRECTORY | O_CLOEXEC);
        if (fd >= 0) {
            fsync(fd);
            close(fd);
        }
    }
    free(new);
    free(real);
    return -(int64_t)error;
}

/* Makes a directory in the one at the path that only this user can enter, and gives its path. */
static int64_t nuni_temporary_directory(nuni_job *j) {
    size_t size = strlen(j->path) + 16;
    char *path = nuni_need(malloc(size));
    snprintf(path, size, "%s/nuni-XXXXXX", j->path);
    int64_t error = mkdtemp(path) ? 0 : -(int64_t)errno;
    if (!error) nuni_job_add(j, path, strlen(path));
    free(path);
    return error;
}
