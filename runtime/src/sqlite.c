/* SQLite: a database has threads of its own. One writes, on one connection, what comes, in order; the
 * others read, each on its own connection, and are hired when there is more to read than they manage.
 * In a database in memory, which has one connection, the writer does all.
 *
 * What a commit waits for is the disk. So the writer takes what has come meanwhile into one transaction,
 * and answers when that is kept: a task that succeeded is on the disk, and a hundred at once cost one wait.
 *
 * A transaction of the program has a token. While it is open the writer does only what comes with its
 * token, and leaves the rest until it ends. One in another is a savepoint, on a stack.
 *
 * Only a fiber's thread touches values of the program: a job has C strings and gives bytes. */

#include "sqlite3.h"

enum { NUNI_SQL_OPEN, NUNI_SQL_CLOSE, NUNI_SQL_QUERY, NUNI_SQL_FIRST, NUNI_SQL_EXECUTE,
       NUNI_SQL_BEGIN, NUNI_SQL_COMMIT, NUNI_SQL_ROLLBACK, NUNI_SQL_SCRIPT,
       NUNI_SQL_STREAM, NUNI_SQL_PULL, NUNI_SQL_END };

/* What an answer below 0 says; its text says why. */
enum { NUNI_SQL_CONFLICT = -1, NUNI_SQL_REFUSED = -2, NUNI_SQL_FAILED = -3 };

enum { NUNI_SQL_STATEMENTS = 64, NUNI_SQL_READERS = 8, NUNI_SQL_STREAMS = 16, NUNI_SQL_BATCH = 256, NUNI_SQL_DEPTH = 32,
       NUNI_SQL_PATIENCE = 5000 /* ms, for a lock and for another's transaction */,
       NUNI_SQL_BATCH_TIME = 5 };

typedef struct nuni_query {
    nuni_job job; /* path: the text; data: the values */
    struct nuni_query *next;
    int op;
    int64_t database, token, since;
} nuni_query;

typedef struct { nuni_query *first, *last; } nuni_queries;

typedef struct {
    char *sql;
    uint64_t hash, used;
    sqlite3_stmt *statement;
} nuni_statement;

typedef struct {
    char *bytes;
    size_t len, cap;
} nuni_bytes_c;

typedef struct {
    sqlite3 *db;
    nuni_statement cache[NUNI_SQL_STATEMENTS];
    uint64_t uses;
    int control;       /* The runtime itself speaks: it may begin and commit. */
    int denied;
    nuni_query *now;   /* Whose cancellation ends the statement. */
    int64_t busy_until;
    nuni_bytes_c cells, heap;
} nuni_connection;

typedef struct {
    struct nuni_database *database;
    pthread_cond_t ready;
    nuni_query *job;
} nuni_cursor;

typedef struct nuni_database {
    struct nuni_database *next;
    int64_t id;
    char *path;
    int memory;
    pthread_mutex_t lock;
    pthread_cond_t to_write, to_read;
    nuni_queries reads, writes, inner; /* inner: with the token of an open transaction */
    int threads, readers, idle, to_do, closing; /* to_do: how many reads wait */
    int64_t stack[NUNI_SQL_DEPTH], tokens;
    int depth;
    nuni_cursor streams[NUNI_SQL_STREAMS];
    nuni_query *close;
} nuni_database;

static struct {
    pthread_mutex_t lock;
    nuni_database *first;
    int64_t ids;
} nuni_databases = {.lock = PTHREAD_MUTEX_INITIALIZER};

static int64_t nuni_sql_now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

static void nuni_sql_put(nuni_queries *l, nuni_query *q) {
    q->next = NULL;
    if (l->last) l->last->next = q;
    else l->first = q;
    l->last = q;
}

static nuni_query *nuni_sql_take(nuni_queries *l) {
    nuni_query *q = l->first;
    if (q && (l->first = q->next) == NULL) l->last = NULL;
    return q;
}

/* Takes out the first with `token`. */
static nuni_query *nuni_sql_take_of(nuni_queries *l, int64_t token) {
    nuni_query *before = NULL, *q = l->first;
    while (q && q->token != token) q = (before = q)->next;
    if (!q) return NULL;
    if (before) before->next = q->next;
    else l->first = q->next;
    if (l->last == q) l->last = before;
    return q;
}

static int nuni_sql_stopped(nuni_query *q) { return __atomic_load_n(&q->job.stop, __ATOMIC_RELAXED); }

/* With SQLite's name for it, a space, and the reason. */
static void nuni_sql_fail_as(nuni_query *q, int64_t code, const char *name, const char *why) {
    q->job.code = code;
    q->job.len = 0;
    nuni_job_add(&q->job, name, strlen(name));
    nuni_job_add(&q->job, " ", 1);
    nuni_job_add(&q->job, why, strlen(why));
}

/* What SQLite has no name for. */
static void nuni_sql_fail(nuni_query *q, int64_t code, const char *why) { nuni_sql_fail_as(q, code, "", why); }

/* The name of SQLite's result code `rc`: of an extended one if it says which rule refused a change, else of its kind. */
static const char *nuni_sql_name(int rc) {
#define NUNI_NAME(name) case name: return #name;
    switch (rc) {
        NUNI_NAME(SQLITE_CONSTRAINT_CHECK) NUNI_NAME(SQLITE_CONSTRAINT_FOREIGNKEY) NUNI_NAME(SQLITE_CONSTRAINT_NOTNULL)
        NUNI_NAME(SQLITE_CONSTRAINT_PRIMARYKEY) NUNI_NAME(SQLITE_CONSTRAINT_TRIGGER) NUNI_NAME(SQLITE_CONSTRAINT_UNIQUE)
        NUNI_NAME(SQLITE_CONSTRAINT_ROWID) NUNI_NAME(SQLITE_CONSTRAINT_DATATYPE)
        default: break;
    }
    switch (rc & 255) {
        NUNI_NAME(SQLITE_ERROR) NUNI_NAME(SQLITE_INTERNAL) NUNI_NAME(SQLITE_PERM) NUNI_NAME(SQLITE_ABORT) NUNI_NAME(SQLITE_BUSY)
        NUNI_NAME(SQLITE_LOCKED) NUNI_NAME(SQLITE_NOMEM) NUNI_NAME(SQLITE_READONLY) NUNI_NAME(SQLITE_INTERRUPT) NUNI_NAME(SQLITE_IOERR)
        NUNI_NAME(SQLITE_CORRUPT) NUNI_NAME(SQLITE_FULL) NUNI_NAME(SQLITE_CANTOPEN) NUNI_NAME(SQLITE_PROTOCOL) NUNI_NAME(SQLITE_SCHEMA)
        NUNI_NAME(SQLITE_TOOBIG) NUNI_NAME(SQLITE_CONSTRAINT) NUNI_NAME(SQLITE_MISMATCH) NUNI_NAME(SQLITE_MISUSE) NUNI_NAME(SQLITE_AUTH)
        NUNI_NAME(SQLITE_RANGE) NUNI_NAME(SQLITE_NOTADB)
        default: return "";
    }
#undef NUNI_NAME
}

