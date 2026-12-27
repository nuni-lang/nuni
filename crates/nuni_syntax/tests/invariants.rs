//! I1 (tokens tile the input), I2 (printing reproduces the input), I3 (the CST is well
//! formed) and I5 (bounded nesting) over the fixtures and seeded generated inputs.

use std::path::Path;

use nuni_base::{DiagKind, FileId};
use nuni_syntax::{SourceText, SyntaxTree, lex, parse};

use nuni_base::on_big_stack;
use nuni_base::rng::SplitMix64 as Rng;

fn check(bytes: &[u8]) -> SyntaxTree {
    let src = SourceText::new(bytes.to_vec()).expect("small input");
    let lexed = lex(&src, FileId(0));
    lexed
        .tokens
        .verify(src.len())
        .unwrap_or_else(|e| panic!("I1 on {:?}: {e}", String::from_utf8_lossy(bytes)));
    // The lexer's incremental columns equal `LineIndex`'s, which scans from the line start.
    let index = nuni_base::LineIndex::new(src.bytes(), &lexed.tokens.cr_ranges);
    for (k, &t) in lexed.tokens.sig.iter().enumerate() {
        let at = lexed.tokens.start[t as usize];
        let want = index.position(src.bytes(), at).col;
        let got = lexed.tokens.sig_col[k] & nuni_syntax::COL_MASK;
        assert_eq!(
            got,
            want,
            "column of the token at byte {at} in {:?}",
            String::from_utf8_lossy(bytes)
        );
    }
    let (tree, _) = parse(lexed, FileId(0), nuni_syntax::ParseOptions::default());
    tree.verify().unwrap_or_else(|e| panic!("I3 on {:?}: {e}", String::from_utf8_lossy(bytes)));
    assert_eq!(tree.print(src.bytes()), bytes, "I2");
    tree
}

fn fixture_sources() -> Vec<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/run");
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "nuni") {
                out.push(std::fs::read(&p).unwrap());
            }
        }
    }
    out.sort();
    assert!(out.len() > 15);
    out
}

#[test]
fn fixtures_round_trip() {
    on_big_stack(|| {
        for f in fixture_sources() {
            check(&f);
        }
    });
}

#[test]
fn seeded_inputs_round_trip() {
    on_big_stack(|| {
        let fixtures = fixture_sources();
        let alphabet: &[u8] = b" \n\r\t=:->\\(){}[],._'\"xyzABC019+-*{-|-}--\0\xff\xc3\xa9";
        let mut r = Rng::new(1);
        // Uniform random bytes (every byte value, control bytes and broken UTF-8 included).
        for _ in 0..1000 {
            let n = r.below(120);
            let bytes: Vec<u8> = (0..n).map(|_| r.next_u64() as u8).collect();
            check(&bytes);
        }
        // Bytes from an alphabet of nuni's, which reach deeper into the grammar.
        for _ in 0..500 {
            let n = r.below(80);
            let bytes: Vec<u8> = (0..n).map(|_| alphabet[r.below(alphabet.len())]).collect();
            check(&bytes);
        }
        // Token splicing: cut, duplicate and insert tokens of real files.
        for _ in 0..1000 {
            let base = &fixtures[r.below(fixtures.len())];
            let src = SourceText::new(base.clone()).unwrap();
            let toks = lex(&src, FileId(0)).tokens;
            let pieces: Vec<&[u8]> =
                toks.start.windows(2).map(|w| &base[w[0] as usize..w[1] as usize]).collect();
            let mut out: Vec<&[u8]> = pieces.clone();
            for _ in 0..1 + r.below(4) {
                match r.below(3) {
                    0 if !out.is_empty() => {
                        let i = r.below(out.len());
                        out.remove(i);
                    }
                    1 if !out.is_empty() => {
                        let i = r.below(out.len());
                        out.insert(i, out[i]);
                    }
                    // An empty base (the empty-module fixture) has no pieces to insert.
                    _ if !pieces.is_empty() => {
                        let i = r.below(out.len() + 1);
                        out.insert(i, pieces[r.below(pieces.len())]);
                    }
                    _ => {}
                }
            }
            check(&out.concat());
        }
    });
}

