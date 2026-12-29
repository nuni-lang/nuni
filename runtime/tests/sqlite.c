/* SQLite as the library uses it: values there and back, what goes wrong and how that is named, many writers at once,
 * transactions, and streams that read what was there when they began. */

#define MANY 100

static nuni_fiber f, all[MANY];
static int64_t db;

static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static nuni_w text(const char *s) { return nuni_str_of(s, (int64_t)strlen(s)); }

static void ask(nuni_fiber *who, int op, int64_t token, const char *sql, nuni_w values) {
    nuni_host.now = who;
    who->waits = NUNI_RUNS;
    who->then = NUNI_NO_STEP;
    nuni_host_sql(op, db, token, text(sql), values, NUNI_NO_STEP);
}

/* The answer's number. Its text stays until the next question. */
static int64_t answer(nuni_fiber *who) {
    for (int i = 0; i < 1000 && who->waits != NUNI_READY; i++) nuni_poll(20);
    expect(who->waits == NUNI_READY, "no answer");
    nuni_dequeue(who);
    who->waits = NUNI_RUNS;
    return who->code;
}

static void done(nuni_fiber *who) {
    nuni_drop(who->text);
    who->text = nuni_no_text();
}

static int64_t sql(int op, int64_t token, const char *what) {
    done(&f);
    ask(&f, op, token, what, nuni_no_text());
    return answer(&f);
}

/* An answer below 0, by its name and what SQLite calls it. */
static void wrong(const char *what, int64_t code) {
    static const char *const names[] = {"conflict", "refused", "failed"};
    expect(code < 0 && code >= -3, what);
    printf("%s: %s, %.*s\n", what, names[-1 - code], (int)nuni_str_len(f.text), nuni_str_bytes(f.text));
}

/* The only number of the only row. */
static int64_t number(int64_t token, const char *what) {
    expect(sql(NUNI_SQL_FIRST, token, what) == 0 && nuni_sql_count(f.text, 0) == 1, what);
    return nuni_sql_int(f.text, nuni_sql_count(f.text, 1));
}

static void values(void) {
    nuni_w v = nuni_str_of("", 0);
    v = nuni_sql_push_int(v, text("whole"), NUNI_SQL_INT, INT64_MIN);
    v = nuni_sql_push_float(v, text("part"), 0.1);
    v = nuni_sql_push_text(v, text("word"), NUNI_SQL_TEXT, text("a\xC3\xA9'; drop"));
    v = nuni_sql_push_text(v, text("raw"), NUNI_SQL_BYTES, nuni_str_of("\0\xFF\0", 3));
    v = nuni_sql_push_text(v, text("tree"), NUNI_SQL_TEXT, text("[1]"));
    v = nuni_sql_push_int(v, text("none"), NUNI_SQL_NULL, 0);
    v = nuni_sql_push_text(v, text("empty"), NUNI_SQL_TEXT, text(""));
    done(&f);
    ask(&f, NUNI_SQL_QUERY, 0, "select :whole as whole, :part as part, :word as word, :raw as raw, :tree as tree_top, :none as a, :empty as a, cast(x'FF' as text) as bad", v);
    expect(answer(&f) == 0, "values");
    nuni_w r = f.text;
    expect(nuni_sql_count(r, 0) == 1 && nuni_sql_count(r, 1) == 8, "one row of eight");
    static const int kinds[] = {NUNI_SQL_INT, NUNI_SQL_FLOAT, NUNI_SQL_TEXT, NUNI_SQL_BYTES, NUNI_SQL_JSON, NUNI_SQL_NULL, NUNI_SQL_TEXT, NUNI_SQL_BAD_TEXT};
    for (int i = 0; i < 8; i++) expect(nuni_sql_kind(r, 8 + i) == kinds[i], "a value of another kind");
    expect(nuni_sql_int(r, 8) == INT64_MIN && nuni_sql_float(r, 9) == 0.1, "a number");
    nuni_w word = nuni_sql_text(r, 10), raw = nuni_sql_text(r, 11), empty = nuni_sql_text(r, 14);
    expect(nuni_str_len(word) == 10 && !memcmp(nuni_str_bytes(word), "a\xC3\xA9'; drop", 10), "a text");
    expect(nuni_str_len(raw) == 3 && !memcmp(nuni_str_bytes(raw), "\0\xFF\0", 3) && nuni_str_len(empty) == 0, "bytes");
    nuni_drop(word), nuni_drop(raw), nuni_drop(empty);
    /* A column by its name, by one that is like it, and one that is there twice. */
    static const struct { const char *name; int64_t at; } find[] = {{"raw", 3}, {"whole", 0}, {"treeTop", 4}, {"WHOLE", 0}, {"a", -2}, {"b", -1}, {"", -1}, {"part", 1}};
    for (size_t i = 0; i < sizeof find / sizeof *find; i++) {
        nuni_w name = text(find[i].name);
        if (nuni_sql_find(r, name) != find[i].at) printf("\"%s\" is at %ld\n", find[i].name, (long)nuni_sql_find(r, name));
        nuni_drop(name);
    }
    /* Two that are like it, and neither is it: which one is meant? */
    expect(sql(NUNI_SQL_QUERY, 0, "select 1 as created_at, 2 as createdAt") == 0, "two like it");
    nuni_w name = text("created-at");
    expect(nuni_sql_find(f.text, name) == -2, "one of two that are like it");
    nuni_drop(name);
    expect(sql(NUNI_SQL_QUERY, 0, "select 1 where 0") == 0 && nuni_sql_count(f.text, 0) == 0, "no rows");
    printf("values\n");
}

