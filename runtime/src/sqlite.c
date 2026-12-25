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

enum { ELMX_SQL_OPEN, ELMX_SQL_CLOSE, ELMX_SQL_QUERY, ELMX_SQL_FIRST, ELMX_SQL_EXECUTE,
       ELMX_SQL_BEGIN, ELMX_SQL_COMMIT, ELMX_SQL_ROLLBACK, ELMX_SQL_SCRIPT,
       ELMX_SQL_STREAM, ELMX_SQL_PULL, ELMX_SQL_END };

/* What an answer below 0 says; its text says why. */
enum { ELMX_SQL_CONFLICT = -1, ELMX_SQL_REFUSED = -2, ELMX_SQL_FAILED = -3 };

enum { ELMX_SQL_STATEMENTS = 64, ELMX_SQL_READERS = 8, ELMX_SQL_STREAMS = 16, ELMX_SQL_BATCH = 256, ELMX_SQL_DEPTH = 32,
       ELMX_SQL_PATIENCE = 5000 /* ms, for a lock and for another's transaction */,
       ELMX_SQL_BATCH_TIME = 5 };

typedef struct elmx_query {
    elmx_job job; /* path: the text; data: the values */
    struct elmx_query *next;
    int op;
    int64_t database, token, since;
} elmx_query;

typedef struct { elmx_query *first, *last; } elmx_queries;

typedef struct {
    char *sql;
    uint64_t hash, used;
    sqlite3_stmt *statement;
} elmx_statement;

typedef struct {
    char *bytes;
    size_t len, cap;
} elmx_bytes_c;

typedef struct {
    sqlite3 *db;
    elmx_statement cache[ELMX_SQL_STATEMENTS];
    uint64_t uses;
    int control;       /* The runtime itself speaks: it may begin and commit. */
    int denied;
    elmx_query *now;   /* Whose cancellation ends the statement. */
    int64_t busy_until;
    elmx_bytes_c cells, heap;
} elmx_connection;

typedef struct {
    struct elmx_database *database;
    pthread_cond_t ready;
    elmx_query *job;
} elmx_cursor;

typedef struct elmx_database {
    struct elmx_database *next;
    int64_t id;
    char *path;
    int memory;
    pthread_mutex_t lock;
    pthread_cond_t to_write, to_read;
    elmx_queries reads, writes, inner; /* inner: with the token of an open transaction */
    int threads, readers, idle, to_do, closing; /* to_do: how many reads wait */
    int64_t stack[ELMX_SQL_DEPTH], tokens;
    int depth;
    elmx_cursor streams[ELMX_SQL_STREAMS];
    elmx_query *close;
} elmx_database;

static struct {
    pthread_mutex_t lock;
    elmx_database *first;
    int64_t ids;
} elmx_databases = {.lock = PTHREAD_MUTEX_INITIALIZER};

static int64_t elmx_sql_now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

static void elmx_sql_put(elmx_queries *l, elmx_query *q) {
    q->next = NULL;
    if (l->last) l->last->next = q;
    else l->first = q;
    l->last = q;
}

static elmx_query *elmx_sql_take(elmx_queries *l) {
    elmx_query *q = l->first;
    if (q && (l->first = q->next) == NULL) l->last = NULL;
    return q;
}

/* Takes out the first with `token`. */
static elmx_query *elmx_sql_take_of(elmx_queries *l, int64_t token) {
    elmx_query *before = NULL, *q = l->first;
    while (q && q->token != token) q = (before = q)->next;
    if (!q) return NULL;
    if (before) before->next = q->next;
    else l->first = q->next;
    if (l->last == q) l->last = before;
    return q;
}

static int elmx_sql_stopped(elmx_query *q) { return __atomic_load_n(&q->job.stop, __ATOMIC_RELAXED); }

static void elmx_sql_fail(elmx_query *q, int64_t code, const char *why) {
    q->job.code = code;
    q->job.len = 0;
    elmx_job_add(&q->job, why, strlen(why));
}

/* Why the connection's last call failed. */
static void elmx_sql_error(elmx_connection *c, elmx_query *q, int rc) {
    const char *why = c->db ? sqlite3_errmsg(c->db) : sqlite3_errstr(rc);
    if (c->denied) why = "transactions and other databases are not for SQL here: use Sqlite.transaction or Sqlite.withDatabase";
    int64_t code = ELMX_SQL_FAILED;
    switch (rc & 255) {
        case SQLITE_CONSTRAINT: code = ELMX_SQL_CONFLICT; break;
        case SQLITE_ERROR: case SQLITE_RANGE: case SQLITE_MISMATCH: case SQLITE_AUTH: case SQLITE_TOOBIG:
            code = ELMX_SQL_REFUSED; break;
        default: break;
    }
    elmx_sql_fail(q, code, why);
}

/* A connection. */

/* The first word of a text, if it is one of `words`: its place there, or -1. */
static int elmx_sql_word(const char *sql, const char *const *words, int n) {
    sql += strspn(sql, " \t\n\r\f");
    for (int i = 0; i < n; i++)
        if (!strncasecmp(sql, words[i], strlen(words[i]))) return i;
    return -1;
}

/* BEGIN and its like in a program's text would end or outlive a transaction of the writer. */
static int elmx_sql_authorize(void *context, int action, const char *a, const char *b, const char *d, const char *t) {
    (void)a; (void)b; (void)d; (void)t;
    elmx_connection *c = context;
    if (c->control || (action != SQLITE_TRANSACTION && action != SQLITE_SAVEPOINT && action != SQLITE_ATTACH && action != SQLITE_DETACH))
        return SQLITE_OK;
    c->denied = 1;
    return SQLITE_DENY;
}

static int elmx_sql_progress(void *context) {
    elmx_connection *c = context;
    return c->now && elmx_sql_stopped(c->now);
}

