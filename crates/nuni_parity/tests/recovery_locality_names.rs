//! I9 for names (milestone 3, checkpoint 8): a local mutation inside one top-level
//! definition's body leaves the Names diagnostics of every definition that does not refer to
//! it, directly or through others, unchanged, modulo shifted spans.
//!
//! 2,000 seeded mutants of corpus modules: a token after a definition's `=` is deleted,
//! duplicated, swapped with the next or preceded by a copy of another token of the file. A
//! mutant is kept when the module still parses without syntax errors and the edit is local
//! (the tokens outside the definition re-lex identically, none after the `=` lands in column
//! 1). Both versions end with one planted definition, `nuniI9Probe = nuniI9Unbound`, which
//! nothing refers to and which is never mutated: corpus modules have no Names errors, and this
//! gives "keep them" something to keep. Both are checked through Names with the member's
//! dependencies. Besides the diagnostics, every other definition's resolution digest
//! (`nuni_side::module_digests`) must match, so a canonicalizer that cascades after an error
//! fails (structure, not only diagnostics: the M2 Lesson). A definition that refers to the
//! mutated one (in either version) may legitimately change. Needs the fetched corpus.

use std::collections::{BTreeMap, BTreeSet};

use nuni_base::rng::SplitMix64;
use nuni_base::{FileId, Phase};
use nuni_driver::{ModuleOutcome, Options, Retain, check};
use nuni_ir::{ExprKind, ItemKind};
use nuni_syntax::{COL_MASK, SourceText, SyntaxKind, SyntaxTree, TokenKind};

const MUTANTS: usize = 2_000;
const SEED: u64 = 0x1209_2027;

fn parse(bytes: &[u8], opts: nuni_syntax::ParseOptions) -> SyntaxTree {
    let text = SourceText::new(bytes.to_vec()).expect("under 4 GiB");
    nuni_syntax::parse(nuni_syntax::lex(&text, FileId(0)), FileId(0), opts).0
}

/// The byte range of each top-level value definition, in definition order.
fn value_decls(tree: &SyntaxTree) -> Vec<(u32, u32)> {
    tree.children(tree.root())
        .into_iter()
        .filter(|&c| tree.node(c).kind == SyntaxKind::ValueDecl)
        .map(|c| {
            let n = tree.node(c);
            (tree.tokens.start[n.first_token as usize], tree.tokens.start[n.end_token as usize])
        })
        .collect()
}

/// The definitions that refer to `target` (by index), directly or through others: the
/// module's own value references in each body, from the HIR.
fn referrers(m: &ModuleOutcome, target: usize) -> BTreeSet<usize> {
    let Some(typed) = &m.typed else { return BTreeSet::new() };
    let hir = &typed.hir;
    let n = hir.defs.len();
    let mut refs: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    for (i, d) in hir.defs.iter_enumerated() {
        let mut stack = vec![d.body];
        let mut seen = BTreeSet::new();
        while let Some(e) = stack.pop() {
            if !seen.insert(e) {
                continue;
            }
            match hir.exprs[e] {
                ExprKind::Global(g) if g.module == m.id && g.item.kind() == ItemKind::Value => {
                    if (g.item.index() as usize) < n {
                        refs[i.0 as usize].insert(g.item.index() as usize);
                    }
                }
                ExprKind::Lambda { body, .. } => stack.push(body),
                ExprKind::Call { func, args } => {
                    stack.push(func);
                    stack.extend(hir.extra(args).iter().map(|&a| nuni_ir::ExprId(a)));
                }
                ExprKind::Negate(x) | ExprKind::Access { record: x, .. } => stack.push(x),
                ExprKind::List(r) | ExprKind::Tuple(r) => {
                    stack.extend(hir.extra(r).iter().map(|&a| nuni_ir::ExprId(a)))
                }
                ExprKind::If { branches, otherwise } => {
                    stack.extend(hir.extra(branches).iter().map(|&a| nuni_ir::ExprId(a)));
                    stack.push(otherwise);
                }
                ExprKind::Let { defs, body } => {
                    stack.extend(
                        hir.extra(defs).iter().map(|&l| hir.let_defs[nuni_ir::LetDefId(l)].body),
                    );
                    stack.push(body);
                }
                ExprKind::Case { scrutinee, branches } => {
                    stack.push(scrutinee);
                    stack.extend(hir.extra(branches).chunks(2).map(|p| nuni_ir::ExprId(p[1])));
                }
                ExprKind::Update { record, fields } => {
                    stack.push(record);
                    stack.extend(hir.extra(fields).chunks(2).map(|p| nuni_ir::ExprId(p[1])));
                }
                ExprKind::Record(r) => {
                    stack.extend(hir.extra(r).chunks(2).map(|p| nuni_ir::ExprId(p[1])))
                }
                _ => {}
            }
        }
    }
    // Reverse reachability to `target`.
    let mut out = BTreeSet::new();
    let mut changed = true;
    while changed {
        changed = false;
        for (i, r) in refs.iter().enumerate() {
            if !out.contains(&i) && (r.contains(&target) || r.iter().any(|x| out.contains(x))) {
                out.insert(i);
                changed = true;
            }
        }
    }
    out
}