static void one_value(const char *what, const char *name, const char *sql_text) {
    done(&f);
    ask(&f, NUNI_SQL_QUERY, 0, sql_text, nuni_sql_push_int(nuni_str_of("", 0), text(name), NUNI_SQL_INT, 1));
    wrong(what, answer(&f));
}

static void mistakes(void) {
    expect(sql(NUNI_SQL_SCRIPT, 0, "create table t (id integer primary key, name text unique not null); create table u (t references t (id) deferrable initially deferred); pragma foreign_keys = on") == 0, "tables");
    expect(sql(NUNI_SQL_EXECUTE, 0, "insert into t values (1, 'one'), (2, 'two')") == 2, "two rows");
    expect(sql(NUNI_SQL_EXECUTE, 0, "update t set name = 'x' where id = 9") == 0, "no row");
    wrong("the same id", sql(NUNI_SQL_EXECUTE, 0, "insert into t values (1, 'again')"));
    wrong("the same name", sql(NUNI_SQL_EXECUTE, 0, "insert into t values (3, 'one')"));
    wrong("no name", sql(NUNI_SQL_EXECUTE, 0, "insert into t values (3, null)"));
    wrong("no such table", sql(NUNI_SQL_QUERY, 0, "select * from v"));
    wrong("two statements", sql(NUNI_SQL_EXECUTE, 0, "delete from t; delete from u"));
    wrong("no statement", sql(NUNI_SQL_EXECUTE, 0, " -- nothing\n/* at all */"));
    wrong("a transaction in SQL", sql(NUNI_SQL_EXECUTE, 0, "begin"));
    one_value("a value nobody wants", "x", "select 1");
    one_value("a value that is missing", "x", "select :x, :y");
    one_value("a value without a name", "x", "select ?");
    expect(sql(NUNI_SQL_EXECUTE, 0, "delete from t where id = 1; -- one") == 1, "a remark behind it");
    done(&f);
    nuni_host.now = &f;
    nuni_host_sql(NUNI_SQL_QUERY, db, 0, nuni_str_of("select\0 1", 9), nuni_no_text(), NUNI_NO_STEP);
    wrong("a zero in the text", answer(&f));
    expect(number(0, "select count(*) from t") == 1, "a mistake left something");
}