/* Another process has the lock. */
static int elmx_sql_busy(void *context, int tries) {
    int64_t now = elmx_sql_now();
    elmx_connection *c = context;
    if (tries == 0) {
        c->busy_until = c->now ? c->now->since + ELMX_SQL_PATIENCE : now + ELMX_SQL_PATIENCE;
        /* It may have waited for its turn already, and the others behind it too. */
        if (c->busy_until < now + 100) c->busy_until = now + 100;
    }
    if (now >= c->busy_until || elmx_sql_progress(c)) return 0;
    sqlite3_sleep(tries < 5 ? 1 : 10);
    return 1;
}

static int elmx_sql_control(elmx_connection *c, const char *sql) {
    c->control = 1;
    int rc = sqlite3_exec(c->db, sql, NULL, NULL, NULL);
    c->control = 0;
    return rc;
}

static int elmx_sql_connect(elmx_connection *c, elmx_database *d, int writes) {
    int rc = sqlite3_open_v2(d->memory ? ":memory:" : d->path, &c->db,
                             SQLITE_OPEN_READWRITE | SQLITE_OPEN_EXRESCODE | (writes ? SQLITE_OPEN_CREATE : 0), NULL);
    if (rc == SQLITE_OK) rc = sqlite3_busy_handler(c->db, elmx_sql_busy, c);
    if (rc == SQLITE_OK) rc = sqlite3_set_authorizer(c->db, elmx_sql_authorize, c);
    if (rc == SQLITE_OK) rc = elmx_sql_control(c, writes ? "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL" : "PRAGMA query_only=1");
    if (rc == SQLITE_OK) sqlite3_progress_handler(c->db, 1000, elmx_sql_progress, c);
    return rc;
}

static void elmx_sql_disconnect(elmx_connection *c) {
    for (int i = 0; i < ELMX_SQL_STATEMENTS; i++) {
        sqlite3_finalize(c->cache[i].statement);
        free(c->cache[i].sql);
    }
    sqlite3_close(c->db);
    free(c->cells.bytes);
    free(c->heap.bytes);
    memset(c, 0, sizeof *c);
}