#[test]
fn deep_nesting_hits_the_limit_without_crashing() {
    on_big_stack(|| {
        let n = 100_000;
        let parens = format!("x =\n    {}1{}\n", "(".repeat(n), ")".repeat(n));
        let lambdas = format!("x =\n    {}1\n", "\\a -> ".repeat(n));
        for (name, src) in [("parens", parens), ("lambdas", lambdas)] {
            let tree = check(src.as_bytes());
            assert!(
                tree.diagnostics.iter().any(|d| d.kind == DiagKind::Limit),
                "{name}: no Limit diagnostic"
            );
        }
        // Nested comments are lexed iteratively: no nesting limit, no diagnostics.
        let comments = format!("{}{}\nx = 1\n", "{-".repeat(n), "-}".repeat(n));
        let tree = check(comments.as_bytes());
        assert!(tree.diagnostics.is_empty(), "nested comments: {:?}", tree.diagnostics);
    });
}

#[test]
fn tabs_are_errors_in_whitespace_and_block_comments_only() {
    use nuni_base::codes;
    let tab_errors = |src: &str| {
        check(src.as_bytes()).diagnostics.iter().filter(|d| d.code == codes::TAB).count()
    };
    assert_eq!(tab_errors("x =\n\t1\n"), 1);
    assert_eq!(tab_errors("{- a\tb -}\nx = 1\n"), 1);
    assert_eq!(tab_errors("{-| a\t\tb\tc -}\nx = 1\n"), 2, "each run of tabs once");
    assert_eq!(tab_errors("-- a\tb\nx = 1\n"), 0);
    assert_eq!(tab_errors("x = \"a\tb\"\n"), 0);
}

#[test]
fn the_first_declaration_must_start_at_column_1() {
    // regress: 83c4944
    use nuni_base::codes;
    for src in [" x = 1\n", " module Main exposing (..)\n\nx = 1\n"] {
        let tree = check(src.as_bytes());
        assert!(tree.diagnostics.iter().any(|d| d.code == codes::DECLARATION_INDENTED), "{src:?}");
    }
    assert!(check(b"x = 1\n").diagnostics.is_empty());
}

#[test]
fn a_carriage_return_counts_inside_single_line_strings_only() {
    // `\r` in whitespace adds no column; in a single-line string or a comment it adds one.
    let src = SourceText::new(b"x = \"a\rb\" y\n".to_vec()).unwrap();
    let lexed = lex(&src, FileId(0));
    let y = lexed
        .tokens
        .sig
        .iter()
        .position(|&t| {
            &src.bytes()[lexed.tokens.range(t).0 as usize..lexed.tokens.range(t).1 as usize] == b"y"
        })
        .unwrap();
    // Columns: x=1, ' '=2, '='=3, ' '=4, '"'=5, a=6, \r=7, b=8, '"'=9, ' '=10, y=11.
    assert_eq!(lexed.tokens.sig_col[y] & nuni_syntax::COL_MASK, 11);
    let ws = SourceText::new(b"x =\r y\n".to_vec()).unwrap();
    let lexed = lex(&ws, FileId(0));
    assert_eq!(*lexed.tokens.sig_col.last().unwrap() & nuni_syntax::COL_MASK, 5);
}

#[test]
fn a_module_needs_a_declaration() {
    for src in ["module Main exposing (..)\n", "module Main exposing (..)\n\n-- nothing\n", ""] {
        let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
        let (tree, _) =
            parse(lex(&text, FileId(0)), FileId(0), nuni_syntax::ParseOptions::default());
        assert!(
            tree.diagnostics.iter().any(|d| d.code == nuni_base::codes::PARSE_ERROR),
            "{src:?}"
        );
    }
}

/// `sig_col`'s position bit: set when a token starts exactly where the previous significant token
/// ended in (row, column) coordinates; a bare `\r` adds no column.
#[test]
fn the_position_bit_follows_positions() {
    let bit = |src: &str, nth: usize| {
        let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
        lex(&text, FileId(0)).tokens.sig_col[nth] & nuni_syntax::POS_ADJACENT != 0
    };
    assert!(bit("x-1", 1), "touching tokens");
    assert!(bit("x\r-1", 1), "a bare \\r adds no column");
    assert!(!bit("x -1", 1), "a space separates");
    assert!(!bit("x{- -}-1", 1), "a comment separates");
    assert!(!bit("x\n-1", 1), "a newline separates");
    assert!(!bit("x", 0), "the first token has no predecessor");
    // After a multi-line string, positions continue from its last line.
    assert!(bit("\"\"\"a\nb\"\"\"x", 1));
}

