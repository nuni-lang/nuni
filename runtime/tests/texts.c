/* Texts against the plainest way to do the same, character by character. They are of few characters, of one to
 * four bytes, so that what is looked for is there; and each is flat or a view of another one. */
static void expect(int ok, const char *what) {
    if (!ok) nuni_internal(what);
}

static uint64_t seed = 5;
static uint32_t rnd(uint32_t n) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return (uint32_t)(seed >> 33) % n;
}

/* What a text is made of: its characters, and where each begins in the bytes. */
enum { MOST = 150 };
typedef struct {
    int32_t c[MOST];
    int at[MOST + 1], n;
    char b[4 * MOST];
} plain;

static void end(plain *p) {
    int used = 0;
    for (int i = 0; i < p->n; i++) {
        p->at[i] = used;
        used += (int)nuni_utf8_encode(p->c[i], p->b + used);
    }
    p->at[p->n] = used;
}

static plain any(int most) {
    static const int32_t few[] = {'a', 'b', 'a', ' ', '\n', '\r', ',', 0xE9, 0x2003, 0x20AC, 0x1F34B};
    plain p = {.n = (int)rnd((uint32_t)most + 1)};
    int kinds = 1 + (int)rnd(11);
    for (int i = 0; i < p.n; i++) p.c[i] = few[rnd((uint32_t)kinds)];
    end(&p);
    return p;
}

static plain part(const plain *p, int from, int to) {
    plain q = {.n = to > from ? to - from : 0};
    memcpy(q.c, p->c + from, (size_t)q.n * sizeof *q.c);
    end(&q);
    return q;
}

static nuni_w text(const plain *p) {
    int n = p->at[p->n];
    if (rnd(2)) return nuni_str_of(p->b, n);
    /* In the middle of a longer one, at any place in a word. */
    char *to;
    int before = (int)rnd(20);
    nuni_w whole = nuni_str_new(before + n + 7, &to);
    memset(to, 'a', (size_t)(before + n + 7));
    memcpy(to + before, p->b, (size_t)n);
    nuni_w view = nuni_str_piece(whole, before, before + n);
    nuni_drop(whole);
    return view;
}

static int is(nuni_w s, const plain *p) {
    return nuni_str_len(s) == p->at[p->n] && memcmp(nuni_str_bytes(s), p->b, (size_t)p->at[p->n]) == 0;
}

static void gives(nuni_w s, const plain *p, const char *what) {
    expect(is(s, p), what);
    nuni_drop(s);
}

/* The next of a list of texts has to be this. */
static void next(nuni_list *l, const plain *p, const char *what) {
    expect(!nuni_list_empty(*l) && is(nuni_list_item(l->block, l->at, 0, 1), p), what);
    *l = nuni_list_rest(*l);
}

static int there(const plain *p, int at, const plain *what) {
    return at + what->n <= p->n && memcmp(p->c + at, what->c, (size_t)what->n * sizeof *p->c) == 0;
}

static int space(int32_t c) { return c == ' ' || c == '\n' || c == '\r' || c == 0x2003; }

static int clamped(int i, int n) { return i < 0 ? (i + n < 0 ? 0 : i + n) : i > n ? n : i; }

