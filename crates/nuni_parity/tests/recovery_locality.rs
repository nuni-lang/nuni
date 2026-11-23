//! I9 for syntax (milestone 2, checkpoint 7): a local mutation inside one top-level
//! declaration's body leaves every other declaration's syntax diagnostics unchanged, modulo
//! shifted spans.
//!
//! 10,000 seeded mutants of corpus modules. A mutant deletes, duplicates or swaps a token after
//! the declaration's `=`, or inserts a token copied from elsewhere in the file. It is *local*
//! (architecture, I9 definition) when no changed token lands in column 1 (Elm's `Word16`
//! column) and the tokens outside the declaration re-lex byte-identical; other mutants are
//! discarded. A diagnostic at the first token after the declaration belongs to it: that is
//! where a construct the next item cuts off is reported, in Elm and in nuni. Needs the fetched
//! corpus, like `corpus_lex`.

use nuni_base::{DiagKind, FileId, Phase};
use nuni_parity::corpus::Corpus;
use nuni_syntax::{COL_MASK, ParseOptions, SourceText, SyntaxKind, SyntaxTree, TokenKind};

const MUTANTS: usize = 10_000;
const SEED: u64 = 0x1209_2026;

/// SplitMix64: a fixed, dependency-free sequence.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn parse(bytes: &[u8], opts: ParseOptions) -> SyntaxTree {
    let text = SourceText::new(bytes.to_vec()).expect("under 4 GiB");
    nuni_syntax::parse(nuni_syntax::lex(&text, FileId(0)), FileId(0), opts).0
}

/// A syntax diagnostic outside the mutated declaration, as `(code, kind, message, start, end)`
/// with spans after the declaration shifted back by `delta`.
type Diag = (u16, DiagKind, String, i64, i64);

fn outside(tree: &SyntaxTree, region: (u32, u32), delta: i64) -> Vec<Diag> {
    // A construct cut off by the next item is reported at that item's first token, as Elm
    // reports it: such a diagnostic belongs to the declaration before.
    let next = tree
        .tokens
        .sig
        .iter()
        .map(|&t| tree.tokens.start[t as usize])
        .find(|&s| s >= region.1)
        .or(tree.tokens.start.last().copied()); // or the end of the file
    let mut out: Vec<Diag> = tree
        .diagnostics
        .iter()
        .filter(|d| d.phase == Phase::Syntax)
        .filter_map(|d| {
            let (s, e) = (d.primary.start, d.primary.end);
            let shift = if Some(s) == next {
                return None;
            } else if s >= region.1 {
                delta
            } else if s < region.0 {
                0
            } else {
                return None; // inside the mutated declaration
            };
            Some((d.code.0, d.kind, d.message.clone(), i64::from(s) - shift, i64::from(e) - shift))
        })
        .collect();
    out.sort();
    out
}

/// The top-level items outside `region`, as `(kind, start, end, subtree size)`, with items
/// after it shifted back by `delta`: recovery must not swallow or split them. An item starts at
/// its first significant token (a node owns the trivia before it, which a mutation at the end
/// of the region can hand to the next item).
fn items_outside(
    tree: &SyntaxTree,
    region: (u32, u32),
    delta: i64,
) -> Vec<(SyntaxKind, i64, i64, u32)> {
    tree.children(tree.root())
        .into_iter()
        .filter_map(|c| {
            let n = tree.node(c);
            // `Eof` (only trivia) is keyed by its end.
            let first = tree.first_significant(c).unwrap_or(n.end_token);
            let (s, e) =
                (tree.tokens.start[first as usize], tree.tokens.start[n.end_token as usize]);
            let shift = if s >= region.1 {
                delta
            } else if e <= region.0 {
                0
            } else {
                return None;
            };
            Some((n.kind, i64::from(s) - shift, i64::from(e) - shift, n.subtree_size))
        })
        .collect()
}