/// Fields and operators carry names; qualified names split at the last dot.
#[test]
fn name_syms_cover_fields_and_operators() {
    let text = SourceText::new(b"a.b |> List.map .c".to_vec()).unwrap();
    let lexed = lex(&text, FileId(0));
    let names: Vec<(Option<String>, String)> = lexed
        .name_syms
        .syms
        .iter()
        .map(|&(q, n)| {
            let r = |s: u32| lexed.names.resolve(nuni_base::LocalSym::from_u32(s)).to_owned();
            ((q != nuni_syntax::NO_QUALIFIER).then(|| r(q)), r(n))
        })
        .collect();
    let want = [(None, "a"), (None, "b"), (None, "|>"), (Some("List"), "map"), (None, "c")];
    assert_eq!(names, want.map(|(q, n)| (q.map(str::to_owned), n.to_owned())));
}

/// Each lexical rule, by the diagnostic the lexer alone gives (no parser involved). Expected codes
/// come from the lexical rules.
#[test]
fn lexical_errors_by_rule() {
    use nuni_base::codes::*;
    let cases: &[(&str, Option<nuni_base::DiagCode>)] = &[
        ("x = 0xFFFFFFFFFFFFFFFF", None),
        ("x = 0x0000FFFFFFFFFFFFFFFF", None),
        ("x = 0x10000000000000000", Some(BAD_NUMBER)),
        ("x = 9223372036854775807", None),
        ("x = 9223372036854775808", Some(BAD_NUMBER)),
        ("x = -9223372036854775808", None),
        ("x = -9223372036854775809", Some(BAD_NUMBER)),
        ("x = 99999999999999999999", Some(BAD_NUMBER)),
        ("x = 1e308", None),
        ("x = 1.0e309", Some(BAD_NUMBER)),
        ("x = \"\\u{D7FF}\"", None),
        ("x = \"\\u{D800}\"", Some(BAD_ESCAPE)),
        ("x = '\\u{110000}'", Some(BAD_ESCAPE)),
        ("x = \"a\\\nb\"", Some(BAD_ESCAPE)),
        ("x = §", Some(INVALID_CHARACTER)),
        ("x = Foo. 1", Some(BAD_NAME)),
        ("x = Foo.Bar.baz", None),
        ("x = Foo.if", None),
        ("x = _a", Some(BAD_NAME)),
        ("x = _", None),
        ("x = 1.", Some(BAD_NUMBER)),
        ("x = 1.5", None),
        ("x = 01", Some(BAD_NUMBER)),
        ("x = 0e5", Some(BAD_NUMBER)),
        ("x = 1e5", None),
        ("x = 1e", Some(BAD_NUMBER)),
        ("x = 1x", Some(BAD_NUMBER)),
        ("x = 0x", Some(BAD_NUMBER)),
        ("x = 0x1F", None),
        ("x = \"a\nb\"", Some(UNTERMINATED_LITERAL)),
        ("x = \"\"\"a\nb\"\"\"", None),
        ("x = \"\\q\"", Some(BAD_ESCAPE)),
        ("x = \"\\u{FF}\"", Some(BAD_ESCAPE)),
        ("x = \"\\u{1F600}\"", None),
        ("x = ''", Some(BAD_CHAR)),
        ("x = 'ab'", Some(BAD_CHAR)),
        ("x = '\\n'", None),
    ];
    for (src, want) in cases {
        let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
        let got = lex(&text, FileId(0)).diagnostics.first().map(|d| d.code);
        assert_eq!(got, *want, "{src:?}");
    }
    assert!(!nuni_syntax::TokenKind::DocComment.is_trivia(), "doc comments are significant");
}

