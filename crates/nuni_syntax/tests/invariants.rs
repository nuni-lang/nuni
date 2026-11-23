//! I1 (tokens tile the input), I2 (printing reproduces the input), I3 (the CST is well
//! formed) and I5 (bounded nesting) over the fixtures and seeded generated inputs.

use std::path::Path;

use nuni_base::{DiagKind, FileId};
use nuni_syntax::{SourceText, SyntaxTree, lex, parse};

fn on_big_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, f).unwrap().join().unwrap()
    })
}

fn check(bytes: &[u8]) -> SyntaxTree {
    let src = SourceText::new(bytes.to_vec()).expect("small input");
    let lexed = lex(&src, FileId(0));
    lexed
        .tokens
        .verify(src.len())
        .unwrap_or_else(|e| panic!("I1 on {:?}: {e}", String::from_utf8_lossy(bytes)));
    let (tree, _) = parse(lexed, FileId(0));
    tree.verify().unwrap_or_else(|e| panic!("I3 on {:?}: {e}", String::from_utf8_lossy(bytes)));
    assert_eq!(tree.print(src.bytes()), bytes, "I2");
    tree
}

fn fixture_sources() -> Vec<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity-fixtures");
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "elm") {
                out.push(std::fs::read(&p).unwrap());
            }
        }
    }
    out.sort();
    assert!(out.len() > 15);
    out
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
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
        let mut r = Rng(1);
        for _ in 0..1000 {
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
                    _ => {
                        let i = r.below(out.len() + 1);
                        out.insert(i, pieces[r.below(pieces.len())]);
                    }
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