/// The tokens of `tree` as `(kind, start, end)`.
fn token_list(tree: &SyntaxTree) -> Vec<(TokenKind, u32, u32)> {
    (0..tree.tokens.kind.len())
        .map(|i| {
            let (s, e) = tree.tokens.range(i as u32);
            (tree.tokens.kind[i], s, e)
        })
        .collect()
}

/// The Elm column of each significant token, by token index.
fn columns(tree: &SyntaxTree) -> std::collections::HashMap<u32, u16> {
    tree.tokens
        .sig
        .iter()
        .zip(&tree.tokens.sig_col)
        .map(|(&t, &c)| (t, (c & COL_MASK) as u16))
        .collect()
}

#[test]
fn syntax_recovery_is_local() {
    let Some(oracle) = nuni_parity::testing::oracle_or_skip(
        nuni_parity::oracle::default_cache_root().expect("a cache root"),
    ) else {
        return;
    };
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let corpus = Corpus { repo, cache: oracle.root.join("corpus"), oracle };
    let members = match corpus.members() {
        Ok(m) if !m.is_empty() && corpus.cache.join("src").exists() => m,
        _ => {
            assert!(!nuni_parity::oracle_required_env(), "NUNI_REQUIRE_ORACLE=1 but no corpus");
            eprintln!("SKIPPED: the corpus is not fetched");
            return;
        }
    };
    let mut modules = Vec::new();
    for m in &members {
        let name = std::fs::read_to_string(m.dir.join("elm.json"))
            .ok()
            .and_then(|t| nuni_elm_project::parse_elm_json(&t).ok())
            .and_then(|e| e.name)
            .unwrap_or_else(|| "app".to_owned());
        let opts = nuni_driver::parse_options(&name);
        for p in &m.modules {
            modules.push((m.dir.join(p), opts));
        }
    }

    let mut rng = Rng(SEED);
    let (mut kept, mut tried, mut erroneous) = (0usize, 0usize, 0usize);
    let mut problems = Vec::new();
    while kept < MUTANTS {
        tried += 1;
        assert!(tried < 50 * MUTANTS, "too many mutants discarded ({kept} kept of {tried})");
        let (path, opts) = &modules[rng.below(modules.len())];
        let src = std::fs::read(path).expect("a corpus module");
        let tree = parse(&src, *opts);
        let root = tree.root();
        // A top-level declaration with a body: the tokens after its own `=`.
        let decls: Vec<_> = tree
            .children(root)
            .into_iter()
            .filter(|&c| {
                matches!(
                    tree.node(c).kind,
                    SyntaxKind::ValueDecl | SyntaxKind::TypeAlias | SyntaxKind::CustomType
                )
            })
            .collect();
        if decls.is_empty() {
            continue;
        }
        let d = decls[rng.below(decls.len())];
        let node = *tree.node(d);
        let after_ann = tree
            .children(d)
            .into_iter()
            .find(|&c| tree.node(c).kind == SyntaxKind::Annotation)
            .map_or(node.first_token, |a| tree.node(a).end_token);
        let sig = &tree.tokens.sig;
        let Some(eq) = sig.iter().copied().find(|&t| {
            t >= after_ann
                && t < node.end_token
                && tree.tokens.kind[t as usize] == TokenKind::Equals
        }) else {
            continue;
        };
        let body: Vec<u32> =
            sig.iter().copied().filter(|&t| t > eq && t < node.end_token).collect();
        if body.is_empty() {
            continue;
        }
        let bytes = |t: u32| {
            let (s, e) = tree.tokens.range(t);
            &src[s as usize..e as usize]
        };
        let b = body[rng.below(body.len())];
        let (bs, be) = tree.tokens.range(b);
        let (bs, be) = (bs as usize, be as usize);
        let mut mutant = Vec::with_capacity(src.len() + 64);
        match rng.below(4) {
            0 => {
                mutant.extend_from_slice(&src[..bs]);
                mutant.extend_from_slice(&src[be..]);
            }
            1 => {
                mutant.extend_from_slice(&src[..be]);
                mutant.push(b' ');
                mutant.extend_from_slice(&src[bs..]);
            }
            2 => {
                let Some(&c) = body.iter().find(|&&t| t > b) else { continue };
                let (cs, ce) = tree.tokens.range(c);
                let (cs, ce) = (cs as usize, ce as usize);
                mutant.extend_from_slice(&src[..bs]);
                mutant.extend_from_slice(&src[cs..ce]);
                mutant.extend_from_slice(&src[be..cs]);
                mutant.extend_from_slice(&src[bs..be]);
                mutant.extend_from_slice(&src[ce..]);
            }
            _ => {
                let other = sig[rng.below(sig.len())];
                mutant.extend_from_slice(&src[..bs]);
                mutant.extend_from_slice(bytes(other));
                mutant.push(b' ');
                mutant.extend_from_slice(&src[bs..]);
            }
        }
        if mutant == src {
            continue;
        }

        // Local: the tokens outside the declaration re-lex identically, and no token after the
        // `=` lands in column 1.
        let delta = mutant.len() as i64 - src.len() as i64;
        let region = (
            tree.tokens.start[node.first_token as usize],
            tree.tokens.start[node.end_token as usize],
        );
        let mtree = parse(&mutant, *opts);
        let (orig, mtoks) = (token_list(&tree), token_list(&mtree));
        let pre = node.first_token as usize;
        let post = orig.len() - node.end_token as usize;
        if mtoks.len() < pre + post
            || orig[..pre] != mtoks[..pre]
            || mtoks[mtoks.len() - post..].iter().zip(&orig[orig.len() - post..]).any(|(m, o)| {
                (m.0, i64::from(m.1) - delta, i64::from(m.2) - delta)
                    != (o.0, i64::from(o.1), i64::from(o.2))
            })
        {
            continue;
        }
        let eq_end = tree.tokens.start[eq as usize + 1];
        let mend = mtoks.len() - post;
        let cols = columns(&mtree);
        let lands_at_1 = (pre..mend)
            .any(|i| mtoks[i].1 >= eq_end && cols.get(&(i as u32)).is_some_and(|&c| c == 1));
        if lands_at_1 {
            continue;
        }
        kept += 1;
        if let Err(e) = mtree.verify() {
            problems.push(format!("{}: mutant breaks I3: {e}", path.display()));
        }
        let mregion = (region.0, (i64::from(region.1) + delta) as u32);
        erroneous += usize::from(mtree.diagnostics.iter().any(|x| {
            x.phase == Phase::Syntax && x.primary.start >= mregion.0 && x.primary.start < mregion.1
        }));
        let (want, got) = (outside(&tree, region, 0), outside(&mtree, mregion, delta));
        let (wi, gi) = (items_outside(&tree, region, 0), items_outside(&mtree, mregion, delta));
        if wi != gi {
            let at = wi.iter().zip(&gi).position(|(a, b)| a != b).unwrap_or(wi.len().min(gi.len()));
            problems.push(format!(
                "{}: mutating the declaration at bytes {}..{} changed the other items' trees: {:?} became {:?}",
                path.display(),
                region.0,
                region.1,
                wi.get(at),
                gi.get(at)
            ));
        }
        if want != got {
            problems.push(format!(
                "{}: mutating the declaration at bytes {}..{} changed other diagnostics: {:?} became {:?}",
                path.display(),
                region.0,
                region.1,
                want,
                got
            ));
        }
    }
    eprintln!(
        "I9: {kept} local mutants of {tried} tried; {erroneous} have a syntax error in the mutated declaration"
    );
    assert!(erroneous > kept / 4, "the mutants are too tame: {erroneous} of {kept} erroneous");
    assert!(
        problems.is_empty(),
        "{} problems, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}