/// One token per kind of input, by kind (the parser's significant view).
#[test]
fn token_classes() {
    use nuni_syntax::TokenKind::*;
    let kinds = |src: &str| {
        let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
        lex(&text, FileId(0)).tokens.sig_kind
    };
    // Operator characters are one token each; the parser groups them (`x=-1` is `x`, `=`, `-1`
    // at a declaration, while `|.` stays one operator at an operator site).
    assert_eq!(kinds("x=-1"), [LowerName, Equals, Minus, Int]);
    assert_eq!(kinds("a |. b"), [LowerName, Bar, Dot, LowerName]);
    assert_eq!(kinds("\\y->-y"), [Backslash, LowerName, Minus, Gt, Minus, LowerName]);
    assert_eq!(kinds("g=.name"), [LowerName, Equals, Dot, LowerName]);
    assert_eq!(
        kinds("+/*<>:&^?%!"),
        [Plus, Slash, Star, Lt, Gt, Colon, Amp, Caret, Question, Percent, Bang]
    );
    // `--` inside a run: a comment after punctuation, an operator character otherwise.
    assert_eq!(kinds("x =-- note"), [LowerName, Equals]);
    assert_eq!(kinds("(..-- c\n )"), [LParen, Dot, Dot, RParen]);
    assert_eq!(kinds("x = 1 ::-- c"), [LowerName, Equals, Int, Colon, Colon]);
    assert_eq!(kinds("0xFFFFFFFFFFFFFFFF"), [Int]);
    assert_eq!(kinds("a +-- b"), [LowerName, Plus, Minus, Minus, LowerName]);
    assert_eq!(kinds("a -- b"), [LowerName]);
    assert_eq!(
        kinds("( ) [ ] { } , \\ _"),
        [LParen, RParen, LBracket, RBracket, LBrace, RBrace, Comma, Backslash, Underscore]
    );
    // Neither is a word of nuni.
    assert_eq!(kinds("port [glsl| a"), [LowerName, LBracket, LowerName, Bar, LowerName]);
    assert_eq!(kinds("{-| d -} x"), [DocComment, LowerName]);
    assert_eq!(kinds("A.B.c D.E"), [QualLower, QualUpper]);
    assert_eq!(kinds("§"), [Invalid]);
    assert_eq!(kinds("1 1.5 \"s\" \"\"\"m\"\"\" 'c'"), [Int, Float, String, MultiString, Char]);
}

/// An operator run's first token carries the whole run's name; punctuation runs carry none.
#[test]
fn operator_runs_are_named_on_their_first_character() {
    let text = SourceText::new(b"a <|. b = c -> d\ne = 1 ::-- c\n".to_vec()).unwrap();
    let lexed = lex(&text, FileId(0));
    let ops: Vec<String> = lexed
        .name_syms
        .tokens
        .iter()
        .zip(&lexed.name_syms.syms)
        .filter(|(t, _)| lexed.tokens.kind[**t as usize].is_op_char())
        .map(|(_, &(_, n))| lexed.names.resolve(nuni_base::LocalSym::from_u32(n)).to_owned())
        .collect();
    // `::--` is the uncut run, though `--` starts a comment here.
    assert_eq!(ops, ["<|.", "::--"]);
}

/// Strings step over whole characters by the start byte's width, even when a byte inside the step
/// is `"`, `\` or a newline. Expected tokens are worked by hand: `\xE0` is 3 wide, `\xF0` 4 wide.
#[test]
fn strings_step_over_whole_characters() {
    // regress: aa48e73
    use nuni_base::codes::UNTERMINATED_LITERAL;
    use nuni_syntax::TokenKind::*;
    let tokens = |src: &[u8]| {
        let text = SourceText::new(src.to_vec()).unwrap();
        let l = lex(&text, FileId(0));
        let t = &l.tokens;
        let sig: Vec<(nuni_syntax::TokenKind, u32, u32)> =
            t.sig.iter().map(|&i| (t.kind[i as usize], t.range(i).0, t.range(i).1)).collect();
        // These inputs are malformed UTF-8 on purpose; `NOT_UTF8` has its own test.
        let codes =
            l.diagnostics.iter().map(|d| d.code).filter(|&c| c != nuni_base::codes::NOT_UTF8);
        (sig, codes.collect::<Vec<_>>())
    };
    // `"\xE0" ++ "a"`: the 3-wide step from \xE0 swallows `" +`, so the string closes at the
    // second literal's opening quote; `a` is then a name and `"` an unterminated string.
    let (sig, diags) = tokens(b"x = \"\xE0\" ++ \"a\"\ny = 1\n");
    assert_eq!(sig[..4], [(LowerName, 0, 1), (Equals, 2, 3), (String, 4, 12), (LowerName, 12, 13)]);
    assert_eq!(diags, [UNTERMINATED_LITERAL]);
    // A step over `\`: no escape is seen.
    // Bytes: `"` at 4, \xE0 steps over 5..=7 (`\xE0 \\ q`), the closing `"` is at 8.
    let (sig, diags) = tokens(b"x = \"\xE0\\q\"");
    assert_eq!(sig[2], (String, 4, 9));
    assert!(diags.is_empty(), "{diags:?}");
    // A step over a newline keeps a single-line string open across it.
    let (sig, _) = tokens(b"x = \"\xE0\nb\"");
    assert_eq!(sig[2], (String, 4, 9));
    // In a `"""` string, a 4-wide step swallows the closing quotes.
    let (sig, diags) = tokens(b"x = \"\"\"\xF0\"\"\"\n");
    assert_eq!(sig[2], (MultiString, 4, 12));
    assert_eq!(diags, [UNTERMINATED_LITERAL]);
}