/* Why the connection's last call failed. */
static void nuni_sql_error(nuni_connection *c, nuni_query *q, int rc) {
    const char *why = c->db ? sqlite3_errmsg(c->db) : sqlite3_errstr(rc);
    if (c->denied) why = "transactions and other databases are not for SQL here: use Sqlite.transaction or Sqlite.withDatabase";
    int64_t code = NUNI_SQL_FAILED;
    switch (rc & 255) {
        case SQLITE_CONSTRAINT: code = NUNI_SQL_CONFLICT; break;
        case SQLITE_ERROR: case SQLITE_RANGE: case SQLITE_MISMATCH: case SQLITE_AUTH: case SQLITE_TOOBIG:
            code = NUNI_SQL_REFUSED; break;
        default: break;
    }
    int extended = c->db ? sqlite3_extended_errcode(c->db) : rc;
    nuni_sql_fail_as(q, code, nuni_sql_name((extended & 255) == (rc & 255) ? extended : rc), why);
}

/* A connection. */

/* The first word of a text, if it is one of `words`: its place there, or -1. */
static int nuni_sql_word(const char *sql, const char *const *words, int n) {
    sql += strspn(sql, " \t\n\r\f");
    for (int i = 0; i < n; i++)
        if (!strncasecmp(sql, words[i], strlen(words[i]))) return i;
    return -1;
}

/* BEGIN and its like in a program's text would end or outlive a transaction of the writer. */
static int nuni_sql_authorize(void *context, int action, const char *a, const char *b, const char *d, const char *t) {
    (void)a; (void)b; (void)d; (void)t;
    nuni_connection *c = context;
    if (c->control || (action != SQLITE_TRANSACTION && action != SQLITE_SAVEPOINT && action != SQLITE_ATTACH && action != SQLITE_DETACH))
        return SQLITE_OK;
    c->denied = 1;
    return SQLITE_DENY;
}

static int nuni_sql_progress(void *context) {
    nuni_connection *c = context;
    return c->now && nuni_sql_stopped(c->now);
}

/* Another process has the lock. */
static int nuni_sql_busy(void *context, int tries) {
    int64_t now = nuni_sql_now();
    nuni_connection *c = context;
    if (tries == 0) {
        c->busy_until = c->now ? c->now->since + NUNI_SQL_PATIENCE : now + NUNI_SQL_PATIENCE;
        /* It may have waited for its turn already, and the others behind it too. */
        if (c->busy_until < now + 100) c->busy_until = now + 100;
    }
    if (now >= c->busy_until || nuni_sql_progress(c)) return 0;
    sqlite3_sleep(tries < 5 ? 1 : 10);
    return 1;
}

static int nuni_sql_control(nuni_connection *c, const char *sql) {
    c->control = 1;
    int rc = sqlite3_exec(c->db, sql, NULL, NULL, NULL);
    c->control = 0;
    return rc;
}

static int nuni_sql_connect(nuni_connection *c, nuni_database *d, int writes) {
    int rc = sqlite3_open_v2(d->memory ? ":memory:" : d->path, &c->db,
                             SQLITE_OPEN_READWRITE | SQLITE_OPEN_EXRESCODE | (writes ? SQLITE_OPEN_CREATE : 0), NULL);
    if (rc == SQLITE_OK) rc = sqlite3_busy_handler(c->db, nuni_sql_busy, c);
    if (rc == SQLITE_OK) rc = sqlite3_set_authorizer(c->db, nuni_sql_authorize, c);
    if (rc == SQLITE_OK) rc = nuni_sql_control(c, writes ? "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL" : "PRAGMA query_only=1");
    if (rc == SQLITE_OK) sqlite3_progress_handler(c->db, 1000, nuni_sql_progress, c);
    return rc;
}

static void nuni_sql_disconnect(nuni_connection *c) {
    for (int i = 0; i < NUNI_SQL_STATEMENTS; i++) {
        sqlite3_finalize(c->cache[i].statement);
        free(c->cache[i].sql);
    }
    sqlite3_close(c->db);
    free(c->cells.bytes);
    free(c->heap.bytes);
    memset(c, 0, sizeof *c);
}

/* Whether more than spaces and comments is left. */
static int nuni_sql_more(const char *p) {
    for (;;) {
        p += strspn(p, " \t\n\r\f;");
        if (!strncmp(p, "--", 2)) {
            p += strcspn(p, "\n");
        } else if (!strncmp(p, "/*", 2)) {
            p = strstr(p + 2, "*/");
            if (!p) return 0;
            p += 2;
        } else {
            return *p != 0;
        }
    }
}

/* Whether `sql` is more than one statement. This is known before the first is prepared: a PRAGMA does
 * its work then. SQLite says which semicolon ends one, also in the body of a trigger. */
static int nuni_sql_several(char *sql) {
    for (char *p = sql; (p = strchr(p, ';')) != NULL;) {
        char next = *++p;
        if (!next) return 0;
        *p = 0;
        int complete = sqlite3_complete(sql);
        *p = next;
        if (complete) return nuni_sql_more(p);
    }
    return 0;
}

/* The statement of the query's text, kept from the last time or prepared; NULL, and its answer is there. */
static sqlite3_stmt *nuni_sql_prepare(nuni_connection *c, nuni_query *q) {
    char *sql = q->job.path;
    uint64_t hash = UINT64_C(0xcbf29ce484222325);
    for (const char *p = sql; *p; p++) hash = (hash ^ (unsigned char)*p) * UINT64_C(0x100000001b3);
    nuni_statement *oldest = &c->cache[0];
    for (int i = 0; i < NUNI_SQL_STATEMENTS; i++) {
        nuni_statement *s = &c->cache[i];
        if (s->sql && s->hash == hash && !strcmp(s->sql, sql)) {
            s->used = ++c->uses;
            return s->statement;
        }
        if (s->used < oldest->used) oldest = s;
    }
    sqlite3_stmt *s = NULL;
    if (nuni_sql_several(sql)) {
        nuni_sql_fail(q, NUNI_SQL_REFUSED, "this is more than one statement");
        return NULL;
    }
    int rc = sqlite3_prepare_v3(c->db, sql, -1, SQLITE_PREPARE_PERSISTENT, &s, NULL);
    if (rc != SQLITE_OK) {
        nuni_sql_error(c, q, rc);
        return NULL;
    }
    if (!s) {
        nuni_sql_fail(q, NUNI_SQL_REFUSED, "there is no statement in this");
        return NULL;
    }
    sqlite3_finalize(oldest->statement);
    free(oldest->sql);
    *oldest = (nuni_statement){.sql = nuni_need(strdup(sql)), .hash = hash, .used = ++c->uses, .statement = s};
    return s;
}