/* All at once, two of them wrong, one only when all is to be kept: they alone fail, and the others are kept. */
static void writers(void) {
    expect(sql(NUNI_SQL_SCRIPT, 0, "create table n (n integer primary key)") == 0, "a table");
    for (int i = 0; i < MANY; i++)
        ask(&all[i], NUNI_SQL_EXECUTE, 0, i == 70 ? "insert into u values (:n)" : "insert into n values (:n)", nuni_sql_push_int(nuni_str_of("", 0), text("n"), NUNI_SQL_INT, i == 50 ? 49 : i));
    int bad = 0;
    for (int i = 0; i < MANY; i++) {
        int64_t code = answer(&all[i]);
        done(&all[i]);
        if (code != 1) expect(code == NUNI_SQL_CONFLICT, "a writer fails otherwise"), bad++;
    }
    printf("%d of %d fail, %ld are kept\n", bad, MANY, (long)number(0, "select count(*) from n"));
    for (int i = 0; i < MANY; i++) ask(&all[i], NUNI_SQL_FIRST, 0, "select count(*) from n", nuni_no_text());
    for (int i = 0; i < MANY; i++) {
        expect(answer(&all[i]) == 0 && nuni_sql_int(all[i].text, 1) == MANY - 2, "a reader");
        done(&all[i]);
    }
}

static void transactions(void) {
    const char *count = "select count(*) from n", *add = "insert into n values ((select max(n) + 1 from n))";
    int64_t before = number(0, count), outer = sql(NUNI_SQL_BEGIN, 0, "");
    expect(outer > 0 && sql(NUNI_SQL_EXECUTE, outer, add) == 1, "in a transaction");
    expect(number(outer, count) == before + 1 && number(0, count) == before, "others see it too early");
    /* Another's write waits for its end. */
    ask(&all[0], NUNI_SQL_EXECUTE, 0, add, nuni_no_text());
    int64_t inner = sql(NUNI_SQL_BEGIN, outer, "");
    expect(inner > 0 && inner != outer && sql(NUNI_SQL_EXECUTE, inner, add) == 1 && number(inner, count) == before + 2, "one in another");
    expect(sql(NUNI_SQL_ROLLBACK, inner, "") == 0 && number(outer, count) == before + 1, "only the inner one is undone");
    wrong("one that has ended", sql(NUNI_SQL_EXECUTE, inner, add));
    expect(sql(NUNI_SQL_ROLLBACK, inner, "") == 0, "its end again");
    expect(all[0].waits == NUNI_WORKS, "a write in another's transaction");
    expect(sql(NUNI_SQL_COMMIT, outer, "") == 0, "commit");
    expect(answer(&all[0]) == 1, "the write after it");
    done(&all[0]);
    expect(number(0, count) == before + 2, "what is kept");

    /* It is found at the end that a rule is broken: nothing is kept, and the next one begins well. */
    outer = sql(NUNI_SQL_BEGIN, 0, "");
    expect(sql(NUNI_SQL_EXECUTE, outer, add) == 1 && sql(NUNI_SQL_EXECUTE, outer, "insert into u values (77)") == 1, "a rule for the end");
    wrong("a rule at the end", sql(NUNI_SQL_COMMIT, outer, ""));
    expect(number(0, count) == before + 2, "a part is kept");
    outer = sql(NUNI_SQL_BEGIN, 0, "");
    expect(outer > 0 && sql(NUNI_SQL_EXECUTE, outer, add) == 1 && sql(NUNI_SQL_ROLLBACK, outer, "") == 0, "undone");
    expect(number(0, count) == before + 2, "it is not undone");
    printf("transactions\n");
}