static void one(void) {
    plain p = any(rnd(4) ? 12 : MOST), q = any(3);
    nuni_w s = text(&p), t = text(&q);
    expect(nuni_str_char_count(s) == p.n, "length");

    /* Where another one is in it. */
    int found = 0;
    nuni_list at = nuni_str_indexes(t, s), rest = at;
    for (int i = 0; q.n && i + q.n <= p.n;) {
        if (!there(&p, i, &q)) { i++; continue; }
        expect(!nuni_list_empty(rest) && (int)nuni_list_item(rest.block, rest.at, 0, 1) == i, "indexes");
        rest = nuni_list_rest(rest);
        found = 1;
        i += q.n;
    }
    expect(nuni_list_empty(rest), "too many indexes");
    nuni_drop(at.block);
    expect(nuni_str_contains(t, s) == (found || q.n == 0), "contains");
    expect(nuni_str_starts_with(t, s) == there(&p, 0, &q), "startsWith");
    expect(nuni_str_ends_with(t, s) == (q.n <= p.n && there(&p, p.n - q.n, &q)), "endsWith");

    /* In parts, and together again. */
    nuni_list parts = rest = nuni_str_split(t, s);
    int from = 0;
    for (int i = 0; i < p.n && q.n;) {
        if (!there(&p, i, &q)) { i++; continue; }
        plain piece = part(&p, from, i);
        next(&rest, &piece, "split");
        from = i += q.n;
    }
    if (q.n) {
        plain piece = part(&p, from, p.n);
        next(&rest, &piece, "the last of split");
    } else {
        for (int i = 0; i < p.n; i++) {
            plain piece = part(&p, i, i + 1);
            next(&rest, &piece, "split into characters");
        }
    }
    expect(nuni_list_empty(rest), "too many parts");
    gives(nuni_str_join(t, parts), &p, "join");
    nuni_drop(parts.block);

    /* Its lines: what is after the last end is one only if there is something. */
    nuni_list lines = rest = nuni_str_lines(s);
    for (int i = from = 0; i <= p.n; i++) {
        if (i < p.n ? p.c[i] != '\n' : from == p.n) continue;
        plain line = part(&p, from, i < p.n && i > from && p.c[i - 1] == '\r' ? i - 1 : i);
        next(&rest, &line, "lines");
        from = i + 1;
    }
    expect(nuni_list_empty(rest), "too many lines");
    nuni_drop(lines.block);

    /* A piece of it, counted from either end. */
    int a = (int)rnd(20) - 10, b = (int)rnd(20) - 10;
    plain piece = part(&p, clamped(a, p.n), clamped(b, p.n));
    gives(nuni_str_slice(a, b, s), &piece, "slice");

    int left = 0, right = p.n;
    while (left < p.n && space(p.c[left])) left++;
    while (right > left && space(p.c[right - 1])) right--;
    piece = part(&p, left, right);
    gives(nuni_str_trim(s), &piece, "trim");
    piece = part(&p, left, p.n);
    gives(nuni_str_trim_left(s), &piece, "trimLeft");
    for (right = p.n; right > 0 && space(p.c[right - 1]);) right--;
    piece = part(&p, 0, right);
    gives(nuni_str_trim_right(s), &piece, "trimRight");

    /* Its words: from the end of the spaces to where the next begin. */
    int64_t byte = 0;
    for (int i = 0; i < p.n;) {
        while (i < p.n && space(p.c[i])) i++;
        expect((byte = nuni_str_skip_spaces(s, byte)) == p.at[i], "skipSpaces");
        while (i < p.n && !space(p.c[i])) i++;
        expect((byte = nuni_str_word_end(s, byte)) == p.at[i], "wordEnd");
    }

    /* Which is first, by its characters, and whether they are the same. */
    plain r = rnd(2) ? any(4) : p;
    if (r.n && rnd(2)) r.c[rnd((uint32_t)r.n)] = 'b', end(&r);
    nuni_w u = text(&r);
    int k = 0;
    while (k < p.n && k < r.n && p.c[k] == r.c[k]) k++;
    int order = k == p.n || k == r.n ? (p.n > r.n) - (p.n < r.n) : p.c[k] < r.c[k] ? -1 : 1;
    expect(nuni_str_compare(s, u) == order + 1, "compare");
    expect(nuni_str_eq(s, u) == (order == 0), "==");
    if (order == 0) expect(nuni_str_hash(s) == nuni_str_hash(u), "the hash of the same text");
    nuni_drop(u);

    int times = (int)rnd(6) - 1;
    plain many = {.n = 0};
    for (int i = 0; i < times; i++)
        for (int j = 0; j < q.n; j++) many.c[many.n++] = q.c[j];
    end(&many);
    gives(nuni_str_repeat(times, t), &many, "repeat");
    nuni_drop(s);
    nuni_drop(t);
}

static void nuni_program(void) {
    for (int i = 0; i < 100000; i++) one();
    printf("%zu left\n", nuni_live_objects());
}