/* Whether more than spaces and comments is left. */
static int elmx_sql_more(const char *p) {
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
static int elmx_sql_several(char *sql) {
    for (char *p = sql; (p = strchr(p, ';')) != NULL;) {
        char next = *++p;
        if (!next) return 0;
        *p = 0;
        int complete = sqlite3_complete(sql);
        *p = next;
        if (complete) return elmx_sql_more(p);
    }
    return 0;
}

/* The statement of the query's text, kept from the last time or prepared; NULL, and its answer is there. */
static sqlite3_stmt *elmx_sql_prepare(elmx_connection *c, elmx_query *q) {
    char *sql = q->job.path;
    uint64_t hash = UINT64_C(0xcbf29ce484222325);
    for (const char *p = sql; *p; p++) hash = (hash ^ (unsigned char)*p) * UINT64_C(0x100000001b3);
    elmx_statement *oldest = &c->cache[0];
    for (int i = 0; i < ELMX_SQL_STATEMENTS; i++) {
        elmx_statement *s = &c->cache[i];
        if (s->sql && s->hash == hash && !strcmp(s->sql, sql)) {
            s->used = ++c->uses;
            return s->statement;
        }
        if (s->used < oldest->used) oldest = s;
    }
    sqlite3_stmt *s = NULL;
    if (elmx_sql_several(sql)) {
        elmx_sql_fail(q, ELMX_SQL_REFUSED, "this is more than one statement");
        return NULL;
    }
    int rc = sqlite3_prepare_v3(c->db, sql, -1, SQLITE_PREPARE_PERSISTENT, &s, NULL);
    if (rc != SQLITE_OK) {
        elmx_sql_error(c, q, rc);
        return NULL;
    }
    if (!s) {
        elmx_sql_fail(q, ELMX_SQL_REFUSED, "there is no statement in this");
        return NULL;
    }
    sqlite3_finalize(oldest->statement);
    free(oldest->sql);
    *oldest = (elmx_statement){.sql = elmx_need(strdup(sql)), .hash = hash, .used = ++c->uses, .statement = s};
    return s;
}

/* Values: for each {uint32 kind, uint32 length of the name, 8 bytes: the value or its size}, the name, and
 * the bytes of a text. Kinds, there and in the rows. */
enum { ELMX_SQL_NULL, ELMX_SQL_INT, ELMX_SQL_FLOAT, ELMX_SQL_TEXT, ELMX_SQL_BYTES, ELMX_SQL_BAD_TEXT };

typedef struct {
    uint32_t kind, name;
    union { int64_t i; double f; } value;
} elmx_sql_value;

static size_t elmx_sql_value_end(size_t at, const elmx_sql_value *v) {
    return at + sizeof *v + v->name + (v->kind >= ELMX_SQL_TEXT ? (size_t)v->value.i : 0);
}

/* Gives each parameter the value of its name, and refuses one without a value and a value without one. */
static int elmx_sql_bind(elmx_connection *c, elmx_query *q, sqlite3_stmt *s) {
    /* A stream keeps its bindings after the job that opened it. */
    sqlite3_destructor_type lifetime = q->op == ELMX_SQL_STREAM ? SQLITE_TRANSIENT : SQLITE_STATIC;
    const char *data = q->job.data;
    size_t size = q->job.size, hint = 0;
    int count = sqlite3_bind_parameter_count(s), straight = 1;
    char why[256];
    for (int i = 1; i <= count; i++) {
        const char *name = sqlite3_bind_parameter_name(s, i);
        if (!name || name[0] != ':') {
            elmx_sql_fail(q, ELMX_SQL_REFUSED, "a value has a name here, such as :id");
            return 0;
        }
        size_t n = strlen(++name), at = hint, seen = 0;
        elmx_sql_value v;
        /* Most often they come in the order of the text. */
        for (;;) {
            if (at >= size) at = 0;
            if (seen >= size) {
                snprintf(why, sizeof why, "there is no value for :%.100s", name);
                elmx_sql_fail(q, ELMX_SQL_REFUSED, why);
                return 0;
            }
            memcpy(&v, data + at, sizeof v);
            size_t end = elmx_sql_value_end(at, &v);
            seen += end - at;
            if (v.name == n && !memcmp(data + at + sizeof v, name, n)) {
                hint = end;
                break;
            }
            at = end;
            straight = 0;
        }
        const char *bytes = data + at + sizeof v + v.name;
        int rc = v.kind == ELMX_SQL_INT ? sqlite3_bind_int64(s, i, v.value.i)
               : v.kind == ELMX_SQL_FLOAT ? sqlite3_bind_double(s, i, v.value.f)
               : v.kind == ELMX_SQL_TEXT ? sqlite3_bind_text64(s, i, bytes, (sqlite3_uint64)v.value.i, lifetime, SQLITE_UTF8)
               : v.kind == ELMX_SQL_BYTES ? sqlite3_bind_blob64(s, i, bytes, (sqlite3_uint64)v.value.i, lifetime)
               : sqlite3_bind_null(s, i);
        if (rc != SQLITE_OK) {
            elmx_sql_error(c, q, rc);
            return 0;
        }
    }
    if (straight && hint == size) return 1;
    for (size_t at = 0; at < size;) {
        elmx_sql_value v;
        memcpy(&v, data + at, sizeof v);
        const char *name = data + at + sizeof v;
        int known = 0, twice = 0;
        for (size_t before = 0; before < at && !twice;) {
            elmx_sql_value w;
            memcpy(&w, data + before, sizeof w);
            twice = w.name == v.name && !memcmp(data + before + sizeof w, name, v.name);
            before = elmx_sql_value_end(before, &w);
        }
        for (int i = 1; i <= count && !known; i++) {
            const char *p = sqlite3_bind_parameter_name(s, i) + 1;
            known = strlen(p) == v.name && !memcmp(p, name, v.name);
        }
        if (!known || twice) {
            snprintf(why, sizeof why, known ? "there are two values for :%.*s" : "the text has no :%.*s",
                     v.name > 100 ? 100 : (int)v.name, name);
            elmx_sql_fail(q, ELMX_SQL_REFUSED, why);
            return 0;
        }
        at = elmx_sql_value_end(at, &v);
    }
    return 1;
}

/* Rows, as the program gets them: {uint32 columns, uint32 where to look for a name first, uint64 rows}, a
 * cell of 16 bytes for each name and then for each value, row by row, and the bytes of the texts. */
typedef struct {
    uint32_t kind, size;
    union { int64_t i; double f; } value; /* of a text: where it is in the bytes */
} elmx_sql_cell;

typedef struct {
    uint32_t columns, hint;
    uint64_t rows;
} elmx_sql_head;

static void *elmx_sql_more_room(elmx_bytes_c *b, size_t n) {
    if (b->cap - b->len < n) {
        size_t cap = b->cap ? 2 * b->cap : 1024;
        while (cap - b->len < n) cap *= 2;
        b->bytes = elmx_need(realloc(b->bytes, cap));
        b->cap = cap;
    }
    void *at = b->bytes + b->len;
    b->len += n;
    return at;
}

static elmx_sql_cell elmx_sql_text_cell(elmx_connection *c, const char *bytes, size_t n, int kind) {
    elmx_sql_cell cell = {.kind = (uint32_t)kind, .size = (uint32_t)n, .value.i = (int64_t)c->heap.len};
    if (n) memcpy(elmx_sql_more_room(&c->heap, n), bytes, n);
    return cell;
}

/* A second column of the same name is of kind 1: the name says too little then. */
static void elmx_sql_names(elmx_connection *c, sqlite3_stmt *s, int columns) {
    for (int i = 0; i < columns; i++) {
        const char *name = sqlite3_column_name(s, i);
        if (!name) name = "";
        size_t n = strlen(name);
        elmx_sql_cell cell = elmx_sql_text_cell(c, name, n, 0);
        elmx_sql_cell *cells = elmx_sql_more_room(&c->cells, sizeof cell);
        *cells = cell;
        cells = (elmx_sql_cell *)c->cells.bytes;
        for (int k = 0; k < i; k++)
            if (cells[k].size == n && (!n || !memcmp(c->heap.bytes + cells[k].value.i, name, n))) cells[k].kind = cells[i].kind = 1;
    }
}

static int elmx_sql_row(elmx_connection *c, sqlite3_stmt *s, int columns) {
    for (int i = 0; i < columns; i++) {
        elmx_sql_cell cell = {0};
        switch (sqlite3_column_type(s, i)) {
            case SQLITE_NULL: break;
            case SQLITE_INTEGER:
                cell.kind = ELMX_SQL_INT;
                cell.value.i = sqlite3_column_int64(s, i);
                break;
            case SQLITE_FLOAT:
                cell.kind = ELMX_SQL_FLOAT;
                cell.value.f = sqlite3_column_double(s, i);
                break;
            case SQLITE_TEXT: {
                const char *t = (const char *)sqlite3_column_text(s, i);
                if (!t) return SQLITE_NOMEM;
                size_t n = (size_t)sqlite3_column_bytes(s, i);
                cell = elmx_sql_text_cell(c, t, n, elmx_utf8_valid(t, (int64_t)n) == (int64_t)n ? ELMX_SQL_TEXT : ELMX_SQL_BAD_TEXT);
                break;
            }
            default: {
                const char *t = sqlite3_column_blob(s, i);
                if (!t && sqlite3_errcode(c->db) == SQLITE_NOMEM) return SQLITE_NOMEM;
                cell = elmx_sql_text_cell(c, t, (size_t)sqlite3_column_bytes(s, i), ELMX_SQL_BYTES);
            }
        }
        *(elmx_sql_cell *)elmx_sql_more_room(&c->cells, sizeof cell) = cell;
    }
    return SQLITE_OK;
}

static void elmx_sql_step(elmx_connection *c, elmx_query *q, sqlite3_stmt *s) {
    c->cells.len = c->heap.len = 0;
    int64_t before = sqlite3_total_changes64(c->db);
    uint64_t rows = 0;
    int columns = 0, rc;
    int first = q->op == ELMX_SQL_FIRST && sqlite3_stmt_readonly(s);
    while ((rc = sqlite3_step(s)) == SQLITE_ROW) {
        if (q->op == ELMX_SQL_EXECUTE || (q->op == ELMX_SQL_FIRST && rows)) continue;
        if (!rows++) {
            /* After the first step: that may prepare it again, for a table that changed. */
            columns = sqlite3_column_count(s);
            elmx_sql_names(c, s, columns);
        }
        rc = elmx_sql_row(c, s, columns);
        if (rc != SQLITE_OK) break;
        if (q->op == ELMX_SQL_PULL && (rows >= 512 || c->cells.len + c->heap.len >= 65536)) {
            rc = SQLITE_ROW;
            break;
        }
        if (first) {
            rc = SQLITE_DONE;
            break;
        }
    }
    if (rc != SQLITE_DONE && rc != SQLITE_ROW) {
        elmx_sql_error(c, q, rc);
    } else if (q->op == ELMX_SQL_EXECUTE) {
        q->job.code = sqlite3_total_changes64(c->db) == before ? 0 : sqlite3_changes64(c->db);
    } else if (rows) {
        /* Stepping again after DONE would start the statement over. */
        if (q->op == ELMX_SQL_PULL && rc == SQLITE_DONE) q->job.code = 1;
        elmx_sql_head head = {.columns = (uint32_t)columns, .rows = rows};
        elmx_job_room(&q->job, sizeof head + c->cells.len + c->heap.len);
        elmx_job_add(&q->job, (char *)&head, sizeof head);
        elmx_job_add(&q->job, c->cells.bytes, c->cells.len);
        if (c->heap.len) elmx_job_add(&q->job, c->heap.bytes, c->heap.len);
    }
    /* What one large answer took is not kept. */
    if (c->cells.cap + c->heap.cap > (size_t)1 << 21) {
        free(c->cells.bytes);
        free(c->heap.bytes);
        c->cells = c->heap = (elmx_bytes_c){0};
    }
}

/* Runs one statement and leaves the answer: the rows, or how many it changed. 0: it writes, and this is a
 * reader's connection. */
static int elmx_sql_run(elmx_connection *c, elmx_query *q, int reader) {
    c->now = q;
    c->denied = 0;
    q->job.len = 0;
    q->job.code = 0;
    sqlite3_stmt *s = elmx_sql_prepare(c, q);
    if (!s) return 1;
    int reads = sqlite3_stmt_readonly(s);
    if (reader && !reads) {
        c->now = NULL;
        return 0;
    }
    if (!elmx_sql_bind(c, q, s)) {
        sqlite3_clear_bindings(s);
        return 1;
    }
    /* VACUUM is made of statements that are not for others. */
    static const char *const vacuum[] = {"vacuum"};
    c->control = elmx_sql_word(q->job.path, vacuum, 1) == 0;
    elmx_sql_step(c, q, s);
    c->control = 0;
    sqlite3_reset(s);
    sqlite3_clear_bindings(s);
    c->now = NULL;
    return 1;
}

/* Several statements without values. */
static void elmx_sql_script(elmx_connection *c, elmx_query *q) {
    c->now = q;
    c->denied = 0;
    q->job.code = 0;
    int rc = sqlite3_exec(c->db, q->job.path, NULL, NULL, NULL);
    if (rc != SQLITE_OK) elmx_sql_error(c, q, rc);
    c->now = NULL;
}

/* The threads. */

static void elmx_sql_done(elmx_query *q) {
    pthread_mutex_lock(&elmx_jobs.lock);
    elmx_job_give(&q->job);
    pthread_mutex_unlock(&elmx_jobs.lock);
}

/* A paused statement holds its read snapshot, but no thread or connection of the ordinary readers.
 * Only this thread touches the connection. The database lock protects its slot and the next job. */
static void *elmx_sql_stream(void *arg) {
    elmx_cursor *cursor = arg;
    elmx_database *d = cursor->database;
    elmx_query *q = cursor->job;
    elmx_connection c = {.now = q};
    int rc = elmx_sql_connect(&c, d, 0);
    sqlite3_stmt *s = NULL;
    if (rc != SQLITE_OK) {
        elmx_sql_error(&c, q, rc);
    } else if ((s = elmx_sql_prepare(&c, q)) != NULL) {
        if (!sqlite3_stmt_readonly(s) || !sqlite3_column_count(s))
            elmx_sql_fail(q, ELMX_SQL_REFUSED, "a stream needs a read statement");
        else if (elmx_sql_bind(&c, q, s))
            q->job.code = cursor - d->streams + 1;
    }
    if (q->job.code < 0) goto end;
    /* Even after a failed pull, keep the slot until its scope gives it back. */
    for (;;) {
        c.now = NULL;
        pthread_mutex_lock(&d->lock);
        cursor->job = NULL;
        pthread_mutex_unlock(&d->lock);
        elmx_sql_done(q);
        pthread_mutex_lock(&d->lock);
        while (!cursor->job && !d->closing) pthread_cond_wait(&cursor->ready, &d->lock);
        q = cursor->job;
        pthread_mutex_unlock(&d->lock);
        if (!q || q->op == ELMX_SQL_END) break;
        c.now = q;
        elmx_sql_step(&c, q, s);
    }
end:
    elmx_sql_disconnect(&c);
    pthread_mutex_lock(&d->lock);
    pthread_cond_destroy(&cursor->ready);
    cursor->database = NULL;
    d->threads--;
    pthread_cond_signal(&d->to_write);
    pthread_mutex_unlock(&d->lock);
    if (q) elmx_sql_done(q);
    return NULL;
}

static void *elmx_sql_reader(void *arg) {
    elmx_database *d = arg;
    elmx_connection c = {0};
    pthread_mutex_lock(&d->lock);
    for (;;) {
        while (!d->reads.first && !d->closing) {
            d->idle++;
            pthread_cond_wait(&d->to_read, &d->lock);
            d->idle--;
        }
        elmx_query *q = elmx_sql_take(&d->reads);
        if (!q) break;
        d->to_do--;
        pthread_mutex_unlock(&d->lock);
        int ran = 1;
        if (!elmx_sql_stopped(q)) {
            int rc = c.db ? SQLITE_OK : elmx_sql_connect(&c, d, 0);
            if (rc != SQLITE_OK) {
                elmx_sql_error(&c, q, rc);
                q->job.code = ELMX_SQL_FAILED;
                elmx_sql_disconnect(&c);
            } else {
                ran = elmx_sql_run(&c, q, 1);
            }
        }
        if (ran) elmx_sql_done(q);
        pthread_mutex_lock(&d->lock);
        if (!ran) {
            elmx_sql_put(&d->writes, q);
            pthread_cond_signal(&d->to_write);
        }
    }
    pthread_mutex_unlock(&d->lock);
    elmx_sql_disconnect(&c);
    pthread_mutex_lock(&d->lock);
    d->threads--;
    pthread_cond_signal(&d->to_write);
    pthread_mutex_unlock(&d->lock);
    return NULL;
}

/* Whether it may share a transaction with others: it changes rows, or reads. Others, such as VACUUM and
 * most of PRAGMA, are not for one. */
static int elmx_sql_shares(const elmx_query *q) {
    static const char *const words[] = {"insert", "update", "delete", "replace", "with", "select"};
    return (q->op == ELMX_SQL_QUERY || q->op == ELMX_SQL_FIRST || q->op == ELMX_SQL_EXECUTE) && elmx_sql_word(q->job.path, words, 6) >= 0;
}

/* Whether it most likely reads. If not, the reader finds out and gives it to the writer. */
static int elmx_sql_reads(const elmx_query *q) {
    static const char *const words[] = {"select", "with"};
    return (q->op == ELMX_SQL_QUERY || q->op == ELMX_SQL_FIRST) && elmx_sql_word(q->job.path, words, 2) >= 0;
}

/* Runs `q` and what comes meanwhile as one transaction, and answers once it is kept. If it cannot be kept
 * as a whole, each runs again on its own, and gets the answer that is its own. */
static void elmx_sql_together(elmx_database *d, elmx_connection *c, elmx_query *q) {
    elmx_query *all[ELMX_SQL_BATCH];
    int n = 0, kept = 0;
    int64_t since = elmx_sql_now();
    c->now = q;
    int rc = elmx_sql_control(c, "BEGIN IMMEDIATE");
    c->now = NULL;
    if (rc != SQLITE_OK) {
        elmx_sql_error(c, q, rc);
        elmx_sql_done(q);
        return;
    }
    while (q) {
        all[n++] = q;
        if (!elmx_sql_stopped(q)) elmx_sql_run(c, q, 0);
        if (sqlite3_get_autocommit(c->db)) break;
        /* A foreign key that is checked at the end, and is wrong so far: another's change could make it right. */
        int open = 0, most;
        sqlite3_db_status(c->db, SQLITE_DBSTATUS_DEFERRED_FKS, &open, &most, 0);
        if (open) {
            elmx_sql_control(c, "ROLLBACK");
            break;
        }
        q = NULL;
        if (n < ELMX_SQL_BATCH && elmx_sql_now() - since < ELMX_SQL_BATCH_TIME) {
            pthread_mutex_lock(&d->lock);
            if (d->writes.first && elmx_sql_shares(d->writes.first)) q = elmx_sql_take(&d->writes);
            pthread_mutex_unlock(&d->lock);
        }
    }
    if (!sqlite3_get_autocommit(c->db)) {
        kept = elmx_sql_control(c, "COMMIT") == SQLITE_OK;
        if (!kept && !sqlite3_get_autocommit(c->db)) elmx_sql_control(c, "ROLLBACK");
    }
    for (int i = 0; i < n; i++) {
        if (!kept && !elmx_sql_stopped(all[i])) elmx_sql_run(c, all[i], 0);
        elmx_sql_done(all[i]);
    }
}

/* What a transaction needs of the writer. */
static void elmx_sql_bracket(elmx_database *d, elmx_connection *c, elmx_query *q) {
    int rc, depth = d->depth;
    c->denied = 0;
    q->job.code = 0;
    if (q->op == ELMX_SQL_BEGIN) {
        if (depth == ELMX_SQL_DEPTH) {
            elmx_sql_fail(q, ELMX_SQL_FAILED, "too many transactions in each other");
            return;
        }
        c->now = q;
        rc = elmx_sql_control(c, depth ? "SAVEPOINT elmx" : "BEGIN IMMEDIATE");
        c->now = NULL;
        if (rc != SQLITE_OK) {
            elmx_sql_error(c, q, rc);
            return;
        }
        pthread_mutex_lock(&d->lock);
        q->job.code = d->stack[d->depth++] = ++d->tokens;
        pthread_mutex_unlock(&d->lock);
        return;
    }
    if (q->op == ELMX_SQL_COMMIT) {
        if (sqlite3_get_autocommit(c->db)) {
            elmx_sql_fail(q, ELMX_SQL_FAILED, "SQLite undid the transaction after an error in it");
        } else {
            rc = elmx_sql_control(c, depth > 1 ? "RELEASE elmx" : "COMMIT");
            if (rc != SQLITE_OK) elmx_sql_error(c, q, rc);
        }
    }
    if ((q->op == ELMX_SQL_ROLLBACK || q->job.code < 0) && !sqlite3_get_autocommit(c->db))
        elmx_sql_control(c, depth > 1 ? "ROLLBACK TO elmx; RELEASE elmx" : "ROLLBACK");
    pthread_mutex_lock(&d->lock);
    d->depth--;
    pthread_mutex_unlock(&d->lock);
}

static void elmx_sql_write(elmx_database *d, elmx_connection *c, elmx_query *q) {
    int bracket = q->op == ELMX_SQL_BEGIN || q->op == ELMX_SQL_COMMIT || q->op == ELMX_SQL_ROLLBACK;
    /* The end of a transaction is due even if its fiber is to stop. */
    if (elmx_sql_stopped(q) && q->op != ELMX_SQL_ROLLBACK) {
        elmx_sql_fail(q, ELMX_SQL_FAILED, "cancelled");
    } else if (d->depth && sqlite3_get_autocommit(c->db) && q->op != ELMX_SQL_COMMIT && q->op != ELMX_SQL_ROLLBACK) {
        elmx_sql_fail(q, ELMX_SQL_FAILED, "SQLite undid the transaction after an error in it");
    } else if (bracket) {
        elmx_sql_bracket(d, c, q);
    } else if (q->op == ELMX_SQL_SCRIPT) {
        elmx_sql_script(c, q);
    } else if (!d->depth && !d->memory && elmx_sql_shares(q)) {
        elmx_sql_together(d, c, q);
        return;
    } else {
        elmx_sql_run(c, q, 0);
    }
    elmx_sql_done(q);
}

/* Takes out of `l`, before `out`, what no longer waits for the transaction to end: it is cancelled, or has
 * waited too long, most likely for the transaction it is in itself. The lock is held. */
static elmx_query *elmx_sql_impatient(elmx_queries *l, int64_t now, elmx_query *out) {
    elmx_query *before = NULL, *q = l->first, *next;
    for (; q; q = next) {
        next = q->next;
        int late = now - q->since >= ELMX_SQL_PATIENCE;
        if (!late && !elmx_sql_stopped(q)) {
            before = q;
            continue;
        }
        if (before) before->next = next;
        else l->first = next;
        if (l->last == q) l->last = before;
        elmx_sql_fail(q, ELMX_SQL_FAILED, "another transaction has the database for 5 seconds; in a transaction, use the Database it gives");
        q->next = out;
        out = q;
    }
    return out;
}

static void *elmx_sql_writer(void *arg) {
    elmx_database *d = arg;
    elmx_connection c = {0};
    pthread_mutex_lock(&d->lock);
    elmx_query *q = elmx_sql_take(&d->writes); /* The one that opens it. */
    pthread_mutex_unlock(&d->lock);
    int rc = elmx_sql_connect(&c, d, 1);
    if (rc != SQLITE_OK) {
        elmx_sql_error(&c, q, rc);
        q->job.code = ELMX_SQL_FAILED;
        goto end;
    }
    q->job.code = d->id;
    pthread_mutex_lock(&elmx_databases.lock);
    d->next = elmx_databases.first;
    elmx_databases.first = d;
    pthread_mutex_unlock(&elmx_databases.lock);
    elmx_sql_done(q);
    pthread_mutex_lock(&d->lock);
    for (;;) {
        q = d->depth ? elmx_sql_take_of(&d->inner, d->stack[d->depth - 1]) : elmx_sql_take(&d->writes);
        if (q) {
            int64_t token = q->token;
            int depth = d->depth;
            pthread_mutex_unlock(&d->lock);
            elmx_sql_write(d, &c, q);
            pthread_mutex_lock(&d->lock);
            /* What came for a transaction while that ended. */
            while (d->depth < depth && (q = elmx_sql_take_of(&d->inner, token)) != NULL) {
                pthread_mutex_unlock(&d->lock);
                elmx_sql_fail(q, ELMX_SQL_FAILED, "this transaction has ended");
                elmx_sql_done(q);
                pthread_mutex_lock(&d->lock);
            }
            continue;
        }
        if (d->closing && (d->depth || d->threads == 1)) {
            if (!d->depth) break;
            d->depth = 0;
            if (!sqlite3_get_autocommit(c.db)) elmx_sql_control(&c, "ROLLBACK");
            continue;
        }
        if (d->depth && (d->writes.first || d->inner.first)) {
            int64_t now = elmx_sql_now();
            elmx_query *out = elmx_sql_impatient(&d->inner, now, elmx_sql_impatient(&d->writes, now, NULL));
            if (out) {
                pthread_mutex_unlock(&d->lock);
                for (; out; out = q) {
                    q = out->next;
                    elmx_sql_done(out);
                }
                pthread_mutex_lock(&d->lock);
                continue;
            }
            int64_t until = INT64_MAX;
            if (d->writes.first) until = d->writes.first->since;
            if (d->inner.first && d->inner.first->since < until) until = d->inner.first->since;
            until += ELMX_SQL_PATIENCE;
            struct timespec t = {.tv_sec = until / 1000, .tv_nsec = until % 1000 * 1000000};
            pthread_cond_timedwait(&d->to_write, &d->lock, &t);
        } else {
            pthread_cond_wait(&d->to_write, &d->lock);
        }
    }
    q = d->close;
    pthread_mutex_unlock(&d->lock);
end:
    elmx_sql_disconnect(&c);
    pthread_mutex_destroy(&d->lock);
    pthread_cond_destroy(&d->to_read);
    pthread_cond_destroy(&d->to_write);
    free(d->path);
    free(d);
    elmx_sql_done(q);
    return NULL;
}

/* A fiber's side. */

/* A cancelled fiber is not to wait for another's transaction. The pool's lock is held. */
static void elmx_sql_stop(elmx_job *j) {
    int64_t id = ((elmx_query *)j)->database;
    pthread_mutex_lock(&elmx_databases.lock);
    for (elmx_database *d = elmx_databases.first; d; d = d->next)
        if (d->id == id) {
            pthread_mutex_lock(&d->lock);
            pthread_cond_signal(&d->to_write);
            pthread_mutex_unlock(&d->lock);
        }
    pthread_mutex_unlock(&elmx_databases.lock);
}

static elmx_query *elmx_sql_job(int op, char *text, elmx_w values, elmx_w then) {
    elmx_wait(ELMX_WORKS, then);
    elmx_fiber *f = elmx_host.now;
    f->text = values;
    elmx_query *q = elmx_need(calloc(1, sizeof *q));
    q->job = (elmx_job){.fiber = f, .host = &elmx_host, .op = ELMX_SQL, .path = text, .data = elmx_str_bytes(values),
                        .size = (size_t)elmx_str_len(values), .stopped = elmx_sql_stop};
    q->op = op;
    q->since = elmx_sql_now();
    f->code = (int64_t)(intptr_t)&q->job;
    return q;
}

static void elmx_sql_refuse(elmx_w values, elmx_w then, int64_t code, const char *why) {
    elmx_drop(values);
    elmx_answers(then, code, elmx_str_of(why, (int64_t)strlen(why)));
}

/* Opens `path`, or for "" a database in memory: its number. */
static int64_t elmx_sql_open(char *path, elmx_w values, elmx_w then) {
    elmx_database *d = elmx_need(calloc(1, sizeof *d));
    d->memory = !*path;
    /* To SQLite a name with a colon in front may be more than a name. */
    d->path = elmx_need(malloc(strlen(path) + 3));
    sprintf(d->path, "%s%s", *path == ':' ? "./" : "", path);
    pthread_condattr_t attr;
    pthread_condattr_init(&attr);
    pthread_condattr_setclock(&attr, CLOCK_MONOTONIC);
    pthread_mutex_init(&d->lock, NULL);
    pthread_cond_init(&d->to_write, &attr);
    pthread_cond_init(&d->to_read, NULL);
    pthread_condattr_destroy(&attr);
    pthread_mutex_lock(&elmx_databases.lock);
    d->id = ++elmx_databases.ids;
    pthread_mutex_unlock(&elmx_databases.lock);
    elmx_sql_put(&d->writes, elmx_sql_job(ELMX_SQL_OPEN, path, values, then));
    d->threads = 1;
    if (!elmx_start_thread(elmx_sql_writer, d, 1 << 20)) elmx_out_of_memory();
    return 0;
}

static int64_t elmx_host_sql(int64_t op, int64_t database, int64_t token, elmx_w sql, elmx_w values, elmx_w then) {
    char *text = elmx_c_string(sql);
    elmx_drop(sql);
    if (!text) {
        elmx_sql_refuse(values, then, op == ELMX_SQL_OPEN ? ELMX_SQL_FAILED : ELMX_SQL_REFUSED, "a character 0 in the text");
        return 0;
    }
    if (op == ELMX_SQL_OPEN) return elmx_sql_open(text, values, then);
    pthread_mutex_lock(&elmx_databases.lock);
    elmx_database **at = &elmx_databases.first, *d;
    while ((d = *at) != NULL && d->id != database) at = &d->next;
    if (!d) {
        pthread_mutex_unlock(&elmx_databases.lock);
        free(text);
        elmx_sql_refuse(values, then, ELMX_SQL_FAILED, "the database is closed");
        return 0;
    }
    pthread_mutex_lock(&d->lock);
    elmx_cursor *cursor = NULL;
    if (op == ELMX_SQL_STREAM) {
        const char *why = token ? "cannot stream in a transaction" : d->memory ? "cannot stream a database in memory" : NULL;
        if (!why) {
            for (int i = 0; i < ELMX_SQL_STREAMS; i++)
                if (!d->streams[i].database) {
                    cursor = &d->streams[i];
                    break;
                }
            if (!cursor) why = "too many open streams on this database";
        }
        if (why) {
            pthread_mutex_unlock(&d->lock);
            pthread_mutex_unlock(&elmx_databases.lock);
            free(text);
            elmx_sql_refuse(values, then, ELMX_SQL_FAILED, why);
            return 0;
        }
    } else if (op == ELMX_SQL_PULL || op == ELMX_SQL_END) {
        cursor = &d->streams[token - 1];
        token = 0;
    }
    int open = token == 0;
    for (int i = 0; i < d->depth; i++) open |= d->stack[i] == token;
    if (!open) {
        pthread_mutex_unlock(&d->lock);
        pthread_mutex_unlock(&elmx_databases.lock);
        free(text);
        /* The end of one that has been committed. */
        if (op == ELMX_SQL_ROLLBACK) {
            elmx_drop(values);
            elmx_answers(then, 0, elmx_no_text());
        } else {
            elmx_sql_refuse(values, then, ELMX_SQL_FAILED, "this transaction has ended");
        }
        return 0;
    }
    elmx_query *q = elmx_sql_job((int)op, text, values, then);
    q->database = database;
    q->token = token;
    if (cursor) {
        cursor->job = q;
        if (op == ELMX_SQL_STREAM) {
            cursor->database = d;
            pthread_cond_init(&cursor->ready, NULL);
            d->threads++;
            if (!elmx_start_thread(elmx_sql_stream, cursor, 1 << 20)) {
                d->threads--;
                cursor->database = NULL;
                pthread_cond_destroy(&cursor->ready);
                pthread_mutex_unlock(&d->lock);
                pthread_mutex_unlock(&elmx_databases.lock);
                elmx_sql_fail(q, ELMX_SQL_FAILED, "cannot start a stream reader");
                elmx_sql_done(q);
                return 0;
            }
        } else {
            pthread_cond_signal(&cursor->ready);
        }
    } else if (op == ELMX_SQL_CLOSE) {
        *at = d->next;
        d->close = q;
        d->closing = 1;
        for (int i = 0; i < ELMX_SQL_STREAMS; i++)
            if (d->streams[i].database) pthread_cond_signal(&d->streams[i].ready);
        pthread_cond_broadcast(&d->to_read);
        pthread_cond_signal(&d->to_write);
    } else if (token) {
        elmx_sql_put(&d->inner, q);
        pthread_cond_signal(&d->to_write);
    } else if (!d->memory && elmx_sql_reads(q)) {
        elmx_sql_put(&d->reads, q);
        if (++d->to_do > d->idle && d->readers < ELMX_SQL_READERS) {
            d->readers++;
            d->threads++;
            if (!elmx_start_thread(elmx_sql_reader, d, 1 << 20)) {
                d->threads--;
                if (--d->readers == 0) elmx_out_of_memory();
            }
        }
        if (d->idle) pthread_cond_signal(&d->to_read);
    } else {
        elmx_sql_put(&d->writes, q);
        pthread_cond_signal(&d->to_write);
    }
    pthread_mutex_unlock(&d->lock);
    pthread_mutex_unlock(&elmx_databases.lock);
    return 0;
}

/* Values for a statement: each function gives `s` with one more. */

static elmx_w elmx_sql_push(elmx_w s, elmx_w name, elmx_sql_value v, const char *bytes, size_t n) {
    size_t used = (size_t)elmx_str_len(s), k = (size_t)elmx_str_len(name), more = sizeof v + k + n;
    v.name = (uint32_t)k;
    if (k > UINT32_MAX || more > (size_t)INT64_MAX - used) elmx_out_of_memory();
    s = elmx_str_reserve(s, used + more);
    char *o = (char *)(ELMX_F(s) + 1) + used;
    memcpy(o, &v, sizeof v);
    memcpy(o + sizeof v, elmx_str_bytes(name), k);
    if (n) memcpy(o + sizeof v + k, bytes, n);
    ELMX_F(s)[0] = used + more;
    elmx_drop(name);
    return s;
}

static elmx_w elmx_sql_push_int(elmx_w s, elmx_w name, int64_t kind, int64_t x) {
    return elmx_sql_push(s, name, (elmx_sql_value){.kind = (uint32_t)kind, .value.i = x}, NULL, 0);
}

static elmx_w elmx_sql_push_float(elmx_w s, elmx_w name, double x) {
    return elmx_sql_push(s, name, (elmx_sql_value){.kind = ELMX_SQL_FLOAT, .value.f = x}, NULL, 0);
}

static elmx_w elmx_sql_push_text(elmx_w s, elmx_w name, int64_t kind, elmx_w text) {
    int64_t n = elmx_str_len(text);
    s = elmx_sql_push(s, name, (elmx_sql_value){.kind = (uint32_t)kind, .value.i = n}, elmx_str_bytes(text), (size_t)n);
    elmx_drop(text);
    return s;
}

/* Rows: a cell's number counts the names as the first row. */

static inline elmx_sql_head *elmx_sql_head_of(elmx_w rows) { return (elmx_sql_head *)elmx_str_bytes(rows); }
static inline elmx_sql_cell elmx_sql_cell_at(elmx_w rows, int64_t i) {
    elmx_sql_cell c;
    memcpy(&c, elmx_str_bytes(rows) + sizeof(elmx_sql_head) + sizeof c * (size_t)i, sizeof c);
    return c;
}
static inline const char *elmx_sql_texts(elmx_w rows) {
    const elmx_sql_head *h = elmx_sql_head_of(rows);
    return elmx_str_bytes(rows) + sizeof *h + sizeof(elmx_sql_cell) * h->columns * (h->rows + 1);
}

/* How many rows (0) or columns (1). */
static int64_t elmx_sql_count(elmx_w rows, int64_t what) {
    if (elmx_str_len(rows) == 0) return 0;
    return what ? (int64_t)elmx_sql_head_of(rows)->columns : (int64_t)elmx_sql_head_of(rows)->rows;
}
static int64_t elmx_sql_kind(elmx_w rows, int64_t i) { return elmx_sql_cell_at(rows, i).kind; }
static int64_t elmx_sql_int(elmx_w rows, int64_t i) { return elmx_sql_cell_at(rows, i).value.i; }
static double elmx_sql_float(elmx_w rows, int64_t i) { return elmx_sql_cell_at(rows, i).value.f; }
static elmx_w elmx_sql_text(elmx_w rows, int64_t i) {
    elmx_sql_cell c = elmx_sql_cell_at(rows, i);
    return elmx_str_of(elmx_sql_texts(rows) + c.value.i, c.size);
}

/* The column of a name, -1 if there is none, -2 if there are more. A decoder asks for the same ones row
 * after row, so the next is most often the one after the last. */
static int64_t elmx_sql_find(elmx_w rows, elmx_w name) {
    elmx_sql_head *h = elmx_sql_head_of(rows);
    const char *texts = elmx_sql_texts(rows), *p = elmx_str_bytes(name);
    size_t n = (size_t)elmx_str_len(name);
    uint32_t at = h->hint;
    for (uint32_t k = 0; k < h->columns; k++, at++) {
        if (at >= h->columns) at = 0;
        elmx_sql_cell c = elmx_sql_cell_at(rows, at);
        if (c.size == n && !memcmp(texts + c.value.i, p, n)) {
            h->hint = at + 1;
            return c.kind ? -2 : (int64_t)at;
        }
    }
    return -1;
}