static void streams(void) {
    int64_t before = number(0, "select count(*) from n");
    expect(sql(NUNI_SQL_EXECUTE, 0, "insert into n with recursive c(x) as (select 1000 union all select x + 1 from c where x < 2999) select x from c") == 2000, "many rows");
    int64_t s = sql(NUNI_SQL_STREAM, 0, "select n from n order by n");
    expect(s > 0, "a stream");
    int64_t seen = 0, last = -1, pulls = 0;
    for (int more = 1; more; pulls++) {
        int64_t code = sql(NUNI_SQL_PULL, s, "");
        expect(code >= 0, "a pull");
        int64_t rows = nuni_sql_count(f.text, 0);
        for (int64_t i = 1; i <= rows; i++, seen++) {
            int64_t n = nuni_sql_int(f.text, i);
            expect(n > last, "a row twice, or in another order");
            last = n;
        }
        more = code == 0 && rows > 0;
        /* What is written meanwhile is not in it. */
        if (pulls == 0) expect(sql(NUNI_SQL_EXECUTE, 0, "insert into n values (5000)") == 1, "a write beside a stream");
    }
    expect(seen == before + 2000 && pulls > 3, "all rows, a part at a time");
    expect(sql(NUNI_SQL_END, s, "") >= 0, "its end");
    wrong("a stream that writes", sql(NUNI_SQL_STREAM, 0, "delete from n"));
    int64_t open[NUNI_SQL_STREAMS];
    for (int i = 0; i < NUNI_SQL_STREAMS; i++) expect((open[i] = sql(NUNI_SQL_STREAM, 0, "select 1")) > 0, "one more");
    wrong("one too many", sql(NUNI_SQL_STREAM, 0, "select 1"));
    for (int i = 0; i < NUNI_SQL_STREAMS; i++) sql(NUNI_SQL_END, open[i], "");
    printf("streams\n");
}

static void nuni_program(void) {
    nuni_host.now = &f;
    f.text = nuni_no_text();
    for (int i = 0; i < MANY; i++) all[i].text = nuni_no_text();
    expect(nuni_loop_make(&nuni_host.epoll, &nuni_host.event), "event loop");
    char dir[] = "/tmp/nuni-sqlite-XXXXXX", path[64], left[80];
    expect(mkdtemp(dir) != NULL, "a directory");
    snprintf(path, sizeof path, "%s/test.db", dir);

    db = sql(NUNI_SQL_OPEN, 0, path);
    expect(db > 0, "open");
    values();
    mistakes();
    writers();
    transactions();
    streams();
    int64_t kept = number(0, "select count(*) from n"), old = db;
    /* It is closed in the middle of a transaction and with an open stream: neither is kept. */
    int64_t open = sql(NUNI_SQL_BEGIN, 0, "");
    expect(sql(NUNI_SQL_EXECUTE, open, "delete from n") == kept && sql(NUNI_SQL_STREAM, 0, "select n from n") > 0, "at the end");
    expect(sql(NUNI_SQL_CLOSE, 0, "") == 0, "close");
    wrong("closed", sql(NUNI_SQL_QUERY, 0, "select 1"));
    db = sql(NUNI_SQL_OPEN, 0, path);
    expect(db > 0 && db != old && number(0, "select count(*) from n") == kept, "what was kept is not there");
    expect(sql(NUNI_SQL_CLOSE, 0, "") == 0, "close again");
    static const char *const ends[] = {"", "-wal", "-shm"};
    for (int i = 0; i < 3; i++) snprintf(left, sizeof left, "%s%s", path, ends[i]), unlink(left);
    expect(!rmdir(dir), "it leaves a file");

    db = sql(NUNI_SQL_OPEN, 0, "/no/such/place");
    wrong("no such place", db);
    db = sql(NUNI_SQL_OPEN, 0, "");
    expect(db > 0 && sql(NUNI_SQL_SCRIPT, 0, "create table m (a)") == 0 && sql(NUNI_SQL_EXECUTE, 0, "insert into m values (5)") == 1, "in memory");
    printf("%ld in memory\n", (long)number(0, "select a from m"));
    wrong("a stream in memory", sql(NUNI_SQL_STREAM, 0, "select a from m"));
    expect(sql(NUNI_SQL_CLOSE, 0, "") == 0, "close the last");
    done(&f);
    printf("%zu left\n", nuni_live_objects());
    nuni_loop_end();
    close(nuni_host.event);
}