/* Values: for each {uint32 kind, uint32 length of the name, 8 bytes: the value or its size}, the name, and
 * the bytes of a text. Kinds, there and in the rows. */
enum { NUNI_SQL_NULL, NUNI_SQL_INT, NUNI_SQL_FLOAT, NUNI_SQL_TEXT, NUNI_SQL_BYTES, NUNI_SQL_BAD_TEXT, NUNI_SQL_JSON };

typedef struct {
    uint32_t kind, name;
    union { int64_t i; double f; } value;
} nuni_sql_value;

static size_t nuni_sql_value_end(size_t at, const nuni_sql_value *v) {
    return at + sizeof *v + v->name + (v->kind >= NUNI_SQL_TEXT ? (size_t)v->value.i : 0);
}

static inline int nuni_sql_sign(char c) {
    return !((unsigned char)c >= 128 || (c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'));
}

static inline char nuni_sql_small(char c) { return c >= 'A' && c <= 'Z' ? (char)(c + 32) : c; }

/* Whether two names are the same but for signs and capital letters, as createdAt and created_at. */
static int nuni_sql_like(const char *a, size_t n, const char *b, size_t m) {
    size_t i = 0, k = 0;
    for (;; i++, k++) {
        while (i < n && nuni_sql_sign(a[i])) i++;
        while (k < m && nuni_sql_sign(b[k])) k++;
        if (i == n || k == m) return i == n && k == m;
        if (nuni_sql_small(a[i]) != nuni_sql_small(b[k])) return 0;
    }
}

/* Where the value is for a name, looked for from `hint` on, as most often they come in the order of the text: one of exactly
 * that name, or the only one that is like it. `size` if there is none, and one more if there are several. */
static size_t nuni_sql_value_of(const char *data, size_t size, size_t hint, const char *name, size_t n) {
    size_t like = size, at = hint;
    for (size_t seen = 0; seen < size;) {
        if (at >= size) at = 0;
        nuni_sql_value v;
        memcpy(&v, data + at, sizeof v);
        const char *own = data + at + sizeof v;
        if (v.name == n && !memcmp(own, name, n)) return at;
        if (nuni_sql_like(own, v.name, name, n)) like = like == size ? at : size + 1;
        size_t end = nuni_sql_value_end(at, &v);
        seen += end - at;
        at = end;
    }
    return like;
}

/* Gives each parameter the value of its name, and refuses one without a value and a value without one. */
static int nuni_sql_bind(nuni_connection *c, nuni_query *q, sqlite3_stmt *s) {
    /* A stream keeps its bindings after the job that opened it. */
    sqlite3_destructor_type lifetime = q->op == NUNI_SQL_STREAM ? SQLITE_TRANSIENT : SQLITE_STATIC;
    const char *data = q->job.data;
    size_t size = q->job.size, hint = 0;
    int count = sqlite3_bind_parameter_count(s), straight = 1;
    char why[256];
    for (int i = 1; i <= count; i++) {
        const char *name = sqlite3_bind_parameter_name(s, i);
        if (!name || name[0] != ':') {
            nuni_sql_fail(q, NUNI_SQL_REFUSED, "a value has a name here, such as :id");
            return 0;
        }
        size_t at = nuni_sql_value_of(data, size, hint, name + 1, strlen(name + 1));
        if (at >= size) {
            snprintf(why, sizeof why, at == size ? "there is no value for %.100s" : "there are several values for %.100s", name);
            nuni_sql_fail(q, NUNI_SQL_REFUSED, why);
            return 0;
        }
        nuni_sql_value v;
        memcpy(&v, data + at, sizeof v);
        straight &= at == hint;
        hint = nuni_sql_value_end(at, &v);
        const char *bytes = data + at + sizeof v + v.name;
        int rc = v.kind == NUNI_SQL_INT ? sqlite3_bind_int64(s, i, v.value.i)
               : v.kind == NUNI_SQL_FLOAT ? sqlite3_bind_double(s, i, v.value.f)
               : v.kind == NUNI_SQL_TEXT ? sqlite3_bind_text64(s, i, bytes, (sqlite3_uint64)v.value.i, lifetime, SQLITE_UTF8)
               : v.kind == NUNI_SQL_BYTES ? sqlite3_bind_blob64(s, i, bytes, (sqlite3_uint64)v.value.i, lifetime)
               : sqlite3_bind_null(s, i);
        if (rc != SQLITE_OK) {
            nuni_sql_error(c, q, rc);
            return 0;
        }
    }
    if (straight && hint == size) return 1;
    for (size_t at = 0; at < size;) {
        nuni_sql_value v;
        memcpy(&v, data + at, sizeof v);
        int known = 0;
        for (int i = 1; i <= count && !known; i++) {
            const char *name = sqlite3_bind_parameter_name(s, i) + 1;
            known = nuni_sql_value_of(data, size, 0, name, strlen(name)) == at;
        }
        if (!known) {
            snprintf(why, sizeof why, "the text has no :%.*s", v.name > 100 ? 100 : (int)v.name, data + at + sizeof v);
            nuni_sql_fail(q, NUNI_SQL_REFUSED, why);
            return 0;
        }
        at = nuni_sql_value_end(at, &v);
    }
    return 1;
}

/* Rows, as the program gets them: {uint32 columns, uint32 where to look for a name first, uint64 rows}, a
 * cell of 16 bytes for each name and then for each value, row by row, and the bytes of the texts. */
typedef struct {
    uint32_t kind, size;
    union { int64_t i; double f; } value; /* of a text: where it is in the bytes */
} nuni_sql_cell;

typedef struct {
    uint32_t columns, hint;
    uint64_t rows;
} nuni_sql_head;

static void *nuni_sql_more_room(nuni_bytes_c *b, size_t n) {
    if (b->cap - b->len < n) {
        size_t cap = b->cap ? 2 * b->cap : 1024;
        while (cap - b->len < n) cap *= 2;
        b->bytes = nuni_need(realloc(b->bytes, cap));
        b->cap = cap;
    }
    void *at = b->bytes + b->len;
    b->len += n;
    return at;
}

static nuni_sql_cell nuni_sql_text_cell(nuni_connection *c, const char *bytes, size_t n, int kind) {
    nuni_sql_cell cell = {.kind = (uint32_t)kind, .size = (uint32_t)n, .value.i = (int64_t)c->heap.len};
    if (n) memcpy(nuni_sql_more_room(&c->heap, n), bytes, n);
    return cell;
}

/* A second column of the same name is of kind 1: the name says too little then. */
static void nuni_sql_names(nuni_connection *c, sqlite3_stmt *s, int columns) {
    for (int i = 0; i < columns; i++) {
        const char *name = sqlite3_column_name(s, i);
        if (!name) name = "";
        size_t n = strlen(name);
        nuni_sql_cell cell = nuni_sql_text_cell(c, name, n, 0);
        nuni_sql_cell *cells = nuni_sql_more_room(&c->cells, sizeof cell);
        *cells = cell;
        cells = (nuni_sql_cell *)c->cells.bytes;
        for (int k = 0; k < i; k++)
            if (cells[k].size == n && (!n || !memcmp(c->heap.bytes + cells[k].value.i, name, n))) cells[k].kind = cells[i].kind = 1;
    }
}

static int nuni_sql_row(nuni_connection *c, sqlite3_stmt *s, int columns) {
    for (int i = 0; i < columns; i++) {
        nuni_sql_cell cell = {0};
        switch (sqlite3_column_type(s, i)) {
            case SQLITE_NULL: break;
            case SQLITE_INTEGER:
                cell.kind = NUNI_SQL_INT;
                cell.value.i = sqlite3_column_int64(s, i);
                break;
            case SQLITE_FLOAT:
                cell.kind = NUNI_SQL_FLOAT;
                cell.value.f = sqlite3_column_double(s, i);
                break;
            case SQLITE_TEXT: {
                const char *t = (const char *)sqlite3_column_text(s, i);
                if (!t) return SQLITE_NOMEM;
                size_t n = (size_t)sqlite3_column_bytes(s, i);
                cell = nuni_sql_text_cell(c, t, n, nuni_utf8_valid(t, (int64_t)n) == (int64_t)n ? NUNI_SQL_TEXT : NUNI_SQL_BAD_TEXT);
                break;
            }
            default: {
                const char *t = sqlite3_column_blob(s, i);
                if (!t && sqlite3_errcode(c->db) == SQLITE_NOMEM) return SQLITE_NOMEM;
                cell = nuni_sql_text_cell(c, t, (size_t)sqlite3_column_bytes(s, i), NUNI_SQL_BYTES);
            }
        }
        *(nuni_sql_cell *)nuni_sql_more_room(&c->cells, sizeof cell) = cell;
    }
    return SQLITE_OK;
}

static void nuni_sql_step(nuni_connection *c, nuni_query *q, sqlite3_stmt *s) {
    c->cells.len = c->heap.len = 0;
    int64_t before = sqlite3_total_changes64(c->db);
    uint64_t rows = 0;
    int columns = 0, rc;
    int first = q->op == NUNI_SQL_FIRST && sqlite3_stmt_readonly(s);
    while ((rc = sqlite3_step(s)) == SQLITE_ROW) {
        if (q->op == NUNI_SQL_EXECUTE || (q->op == NUNI_SQL_FIRST && rows)) continue;
        if (!rows++) {
            /* After the first step: that may prepare it again, for a table that changed. */
            columns = sqlite3_column_count(s);
            nuni_sql_names(c, s, columns);
        }
        rc = nuni_sql_row(c, s, columns);
        if (rc != SQLITE_OK) break;
        if (q->op == NUNI_SQL_PULL && (rows >= 512 || c->cells.len + c->heap.len >= 65536)) {
            rc = SQLITE_ROW;
            break;
        }
        if (first) {
            rc = SQLITE_DONE;
            break;
        }
    }
    if (rc != SQLITE_DONE && rc != SQLITE_ROW) {
        nuni_sql_error(c, q, rc);
    } else if (q->op == NUNI_SQL_EXECUTE) {
        q->job.code = sqlite3_total_changes64(c->db) == before ? 0 : sqlite3_changes64(c->db);
    } else if (rows) {
        /* Stepping again after DONE would start the statement over. */
        if (q->op == NUNI_SQL_PULL && rc == SQLITE_DONE) q->job.code = 1;
        nuni_sql_head head = {.columns = (uint32_t)columns, .rows = rows};
        nuni_job_room(&q->job, sizeof head + c->cells.len + c->heap.len);
        nuni_job_add(&q->job, (char *)&head, sizeof head);
        nuni_job_add(&q->job, c->cells.bytes, c->cells.len);
        if (c->heap.len) nuni_job_add(&q->job, c->heap.bytes, c->heap.len);
    }
    /* What one large answer took is not kept. */
    if (c->cells.cap + c->heap.cap > (size_t)1 << 21) {
        free(c->cells.bytes);
        free(c->heap.bytes);
        c->cells = c->heap = (nuni_bytes_c){0};
    }
}

/* Runs one statement and leaves the answer: the rows, or how many it changed. 0: it writes, and this is a
 * reader's connection. */
static int nuni_sql_run(nuni_connection *c, nuni_query *q, int reader) {
    c->now = q;
    c->denied = 0;
    q->job.len = 0;
    q->job.code = 0;
    sqlite3_stmt *s = nuni_sql_prepare(c, q);
    if (!s) return 1;
    int reads = sqlite3_stmt_readonly(s);
    if (reader && !reads) {
        c->now = NULL;
        return 0;
    }
    if (!nuni_sql_bind(c, q, s)) {
        sqlite3_clear_bindings(s);
        return 1;
    }
    /* VACUUM is made of statements that are not for others. */
    static const char *const vacuum[] = {"vacuum"};
    c->control = nuni_sql_word(q->job.path, vacuum, 1) == 0;
    nuni_sql_step(c, q, s);
    c->control = 0;
    sqlite3_reset(s);
    sqlite3_clear_bindings(s);
    c->now = NULL;
    return 1;
}

/* Several statements without values. */
static void nuni_sql_script(nuni_connection *c, nuni_query *q) {
    c->now = q;
    c->denied = 0;
    q->job.code = 0;
    int rc = sqlite3_exec(c->db, q->job.path, NULL, NULL, NULL);
    if (rc != SQLITE_OK) nuni_sql_error(c, q, rc);
    c->now = NULL;
}

/* The threads. */

static void nuni_sql_done(nuni_query *q) {
    pthread_mutex_lock(&nuni_jobs.lock);
    nuni_job_give(&q->job);
    pthread_mutex_unlock(&nuni_jobs.lock);
}

/* A paused statement holds its read snapshot, but no thread or connection of the ordinary readers.
 * Only this thread touches the connection. The database lock protects its slot and the next job. */
static void *nuni_sql_stream(void *arg) {
    nuni_cursor *cursor = arg;
    nuni_database *d = cursor->database;
    nuni_query *q = cursor->job;
    nuni_connection c = {.now = q};
    int rc = nuni_sql_connect(&c, d, 0);
    sqlite3_stmt *s = NULL;
    if (rc != SQLITE_OK) {
        nuni_sql_error(&c, q, rc);
    } else if ((s = nuni_sql_prepare(&c, q)) != NULL) {
        if (!sqlite3_stmt_readonly(s) || !sqlite3_column_count(s))
            nuni_sql_fail(q, NUNI_SQL_REFUSED, "a stream needs a read statement");
        else if (nuni_sql_bind(&c, q, s))
            q->job.code = cursor - d->streams + 1;
    }
    if (q->job.code < 0) goto end;
    /* Even after a failed pull, keep the slot until its scope gives it back. */
    for (;;) {
        c.now = NULL;
        pthread_mutex_lock(&d->lock);
        cursor->job = NULL;
        pthread_mutex_unlock(&d->lock);
        nuni_sql_done(q);
        pthread_mutex_lock(&d->lock);
        while (!cursor->job && !d->closing) pthread_cond_wait(&cursor->ready, &d->lock);
        q = cursor->job;
        pthread_mutex_unlock(&d->lock);
        if (!q || q->op == NUNI_SQL_END) break;
        c.now = q;
        nuni_sql_step(&c, q, s);
    }
end:
    nuni_sql_disconnect(&c);
    pthread_mutex_lock(&d->lock);
    pthread_cond_destroy(&cursor->ready);
    cursor->database = NULL;
    d->threads--;
    pthread_cond_signal(&d->to_write);
    pthread_mutex_unlock(&d->lock);
    if (q) nuni_sql_done(q);
    return NULL;
}

static void *nuni_sql_reader(void *arg) {
    nuni_database *d = arg;
    nuni_connection c = {0};
    pthread_mutex_lock(&d->lock);
    for (;;) {
        while (!d->reads.first && !d->closing) {
            d->idle++;
            pthread_cond_wait(&d->to_read, &d->lock);
            d->idle--;
        }
        nuni_query *q = nuni_sql_take(&d->reads);
        if (!q) break;
        d->to_do--;
        pthread_mutex_unlock(&d->lock);
        int ran = 1;
        if (!nuni_sql_stopped(q)) {
            int rc = c.db ? SQLITE_OK : nuni_sql_connect(&c, d, 0);
            if (rc != SQLITE_OK) {
                nuni_sql_error(&c, q, rc);
                q->job.code = NUNI_SQL_FAILED;
                nuni_sql_disconnect(&c);
            } else {
                ran = nuni_sql_run(&c, q, 1);
            }
        }
        if (ran) nuni_sql_done(q);
        pthread_mutex_lock(&d->lock);
        if (!ran) {
            nuni_sql_put(&d->writes, q);
            pthread_cond_signal(&d->to_write);
        }
    }
    pthread_mutex_unlock(&d->lock);
    nuni_sql_disconnect(&c);
    pthread_mutex_lock(&d->lock);
    d->threads--;
    pthread_cond_signal(&d->to_write);
    pthread_mutex_unlock(&d->lock);
    return NULL;
}

/* Whether it may share a transaction with others: it changes rows, or reads. Others, such as VACUUM and
 * most of PRAGMA, are not for one. */
static int nuni_sql_shares(const nuni_query *q) {
    static const char *const words[] = {"insert", "update", "delete", "replace", "with", "select"};
    return (q->op == NUNI_SQL_QUERY || q->op == NUNI_SQL_FIRST || q->op == NUNI_SQL_EXECUTE) && nuni_sql_word(q->job.path, words, 6) >= 0;
}

/* Whether it most likely reads. If not, the reader finds out and gives it to the writer. */
static int nuni_sql_reads(const nuni_query *q) {
    static const char *const words[] = {"select", "with"};
    return (q->op == NUNI_SQL_QUERY || q->op == NUNI_SQL_FIRST) && nuni_sql_word(q->job.path, words, 2) >= 0;
}

/* Runs `q` and what comes meanwhile as one transaction, and answers once it is kept. If it cannot be kept
 * as a whole, each runs again on its own, and gets the answer that is its own. */
static void nuni_sql_together(nuni_database *d, nuni_connection *c, nuni_query *q) {
    nuni_query *all[NUNI_SQL_BATCH];
    int n = 0, kept = 0;
    int64_t since = nuni_sql_now();
    c->now = q;
    int rc = nuni_sql_control(c, "BEGIN IMMEDIATE");
    c->now = NULL;
    if (rc != SQLITE_OK) {
        nuni_sql_error(c, q, rc);
        nuni_sql_done(q);
        return;
    }
    while (q) {
        all[n++] = q;
        if (!nuni_sql_stopped(q)) nuni_sql_run(c, q, 0);
        if (sqlite3_get_autocommit(c->db)) break;
        /* A foreign key that is checked at the end, and is wrong so far: another's change could make it right. */
        int open = 0, most;
        sqlite3_db_status(c->db, SQLITE_DBSTATUS_DEFERRED_FKS, &open, &most, 0);
        if (open) {
            nuni_sql_control(c, "ROLLBACK");
            break;
        }
        q = NULL;
        if (n < NUNI_SQL_BATCH && nuni_sql_now() - since < NUNI_SQL_BATCH_TIME) {
            pthread_mutex_lock(&d->lock);
            if (d->writes.first && nuni_sql_shares(d->writes.first)) q = nuni_sql_take(&d->writes);
            pthread_mutex_unlock(&d->lock);
        }
    }
    if (!sqlite3_get_autocommit(c->db)) {
        kept = nuni_sql_control(c, "COMMIT") == SQLITE_OK;
        if (!kept && !sqlite3_get_autocommit(c->db)) nuni_sql_control(c, "ROLLBACK");
    }
    for (int i = 0; i < n; i++) {
        if (!kept && !nuni_sql_stopped(all[i])) nuni_sql_run(c, all[i], 0);
        nuni_sql_done(all[i]);
    }
}

/* What a transaction needs of the writer. */
static void nuni_sql_bracket(nuni_database *d, nuni_connection *c, nuni_query *q) {
    int rc, depth = d->depth;
    c->denied = 0;
    q->job.code = 0;
    if (q->op == NUNI_SQL_BEGIN) {
        if (depth == NUNI_SQL_DEPTH) {
            nuni_sql_fail(q, NUNI_SQL_FAILED, "too many transactions in each other");
            return;
        }
        c->now = q;
        rc = nuni_sql_control(c, depth ? "SAVEPOINT nuni" : "BEGIN IMMEDIATE");
        c->now = NULL;
        if (rc != SQLITE_OK) {
            nuni_sql_error(c, q, rc);
            return;
        }
        pthread_mutex_lock(&d->lock);
        q->job.code = d->stack[d->depth++] = ++d->tokens;
        pthread_mutex_unlock(&d->lock);
        return;
    }
    if (q->op == NUNI_SQL_COMMIT) {
        if (sqlite3_get_autocommit(c->db)) {
            nuni_sql_fail(q, NUNI_SQL_FAILED, "SQLite undid the transaction after an error in it");
        } else {
            rc = nuni_sql_control(c, depth > 1 ? "RELEASE nuni" : "COMMIT");
            if (rc != SQLITE_OK) nuni_sql_error(c, q, rc);
        }
    }
    if ((q->op == NUNI_SQL_ROLLBACK || q->job.code < 0) && !sqlite3_get_autocommit(c->db))
        nuni_sql_control(c, depth > 1 ? "ROLLBACK TO nuni; RELEASE nuni" : "ROLLBACK");
    pthread_mutex_lock(&d->lock);
    d->depth--;
    pthread_mutex_unlock(&d->lock);
}

static void nuni_sql_write(nuni_database *d, nuni_connection *c, nuni_query *q) {
    int bracket = q->op == NUNI_SQL_BEGIN || q->op == NUNI_SQL_COMMIT || q->op == NUNI_SQL_ROLLBACK;
    /* The end of a transaction is due even if its fiber is to stop. */
    if (nuni_sql_stopped(q) && q->op != NUNI_SQL_ROLLBACK) {
        nuni_sql_fail(q, NUNI_SQL_FAILED, "cancelled");
    } else if (d->depth && sqlite3_get_autocommit(c->db) && q->op != NUNI_SQL_COMMIT && q->op != NUNI_SQL_ROLLBACK) {
        nuni_sql_fail(q, NUNI_SQL_FAILED, "SQLite undid the transaction after an error in it");
    } else if (bracket) {
        nuni_sql_bracket(d, c, q);
    } else if (q->op == NUNI_SQL_SCRIPT) {
        nuni_sql_script(c, q);
    } else if (!d->depth && !d->memory && nuni_sql_shares(q)) {
        nuni_sql_together(d, c, q);
        return;
    } else {
        nuni_sql_run(c, q, 0);
    }
    nuni_sql_done(q);
}

/* Takes out of `l`, before `out`, what no longer waits for the transaction to end: it is cancelled, or has
 * waited too long, most likely for the transaction it is in itself. The lock is held. */
static nuni_query *nuni_sql_impatient(nuni_queries *l, int64_t now, nuni_query *out) {
    nuni_query *before = NULL, *q = l->first, *next;
    for (; q; q = next) {
        next = q->next;
        int late = now - q->since >= NUNI_SQL_PATIENCE;
        if (!late && !nuni_sql_stopped(q)) {
            before = q;
            continue;
        }
        if (before) before->next = next;
        else l->first = next;
        if (l->last == q) l->last = before;
        nuni_sql_fail(q, NUNI_SQL_FAILED, "another transaction has the database for 5 seconds; in a transaction, use the Database it gives");
        q->next = out;
        out = q;
    }
    return out;
}

static void *nuni_sql_writer(void *arg) {
    nuni_database *d = arg;
    nuni_connection c = {0};
    pthread_mutex_lock(&d->lock);
    nuni_query *q = nuni_sql_take(&d->writes); /* The one that opens it. */
    pthread_mutex_unlock(&d->lock);
    int rc = nuni_sql_connect(&c, d, 1);
    if (rc != SQLITE_OK) {
        nuni_sql_error(&c, q, rc);
        q->job.code = NUNI_SQL_FAILED;
        goto end;
    }
    q->job.code = d->id;
    pthread_mutex_lock(&nuni_databases.lock);
    d->next = nuni_databases.first;
    nuni_databases.first = d;
    pthread_mutex_unlock(&nuni_databases.lock);
    nuni_sql_done(q);
    pthread_mutex_lock(&d->lock);
    for (;;) {
        q = d->depth ? nuni_sql_take_of(&d->inner, d->stack[d->depth - 1]) : nuni_sql_take(&d->writes);
        if (q) {
            int64_t token = q->token;
            int depth = d->depth;
            pthread_mutex_unlock(&d->lock);
            nuni_sql_write(d, &c, q);
            pthread_mutex_lock(&d->lock);
            /* What came for a transaction while that ended. */
            while (d->depth < depth && (q = nuni_sql_take_of(&d->inner, token)) != NULL) {
                pthread_mutex_unlock(&d->lock);
                nuni_sql_fail(q, NUNI_SQL_FAILED, "this transaction has ended");
                nuni_sql_done(q);
                pthread_mutex_lock(&d->lock);
            }
            continue;
        }
        if (d->closing && (d->depth || d->threads == 1)) {
            if (!d->depth) break;
            d->depth = 0;
            if (!sqlite3_get_autocommit(c.db)) nuni_sql_control(&c, "ROLLBACK");
            continue;
        }
        if (d->depth && (d->writes.first || d->inner.first)) {
            int64_t now = nuni_sql_now();
            nuni_query *out = nuni_sql_impatient(&d->inner, now, nuni_sql_impatient(&d->writes, now, NULL));
            if (out) {
                pthread_mutex_unlock(&d->lock);
                for (; out; out = q) {
                    q = out->next;
                    nuni_sql_done(out);
                }
                pthread_mutex_lock(&d->lock);
                continue;
            }
            int64_t until = INT64_MAX;
            if (d->writes.first) until = d->writes.first->since;
            if (d->inner.first && d->inner.first->since < until) until = d->inner.first->since;
            until += NUNI_SQL_PATIENCE;
            struct timespec t = {.tv_sec = until / 1000, .tv_nsec = until % 1000 * 1000000};
            pthread_cond_timedwait(&d->to_write, &d->lock, &t);
        } else {
            pthread_cond_wait(&d->to_write, &d->lock);
        }
    }
    q = d->close;
    pthread_mutex_unlock(&d->lock);
end:
    nuni_sql_disconnect(&c);
    pthread_mutex_destroy(&d->lock);
    pthread_cond_destroy(&d->to_read);
    pthread_cond_destroy(&d->to_write);
    free(d->path);
    free(d);
    nuni_sql_done(q);
    return NULL;
}

/* A fiber's side. */

/* A cancelled fiber is not to wait for another's transaction. The pool's lock is held. */
static void nuni_sql_stop(nuni_job *j) {
    int64_t id = ((nuni_query *)j)->database;
    pthread_mutex_lock(&nuni_databases.lock);
    for (nuni_database *d = nuni_databases.first; d; d = d->next)
        if (d->id == id) {
            pthread_mutex_lock(&d->lock);
            pthread_cond_signal(&d->to_write);
            pthread_mutex_unlock(&d->lock);
        }
    pthread_mutex_unlock(&nuni_databases.lock);
}

static nuni_query *nuni_sql_job(int op, char *text, nuni_w values, nuni_w then) {
    nuni_wait(NUNI_WORKS, then);
    nuni_fiber *f = nuni_host.now;
    f->text = values;
    nuni_query *q = nuni_need(calloc(1, sizeof *q));
    q->job = (nuni_job){.fiber = f, .host = &nuni_host, .op = NUNI_SQL, .path = text, .data = nuni_str_bytes(values),
                        .size = (size_t)nuni_str_len(values), .stopped = nuni_sql_stop};
    q->op = op;
    q->since = nuni_sql_now();
    f->code = (int64_t)(intptr_t)&q->job;
    return q;
}

static void nuni_sql_refuse(nuni_w values, nuni_w then, int64_t code, const char *why) {
    nuni_drop(values);
    nuni_answers(then, code, nuni_str_append(nuni_str_of(" ", 1), nuni_str_of(why, (int64_t)strlen(why))));
}

/* Opens `path`, or for "" a database in memory: its number. */
static int64_t nuni_sql_open(char *path, nuni_w values, nuni_w then) {
    nuni_database *d = nuni_need(calloc(1, sizeof *d));
    d->memory = !*path;
    /* To SQLite a name with a colon in front may be more than a name. */
    d->path = nuni_need(malloc(strlen(path) + 3));
    sprintf(d->path, "%s%s", *path == ':' ? "./" : "", path);
    pthread_condattr_t attr;
    pthread_condattr_init(&attr);
    pthread_condattr_setclock(&attr, CLOCK_MONOTONIC);
    pthread_mutex_init(&d->lock, NULL);
    pthread_cond_init(&d->to_write, &attr);
    pthread_cond_init(&d->to_read, NULL);
    pthread_condattr_destroy(&attr);
    pthread_mutex_lock(&nuni_databases.lock);
    d->id = ++nuni_databases.ids;
    pthread_mutex_unlock(&nuni_databases.lock);
    nuni_sql_put(&d->writes, nuni_sql_job(NUNI_SQL_OPEN, path, values, then));
    d->threads = 1;
    if (!nuni_start_thread(nuni_sql_writer, d, 1 << 20)) nuni_out_of_memory();
    return 0;
}

static int64_t nuni_host_sql(int64_t op, int64_t database, int64_t token, nuni_w sql, nuni_w values, nuni_w then) {
    char *text = nuni_c_string(sql);
    nuni_drop(sql);
    if (!text) {
        nuni_sql_refuse(values, then, op == NUNI_SQL_OPEN ? NUNI_SQL_FAILED : NUNI_SQL_REFUSED, "a character 0 in the text");
        return 0;
    }
    if (op == NUNI_SQL_OPEN) return nuni_sql_open(text, values, then);
    pthread_mutex_lock(&nuni_databases.lock);
    nuni_database **at = &nuni_databases.first, *d;
    while ((d = *at) != NULL && d->id != database) at = &d->next;
    if (!d) {
        pthread_mutex_unlock(&nuni_databases.lock);
        free(text);
        nuni_sql_refuse(values, then, NUNI_SQL_FAILED, "the database is closed");
        return 0;
    }
    pthread_mutex_lock(&d->lock);
    nuni_cursor *cursor = NULL;
    if (op == NUNI_SQL_STREAM) {
        const char *why = token ? "cannot stream in a transaction" : d->memory ? "cannot stream a database in memory" : NULL;
        if (!why) {
            for (int i = 0; i < NUNI_SQL_STREAMS; i++)
                if (!d->streams[i].database) {
                    cursor = &d->streams[i];
                    break;
                }
            if (!cursor) why = "too many open streams on this database";
        }
        if (why) {
            pthread_mutex_unlock(&d->lock);
            pthread_mutex_unlock(&nuni_databases.lock);
            free(text);
            nuni_sql_refuse(values, then, NUNI_SQL_FAILED, why);
            return 0;
        }
    } else if (op == NUNI_SQL_PULL || op == NUNI_SQL_END) {
        cursor = &d->streams[token - 1];
        token = 0;
    }
    int open = token == 0;
    for (int i = 0; i < d->depth; i++) open |= d->stack[i] == token;
    if (!open) {
        pthread_mutex_unlock(&d->lock);
        pthread_mutex_unlock(&nuni_databases.lock);
        free(text);
        /* The end of one that has been committed. */
        if (op == NUNI_SQL_ROLLBACK) {
            nuni_drop(values);
            nuni_answers(then, 0, nuni_no_text());
        } else {
            nuni_sql_refuse(values, then, NUNI_SQL_FAILED, "this transaction has ended");
        }
        return 0;
    }
    nuni_query *q = nuni_sql_job((int)op, text, values, then);
    q->database = database;
    q->token = token;
    if (cursor) {
        cursor->job = q;
        if (op == NUNI_SQL_STREAM) {
            cursor->database = d;
            pthread_cond_init(&cursor->ready, NULL);
            d->threads++;
            if (!nuni_start_thread(nuni_sql_stream, cursor, 1 << 20)) {
                d->threads--;
                cursor->database = NULL;
                pthread_cond_destroy(&cursor->ready);
                pthread_mutex_unlock(&d->lock);
                pthread_mutex_unlock(&nuni_databases.lock);
                nuni_sql_fail(q, NUNI_SQL_FAILED, "cannot start a stream reader");
                nuni_sql_done(q);
                return 0;
            }
        } else {
            pthread_cond_signal(&cursor->ready);
        }
    } else if (op == NUNI_SQL_CLOSE) {
        *at = d->next;
        d->close = q;
        d->closing = 1;
        for (int i = 0; i < NUNI_SQL_STREAMS; i++)
            if (d->streams[i].database) pthread_cond_signal(&d->streams[i].ready);
        pthread_cond_broadcast(&d->to_read);
        pthread_cond_signal(&d->to_write);
    } else if (token) {
        nuni_sql_put(&d->inner, q);
        pthread_cond_signal(&d->to_write);
    } else if (!d->memory && nuni_sql_reads(q)) {
        nuni_sql_put(&d->reads, q);
        if (++d->to_do > d->idle && d->readers < NUNI_SQL_READERS) {
            d->readers++;
            d->threads++;
            if (!nuni_start_thread(nuni_sql_reader, d, 1 << 20)) {
                d->threads--;
                if (--d->readers == 0) nuni_out_of_memory();
            }
        }
        if (d->idle) pthread_cond_signal(&d->to_read);
    } else {
        nuni_sql_put(&d->writes, q);
        pthread_cond_signal(&d->to_write);
    }
    pthread_mutex_unlock(&d->lock);
    pthread_mutex_unlock(&nuni_databases.lock);
    return 0;
}

/* Values for a statement: each function gives `s` with one more. */

static nuni_w nuni_sql_push(nuni_w s, nuni_w name, nuni_sql_value v, const char *bytes, size_t n) {
    size_t used = (size_t)nuni_str_len(s), k = (size_t)nuni_str_len(name), more = sizeof v + k + n;
    v.name = (uint32_t)k;
    if (k > UINT32_MAX || more > (size_t)INT64_MAX - used) nuni_out_of_memory();
    s = nuni_str_reserve(s, used + more);
    char *o = (char *)(NUNI_F(s) + 1) + used;
    memcpy(o, &v, sizeof v);
    memcpy(o + sizeof v, nuni_str_bytes(name), k);
    if (n) memcpy(o + sizeof v + k, bytes, n);
    NUNI_F(s)[0] = used + more;
    nuni_drop(name);
    return s;
}

static nuni_w nuni_sql_push_int(nuni_w s, nuni_w name, int64_t kind, int64_t x) {
    return nuni_sql_push(s, name, (nuni_sql_value){.kind = (uint32_t)kind, .value.i = x}, NULL, 0);
}

static nuni_w nuni_sql_push_float(nuni_w s, nuni_w name, double x) {
    return nuni_sql_push(s, name, (nuni_sql_value){.kind = NUNI_SQL_FLOAT, .value.f = x}, NULL, 0);
}

static nuni_w nuni_sql_push_text(nuni_w s, nuni_w name, int64_t kind, nuni_w text) {
    int64_t n = nuni_str_len(text);
    s = nuni_sql_push(s, name, (nuni_sql_value){.kind = (uint32_t)kind, .value.i = n}, nuni_str_bytes(text), (size_t)n);
    nuni_drop(text);
    return s;
}

/* Rows: a cell's number counts the names as the first row. */

static inline nuni_sql_head *nuni_sql_head_of(nuni_w rows) { return (nuni_sql_head *)nuni_str_bytes(rows); }
static inline nuni_sql_cell nuni_sql_cell_at(nuni_w rows, int64_t i) {
    nuni_sql_cell c;
    memcpy(&c, nuni_str_bytes(rows) + sizeof(nuni_sql_head) + sizeof c * (size_t)i, sizeof c);
    return c;
}
static inline const char *nuni_sql_texts(nuni_w rows) {
    const nuni_sql_head *h = nuni_sql_head_of(rows);
    return nuni_str_bytes(rows) + sizeof *h + sizeof(nuni_sql_cell) * h->columns * (h->rows + 1);
}

/* How many rows (0) or columns (1). */
static int64_t nuni_sql_count(nuni_w rows, int64_t what) {
    if (nuni_str_len(rows) == 0) return 0;
    return what ? (int64_t)nuni_sql_head_of(rows)->columns : (int64_t)nuni_sql_head_of(rows)->rows;
}
/* One more kind there is for text that begins as an array or an object of JSON does. */
static int64_t nuni_sql_kind(nuni_w rows, int64_t i) {
    nuni_sql_cell c = nuni_sql_cell_at(rows, i);
    if (c.kind != NUNI_SQL_TEXT || !c.size) return c.kind;
    char first = nuni_sql_texts(rows)[c.value.i];
    return first == '{' || first == '[' ? NUNI_SQL_JSON : c.kind;
}
static int64_t nuni_sql_int(nuni_w rows, int64_t i) { return nuni_sql_cell_at(rows, i).value.i; }
static double nuni_sql_float(nuni_w rows, int64_t i) { return nuni_sql_cell_at(rows, i).value.f; }
static nuni_w nuni_sql_text(nuni_w rows, int64_t i) {
    nuni_sql_cell c = nuni_sql_cell_at(rows, i);
    return nuni_str_of(nuni_sql_texts(rows) + c.value.i, c.size);
}

/* The column of exactly this name, or the only one like it. -1 if there is none, -2 if there are more. A decoder asks for the same ones row
 * after row, so the next is most often the one after the last. */
static int64_t nuni_sql_find(nuni_w rows, nuni_w name) {
    nuni_sql_head *h = nuni_sql_head_of(rows);
    const char *texts = nuni_sql_texts(rows), *p = nuni_str_bytes(name);
    size_t n = (size_t)nuni_str_len(name);
    uint32_t at = h->hint;
    for (uint32_t k = 0; k < h->columns; k++, at++) {
        if (at >= h->columns) at = 0;
        nuni_sql_cell c = nuni_sql_cell_at(rows, at);
        if (c.size == n && !memcmp(texts + c.value.i, p, n)) {
            h->hint = at + 1;
            return c.kind ? -2 : (int64_t)at;
        }
    }
    int64_t like = -1;
    for (uint32_t k = 0; k < h->columns; k++) {
        nuni_sql_cell c = nuni_sql_cell_at(rows, k);
        if (nuni_sql_like(texts + c.value.i, c.size, p, n)) like = like == -1 && !c.kind ? (int64_t)k : -2;
    }
    return like;
}