/// Names diagnostics outside `skip` (byte ranges of the mutated definition and its
/// referrers), spans after `at` shifted back by `delta`.
fn names_outside(
    m: &ModuleOutcome,
    skip: &[(u32, u32)],
    at: u32,
    delta: i64,
) -> Vec<(u16, String, i64, i64)> {
    let mut out: Vec<(u16, String, i64, i64)> = m
        .diagnostics
        .iter()
        .filter(|d| d.phase == Phase::Names)
        .filter(|d| !skip.iter().any(|&(s, e)| d.primary.start >= s && d.primary.start < e))
        .map(|d| {
            let shift = if d.primary.start >= at { delta } else { 0 };
            (
                d.code.0,
                d.message.clone(),
                i64::from(d.primary.start) - shift,
                i64::from(d.primary.end) - shift,
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn names_diagnostics_are_local() {
    let Some(members) = nuni_parity::testing::corpus_members_or_skip() else { return };
    let src_root = nuni_parity::oracle::default_cache_root().unwrap().join("corpus/src");
    let mut rng = SplitMix64::new(SEED);
    let (mut kept, mut tried, mut changed) = (0usize, 0usize, 0usize);
    let mut problems = Vec::new();
    let options = Options { retain: Retain::TypedIr, through: Phase::Names, ..Options::default() };
    while kept < MUTANTS {
        tried += 1;
        assert!(tried < 100 * MUTANTS, "too many mutants discarded ({kept} kept of {tried})");
        let m = &members[rng.below(members.len())];
        if m.modules.is_empty() {
            continue;
        }
        let path = &m.modules[rng.below(m.modules.len())];
        let Ok(mut src) = std::fs::read(m.dir.join(path)) else { continue };
        // The planted Names error, after everything (column 1 starts a new definition).
        src.extend_from_slice(b"\n\n\nnuniI9Probe =\n    nuniI9Unbound\n");
        let opts = nuni_parity::corpus::parse_options_of(&m.dir);
        let tree = parse(&src, opts);
        if tree.diagnostics.iter().any(|d| d.phase == Phase::Syntax) {
            continue;
        }
        let decls = value_decls(&tree);
        // The last definition is the planted one: never the mutated one.
        if decls.len() < 2 {
            continue;
        }
        let k = rng.below(decls.len() - 1);
        let (ds, de) = decls[k];
        // A token after the definition's `=`.
        let sig = &tree.tokens.sig;
        let Some(eq) = sig.iter().copied().find(|&t| {
            let s = tree.tokens.start[t as usize];
            s >= ds && s < de && tree.tokens.kind[t as usize] == TokenKind::Equals
        }) else {
            continue;
        };
        let body: Vec<u32> =
            sig.iter().copied().filter(|&t| t > eq && tree.tokens.start[t as usize] < de).collect();
        if body.is_empty() {
            continue;
        }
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
                let (os, oe) = tree.tokens.range(other);
                mutant.extend_from_slice(&src[..bs]);
                mutant.extend_from_slice(&src[os as usize..oe as usize]);
                mutant.push(b' ');
                mutant.extend_from_slice(&src[bs..]);
            }
        }
        if mutant == src {
            continue;
        }
        let delta = mutant.len() as i64 - src.len() as i64;
        let mtree = parse(&mutant, opts);
        if mtree.diagnostics.iter().any(|d| d.phase == Phase::Syntax) {
            continue;
        }
        // Local: the same top-level definitions, the others unmoved (shifted), and no token
        // of the mutated body at column 1.
        let mdecls = value_decls(&mtree);
        if mdecls.len() != decls.len()
            || decls.iter().zip(&mdecls).enumerate().any(|(i, (o, n))| {
                i != k && (i64::from(n.0) - if i > k { delta } else { 0 }) != i64::from(o.0)
            })
        {
            continue;
        }
        // The `=` is before the edit, so it has the same offset in the mutant.
        let eq_at = tree.tokens.start[eq as usize];
        let lands_at_1 = mtree.tokens.sig.iter().zip(&mtree.tokens.sig_col).any(|(&t, &c)| {
            let s = mtree.tokens.start[t as usize];
            s > eq_at && s < mdecls[k].1 && (c & COL_MASK) == 1
        });
        if lands_at_1 {
            continue;
        }
        // Check both versions with the dependencies.
        let pkgs = nuni_elm_project::Packages { root: &src_root, solution: Some(&m.solution) };
        let Ok((project, paths)) = nuni_elm_project::load_with(&m.dir, &pkgs) else { continue };
        let Some(pos) = paths.iter().position(|p| p == path) else { continue };
        let name = project.packages[project.root].modules[pos].name.clone();
        let mut project = project;
        project.packages[project.root].modules[pos].bytes = src.clone();
        let mut mproject = project.clone();
        mproject.packages[project.root].modules[pos].bytes = mutant.clone();
        let (r1, r2) = (check(&project, &options), check(&mproject, &options));
        let find = |r: &nuni_driver::ProjectResult| {
            r.modules.iter().position(|o| o.package == project.root && o.name == name)
        };
        let (Some(a), Some(b)) = (find(&r1), find(&r2)) else { continue };
        let (o1, o2) = (&r1.modules[a], &r2.modules[b]);
        let syntax = |o: &ModuleOutcome| o.diagnostics.iter().any(|d| d.phase == Phase::Syntax);
        if o1.typed.is_none() || o2.typed.is_none() || syntax(o1) || syntax(o2) {
            // Blocked by an import (nothing analyzed), or rejected at Syntax by the driver (a
            // missing header): no Names diagnostics are kept.
            continue;
        }
        kept += 1;
        let refs: BTreeSet<usize> = referrers(o1, k).union(&referrers(o2, k)).copied().collect();
        let skip1: Vec<(u32, u32)> =
            std::iter::once(decls[k]).chain(refs.iter().map(|&i| decls[i])).collect();
        let skip2: Vec<(u32, u32)> =
            std::iter::once(mdecls[k]).chain(refs.iter().map(|&i| mdecls[i])).collect();
        let (n1, n2) =
            (names_outside(o1, &skip1, de, 0), names_outside(o2, &skip2, mdecls[k].1, delta));
        assert!(!n1.is_empty(), "{} {path}: the planted error is not reported", m.key);
        // Every other definition resolves the same.
        let (d1, d2) = (
            nuni_parity::nuni_side::module_digests(o1, &r1),
            nuni_parity::nuni_side::module_digests(o2, &r2),
        );
        let hir = &o1.typed.as_ref().expect("analyzed").hir;
        let skipped: BTreeSet<String> = std::iter::once(k)
            .chain(refs.iter().copied())
            .filter_map(|i| {
                hir.defs
                    .get(nuni_ir::DefIndex(i as u32))
                    .map(|d| r1.interner.resolve(d.name).to_owned())
            })
            .collect();
        let differ: Vec<&String> =
            d1.keys().filter(|d| !skipped.contains(*d) && d1.get(*d) != d2.get(*d)).collect();
        if !differ.is_empty() {
            problems
                .push(format!("{} {path}: definition {k}: {differ:?} resolve differently", m.key));
        }
        changed += usize::from(o1.diagnostics.len() != o2.diagnostics.len());
        if n1 != n2 {
            let first: BTreeMap<_, _> =
                [("original", n1.first().cloned()), ("mutant", n2.first().cloned())].into();
            problems.push(format!("{} {path}: definition {k}: {first:?}", m.key));
        }
    }
    eprintln!("{kept} local mutants kept of {tried}; {changed} changed the module's diagnostics");
    assert!(changed > MUTANTS / 20, "too few mutants changed anything: {changed}");
    assert!(
        problems.is_empty(),
        "{} not local, first: {:#?}",
        problems.len(),
        &problems[..problems.len().min(5)]
    );
}