/// The tree's depth in nodes, the root included, by the walk's nesting (independent of the
/// parser's own measure).
fn depth(t: &SyntaxTree) -> usize {
    let (mut open, mut deepest) = (0usize, 0);
    for event in t.walk() {
        match event {
            nuni_syntax::Event::Enter(_) => {
                open += 1;
                deepest = deepest.max(open);
            }
            nuni_syntax::Event::Exit(_) => open -= 1,
            nuni_syntax::Event::Token(_) => {}
        }
    }
    deepest
}

#[test]
fn the_tree_is_never_deeper_than_the_limit_and_the_limit_is_tight() {
    // I5: a tree without `Limit` is at most `MAX_DEPTH` deep, whatever nests (wrapper nodes
    // such as `ECall`, `ENegate`, `EAccess` included); and the limit fires only near
    // `MAX_DEPTH`, not early: the deepest unlimited instance of each shape is at least
    // `MAX_DEPTH - 8` deep.
    on_big_stack(|| {
        let max = nuni_syntax::MAX_DEPTH as usize;
        type Form = (&'static str, fn(usize) -> String);
        let forms: [Form; 12] = [
            ("parens", |n| format!("x =\n    {}1{}\n", "(".repeat(n), ")".repeat(n))),
            ("lists", |n| format!("x =\n    {}1{}\n", "[".repeat(n), "]".repeat(n))),
            ("records", |n| format!("x =\n    {}1{}\n", "{ a = ".repeat(n), " }".repeat(n))),
            ("lambdas", |n| format!("x =\n    {}1\n", "\\a -> ".repeat(n))),
            ("patterns", |n| format!("f {}a{} =\n    1\n", "(".repeat(n), ")".repeat(n))),
            ("types", |n| format!("x : {}Int{}\nx =\n    1\n", "(".repeat(n), ")".repeat(n))),
            ("calls", |n| format!("x =\n    {}1{}\n", "f (".repeat(n), ")".repeat(n))),
            ("mixed", |n| format!("x =\n    {}1{}\n", "1 + f -(".repeat(n), ").a".repeat(n))),
            ("accesses", |n| format!("x =\n    r{}\n", ".a".repeat(n))),
            ("constructor patterns", |n| {
                format!("f {}a{} =\n    1\n", "(A ".repeat(n), ")".repeat(n))
            }),
            ("type applications", |n| {
                format!("x : {}Int{}\nx =\n    1\n", "(M ".repeat(n), ")".repeat(n))
            }),
            ("cons patterns", |n| format!("f {}a{} =\n    1\n", "(a :: ".repeat(n), ")".repeat(n))),
        ];
        for (name, form) in forms {
            let limited = |n: usize| {
                let t = check(form(n).as_bytes());
                let deep = depth(&t);
                let lim = t.diagnostics.iter().any(|d| d.kind == DiagKind::Limit);
                assert!(lim || deep <= max, "{name} x{n}: {deep} deep without Limit");
                (lim, deep)
            };
            // The largest unlimited size, by bisection (depth grows with n).
            let (mut lo, mut hi) = (1, 4 * max);
            assert!(!limited(lo).0 && limited(hi).0, "{name}: no limit at {hi}");
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if limited(mid).0 { hi = mid } else { lo = mid }
            }
            let (_, deep) = limited(lo);
            assert!(deep + 8 >= max, "{name}: the limit fires early, at {hi} ({deep} deep before)");
        }
    });
}

#[test]
fn the_adversarial_shapes_parse_without_diagnostics() {
    // S5 at the plan's sizes: no `Limit` (I5) and no syntax error, since each is valid.
    on_big_stack(|| {
        let shapes = [
            ("nesting 500 deep", format!("x =\n    {}1{}\n", "(".repeat(500), ")".repeat(500))),
            (
                "a 100,000-term operator chain",
                format!("x =\n    1{}\n", "\n        + 1".repeat(100_000)),
            ),
            (
                "1,000 `else if` branches",
                format!(
                    "f n =\n    if n == 0 then\n        0\n{}\n    else\n        1\n",
                    (1..1000)
                        .map(|i| format!("\n    else if n == {i} then\n        {i}\n"))
                        .collect::<String>()
                ),
            ),
            (
                "a 5,000-field record",
                format!(
                    "r =\n    {{ f0 = 0\n{}    }}\n",
                    (1..5000).map(|i| format!("    , f{i} = {i}\n")).collect::<String>()
                ),
            ),
            (
                "a 20,000-branch case",
                format!(
                    "f n =\n    case n of\n{}        _ ->\n            0\n",
                    (0..20_000)
                        .map(|i| format!("        {i} ->\n            {i}\n\n"))
                        .collect::<String>()
                ),
            ),
        ];
        for (name, src) in shapes {
            let tree = check(src.as_bytes());
            assert!(
                tree.diagnostics.is_empty(),
                "{name}: {:?}",
                &tree.diagnostics[..tree.diagnostics.len().min(3)]
            );
        }
    });
}

#[test]
fn a_file_that_is_not_utf8_gets_one_diagnostic_and_bad_bytes_stand_alone() {
    // regress: ea1d415
    use nuni_base::codes;
    let not_utf8 = |src: &[u8]| {
        let t = check(src);
        t.diagnostics
            .iter()
            .filter(|d| d.code == codes::NOT_UTF8)
            .map(|d| d.primary.start)
            .collect::<Vec<_>>()
    };
    // Anywhere in the file: a string, a comment, code; one diagnostic, at the first bad byte.
    assert_eq!(not_utf8(b"x = \"\xff\xfe\"\n"), [5]);
    assert_eq!(not_utf8(b"-- \xff\nx = 1\n"), [3]);
    assert_eq!(not_utf8(b"x = 1\ny = \"\xc3\" ++ \xc3(\n"), [11]);
    assert!(not_utf8("x = \"é\"\n".as_bytes()).is_empty());
    // A malformed lead byte is one invalid byte: the `(` after it is its own token.
    let text = SourceText::new(b"x = \xc3(1)\n".to_vec()).unwrap();
    let toks = lex(&text, FileId(0)).tokens;
    let kinds: Vec<_> = toks.sig.iter().map(|&t| toks.kind[t as usize]).collect();
    assert_eq!(
        kinds[2..4],
        [nuni_syntax::TokenKind::Invalid, nuni_syntax::TokenKind::LParen],
        "{kinds:?}"
    );
}

#[test]
fn the_name_cursor_finds_what_the_search_finds_from_any_start() {
    let src = b"module M exposing (..)\n\nimport A.B as C\n\n\nf x y =\n    C.g (x + y) [ a, b, c ] { r | s = t }\n";
    let text = SourceText::new(src.to_vec()).unwrap();
    let lexed = lex(&text, FileId(0));
    let n = lexed.name_syms.clone();
    let tokens = lexed.tokens.kind.len() as u32;
    assert!(n.tokens.len() > 10);
    for start in 0..=n.tokens.len() + 2 {
        for t in 0..tokens {
            let mut at = start;
            assert_eq!(n.get_near(t, &mut at), n.get(t), "token {t} from cursor {start}");
            if n.get(t).is_some() {
                assert_eq!(n.tokens[at], t, "the cursor lands on the token");
            }
        }
    }
}
