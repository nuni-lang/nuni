//! The mutation operators (milestone 2, 3, 4 and 5 plans, "Negative suite"; moved here in
//! milestone 5 for the bank, byte for byte, so their mutants stay as the oracle built them):
//! each applies one edit to a module at a place a seeded generator picks, in four strata
//! (Syntax; Names; Types; Patterns), and the negative suite's sanity rule is per stratum.

use nuni_base::Phase;
use nuni_base::rng::SplitMix64;

/// A mutation operator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operator {
    /// Delete a token.
    Delete,
    /// Duplicate a token.
    Duplicate,
    /// Swap a token with the next one.
    Swap,
    /// Insert a token copied from elsewhere in the file.
    Insert,
    /// Move a line 1–4 columns left or right.
    Reindent,
    /// Split a line before a token, or join a line to the previous one.
    SplitJoin,
    /// Insert a comment between two tokens.
    Comment,
    /// Rename a lower-case name (append `_`): the names stratum.
    Rename,
    /// Swap the case of a name's first letter.
    SwapCase,
    /// Delete an `import` line.
    DropImport,
    /// Delete one entry of an import's `exposing` list.
    DropExposing,
    /// Repeat a top-level definition.
    DuplicateDefinition,
    /// Swap two adjacent arguments of a call: the types stratum.
    SwapArgs,
    /// Change a literal's kind (a number becomes a string, a string or char a number).
    LiteralKind,
    /// Drop one field of a record expression.
    DropField,
    /// Wrap a call's argument in a list.
    WrapList,
    /// Drop a constructor application's last argument.
    DropCtorArg,
    /// Delete one branch of a `case`: the patterns stratum.
    DropBranch,
    /// Replace a `case` branch's `_` or variable pattern by another branch's constructor, its
    /// arguments `_`.
    NarrowWildcard,
    /// Repeat a `case` branch before itself.
    RepeatBranch,
    /// Insert, before a `case`'s last branch, an earlier branch's pattern with the last
    /// branch's body: a branch that earlier ones cover.
    SubsumedBranch,
}

/// The phase family an operator targets; each has its own sanity rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stratum {
    /// Rejected at Syntax.
    Syntax,
    /// Rejected at Imports or Names.
    Names,
    /// Rejected at Types.
    Types,
    /// Rejected at Patterns.
    Patterns,
}

impl Stratum {
    /// Every stratum, in manifest order.
    pub const ALL: [Stratum; 4] =
        [Stratum::Syntax, Stratum::Names, Stratum::Types, Stratum::Patterns];

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Stratum::Syntax => "syntax",
            Stratum::Names => "names",
            Stratum::Types => "types",
            Stratum::Patterns => "patterns",
        }
    }

    /// The phases its mutants are meant to be rejected in (the sanity rule's).
    pub fn phases(self) -> &'static [Phase] {
        match self {
            Stratum::Syntax => &[Phase::Syntax],
            Stratum::Names => &[Phase::Imports, Phase::Names],
            Stratum::Types => &[Phase::Types],
            Stratum::Patterns => &[Phase::Patterns],
        }
    }
}

impl Operator {
    /// Every operator, in manifest order.
    pub const ALL: [Operator; 21] = [
        Operator::Delete,
        Operator::Duplicate,
        Operator::Swap,
        Operator::Insert,
        Operator::Reindent,
        Operator::SplitJoin,
        Operator::Comment,
        Operator::Rename,
        Operator::SwapCase,
        Operator::DropImport,
        Operator::DropExposing,
        Operator::DuplicateDefinition,
        Operator::SwapArgs,
        Operator::LiteralKind,
        Operator::DropField,
        Operator::WrapList,
        Operator::DropCtorArg,
        Operator::DropBranch,
        Operator::NarrowWildcard,
        Operator::RepeatBranch,
        Operator::SubsumedBranch,
    ];

    /// Its stratum.
    pub fn stratum(self) -> Stratum {
        match self {
            Operator::Rename
            | Operator::SwapCase
            | Operator::DropImport
            | Operator::DropExposing
            | Operator::DuplicateDefinition => Stratum::Names,
            Operator::SwapArgs
            | Operator::LiteralKind
            | Operator::DropField
            | Operator::WrapList
            | Operator::DropCtorArg => Stratum::Types,
            Operator::DropBranch
            | Operator::NarrowWildcard
            | Operator::RepeatBranch
            | Operator::SubsumedBranch => Stratum::Patterns,
            _ => Stratum::Syntax,
        }
    }

    /// The manifest name.
    pub fn name(self) -> &'static str {
        match self {
            Operator::Delete => "delete",
            Operator::Duplicate => "duplicate",
            Operator::Swap => "swap",
            Operator::Insert => "insert",
            Operator::Reindent => "reindent",
            Operator::SplitJoin => "split-join",
            Operator::Comment => "comment",
            Operator::Rename => "rename",
            Operator::SwapCase => "swap-case",
            Operator::DropImport => "drop-import",
            Operator::DropExposing => "drop-exposing",
            Operator::DuplicateDefinition => "duplicate-definition",
            Operator::SwapArgs => "swap-args",
            Operator::LiteralKind => "literal-kind",
            Operator::DropField => "drop-field",
            Operator::WrapList => "wrap-list",
            Operator::DropCtorArg => "drop-ctor-arg",
            Operator::DropBranch => "drop-branch",
            Operator::NarrowWildcard => "narrow-wildcard",
            Operator::RepeatBranch => "repeat-branch",
            Operator::SubsumedBranch => "subsumed-branch",
        }
    }
}

/// Applies `op` once to `src` at a place `rng` picks, or `None` when the file offers none (or
/// the result equals the input).
pub fn mutate(src: &[u8], op: Operator, rng: &mut SplitMix64) -> Option<Vec<u8>> {
    if op.stratum() != Stratum::Syntax {
        return mutate_parsed(src, op, rng);
    }
    let text = nuni_syntax::SourceText::new(src.to_vec()).ok()?;
    let toks = nuni_syntax::lex(&text, nuni_base::FileId(0)).tokens;
    let sig: &[u32] = &toks.sig;
    if sig.len() < 2 {
        return None;
    }
    let range = |t: u32| token_bytes(&toks, t);
    let splice = |at, cut, put: &[u8]| splice(src, at, cut, put);
    let k = rng.below(sig.len() - 1);
    let (s, e) = range(sig[k]);
    let out = match op {
        Operator::Delete => splice(s, e, b""),
        Operator::Duplicate => {
            let mut put = src[s..e].to_vec();
            put.push(b' ');
            splice(s, s, &put)
        }
        Operator::Swap => {
            let (s2, e2) = range(sig[k + 1]);
            let mut put = src[s2..e2].to_vec();
            put.extend_from_slice(&src[e..s2]);
            put.extend_from_slice(&src[s..e]);
            splice(s, e2, &put)
        }
        Operator::Insert => {
            let (os, oe) = range(sig[rng.below(sig.len())]);
            let mut put = src[os..oe].to_vec();
            put.push(b' ');
            splice(s, s, &put)
        }
        Operator::Reindent => {
            let line_start = src[..s].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
            let indent = src[line_start..].iter().take_while(|&&b| b == b' ').count();
            let by = 1 + rng.below(4);
            if rng.below(2) == 0 {
                splice(line_start, line_start, &b" ".repeat(by))
            } else if indent >= by {
                splice(line_start, line_start + by, b"")
            } else {
                return None;
            }
        }
        Operator::SplitJoin => {
            if rng.below(2) == 0 {
                // Split before the token, indented 0–8 columns.
                let mut put = b"\n".to_vec();
                put.extend(std::iter::repeat_n(b' ', rng.below(9)));
                splice(s, s, &put)
            } else {
                // Join the token's line to the previous one.
                let nl = src[..s].iter().rposition(|&b| b == b'\n')?;
                let indent_end = nl + 1 + src[nl + 1..].iter().take_while(|&&b| b == b' ').count();
                splice(nl, indent_end, b" ")
            }
        }
        Operator::Comment => {
            let put: &[u8] = if rng.below(2) == 0 { b"{- c -} " } else { b"-- c\n" };
            splice(s, s, put)
        }
        // The other strata, handled by `mutate_parsed`.
        _ => return None,
    };
    (out != src).then_some(out)
}

/// `src` with `at..cut` replaced by `put`.
fn splice(src: &[u8], at: usize, cut: usize, put: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len() + put.len());
    out.extend_from_slice(&src[..at]);
    out.extend_from_slice(put);
    out.extend_from_slice(&src[cut..]);
    out
}

/// Token `t`'s byte range.
fn token_bytes(toks: &nuni_syntax::Tokens, t: u32) -> (usize, usize) {
    let (s, e) = toks.range(t);
    (s as usize, e as usize)
}

/// One of `xs`, drawn by `rng` (a draw is made for an empty list too, so a mutant's stream
/// does not depend on whether a list was empty).
fn pick<'x, T>(rng: &mut SplitMix64, xs: &'x [T]) -> Option<&'x T> {
    xs.get(rng.below(xs.len().max(1)))
}

/// Every node of `kind`, in the tree's order.
fn nodes_of(
    tree: &nuni_syntax::SyntaxTree,
    kind: nuni_syntax::SyntaxKind,
) -> impl Iterator<Item = nuni_syntax::NodeId> + '_ {
    (0..tree.nodes.len())
        .map(<nuni_syntax::NodeId as nuni_base::Idx>::from_usize)
        .filter(move |&n| tree.node(n).kind == kind)
}

/// The bytes that drop entry `k` of a list of at least two: the entry and the separator after
/// it, or before it for the last one.
fn drop_entry(
    items: &[nuni_syntax::NodeId],
    k: usize,
    node_bytes: impl Fn(nuni_syntax::NodeId) -> Option<(usize, usize)>,
) -> Option<(usize, usize)> {
    if k + 1 < items.len() {
        Some((node_bytes(items[k])?.0, node_bytes(items[k + 1])?.0))
    } else {
        Some((node_bytes(items[k - 1])?.1, node_bytes(items[k])?.1))
    }
}

/// The names, types and patterns strata's operators, on the parsed module: each touches a
/// name, an import, a definition, an expression or a `case`, so most mutants break a rule of
/// their stratum rather than the syntax.
fn mutate_parsed(src: &[u8], op: Operator, rng: &mut SplitMix64) -> Option<Vec<u8>> {
    use nuni_syntax::{SyntaxKind, TokenKind, ast};
    let text = nuni_syntax::SourceText::new(src.to_vec()).ok()?;
    let (tree, _) = nuni_syntax::parse(
        nuni_syntax::lex(&text, nuni_base::FileId(0)),
        nuni_base::FileId(0),
        Default::default(),
    );
    let toks = &tree.tokens;
    let bytes = |t: u32| token_bytes(toks, t);
    let splice = |at, cut, put: &[u8]| splice(src, at, cut, put);
    let node_bytes = |n: nuni_syntax::NodeId| -> Option<(usize, usize)> {
        Some((bytes(tree.first_significant(n)?).0, bytes(tree.last_significant(n)?).1))
    };
    let mut top: Vec<_> = ast::Module::of(&tree).items_rev().collect();
    top.reverse();

    let out = match op {
        Operator::Rename | Operator::SwapCase => {
            let names: Vec<u32> = toks
                .sig
                .iter()
                .copied()
                .filter(|&t| match toks.kind[t as usize] {
                    TokenKind::LowerName => true,
                    TokenKind::UpperName => op == Operator::SwapCase,
                    _ => false,
                })
                .collect();
            let t = *pick(rng, &names)?;
            let (s, e) = bytes(t);
            if op == Operator::Rename {
                splice(e, e, b"_")
            } else {
                let c = src[s];
                if !c.is_ascii_alphabetic() {
                    return None;
                }
                let flipped = if c.is_ascii_lowercase() {
                    c.to_ascii_uppercase()
                } else {
                    c.to_ascii_lowercase()
                };
                splice(s, s + 1, &[flipped])
            }
        }
        Operator::DropImport => {
            let imports: Vec<_> =
                top.iter().copied().filter(|&n| tree.node(n).kind == SyntaxKind::Import).collect();
            let n = *pick(rng, &imports)?;
            let (s, e) = node_bytes(n)?;
            splice(s, e, b"")
        }
        Operator::DropExposing => {
            let mut lists = Vec::new();
            for e in top.iter().filter_map(|&n| ast::Import::cast(&tree, n)?.exposing()) {
                let mut items = Vec::new();
                e.items_into(&mut items);
                items.retain(|&c| {
                    matches!(
                        tree.node(c).kind,
                        SyntaxKind::ExposedName | SyntaxKind::ExposedOperator
                    )
                });
                if items.len() >= 2 {
                    lists.push(items);
                }
            }
            let items = pick(rng, &lists)?;
            let (s, e) = drop_entry(items, rng.below(items.len()), node_bytes)?;
            splice(s, e, b"")
        }
        Operator::DuplicateDefinition => {
            let defs: Vec<_> = top
                .iter()
                .copied()
                .filter(|&n| tree.node(n).kind == SyntaxKind::ValueDecl)
                .collect();
            let n = *pick(rng, &defs)?;
            let (s, e) = node_bytes(n)?;
            let mut put = b"\n\n\n".to_vec();
            put.extend_from_slice(&src[s..e]);
            splice(e, e, &put)
        }
        Operator::SwapArgs | Operator::WrapList | Operator::DropCtorArg => {
            // Calls, with their function and arguments (CST children in source order).
            let calls: Vec<Vec<nuni_syntax::NodeId>> = nodes_of(&tree, SyntaxKind::ECall)
                .map(|n| {
                    let mut parts = Vec::new();
                    ast::ECall::cast(&tree, n).expect("a call").parts_into(&mut parts);
                    parts
                })
                .filter(|c| match op {
                    Operator::SwapArgs => c.len() >= 3,
                    Operator::DropCtorArg => {
                        c.len() >= 2
                            && tree.node(c[0]).kind == SyntaxKind::EVar
                            && tree.last_significant(c[0]).is_some_and(|t| {
                                matches!(
                                    toks.kind[t as usize],
                                    TokenKind::UpperName | TokenKind::QualUpper
                                )
                            })
                    }
                    _ => c.len() >= 2,
                })
                .collect();
            let c = pick(rng, &calls)?;
            match op {
                Operator::SwapArgs => {
                    let i = 1 + rng.below(c.len() - 2);
                    let (a, b) = (node_bytes(c[i])?, node_bytes(c[i + 1])?);
                    let swapped = [&src[b.0..b.1], &src[a.1..b.0], &src[a.0..a.1]].concat();
                    splice(a.0, b.1, &swapped)
                }
                Operator::WrapList => {
                    let (a, b) = node_bytes(c[1 + rng.below(c.len() - 1)])?;
                    splice(a, b, &[b"[", &src[a..b], b"]"].concat())
                }
                _ => {
                    let n = c.len();
                    splice(node_bytes(c[n - 2])?.1, node_bytes(c[n - 1])?.1, b"")
                }
            }
        }
        Operator::LiteralKind => {
            let lits: Vec<u32> = toks
                .sig
                .iter()
                .copied()
                .filter(|&t| {
                    matches!(
                        toks.kind[t as usize],
                        TokenKind::Int
                            | TokenKind::Float
                            | TokenKind::String
                            | TokenKind::MultiString
                            | TokenKind::Char
                    )
                })
                .collect();
            let t = *pick(rng, &lits)?;
            let (s, e) = bytes(t);
            let numeric = matches!(toks.kind[t as usize], TokenKind::Int | TokenKind::Float);
            splice(s, e, if numeric { b"\"0\"" } else { b"0" })
        }
        Operator::DropField => {
            let records: Vec<Vec<nuni_syntax::NodeId>> = nodes_of(&tree, SyntaxKind::ERecord)
                .map(|n| {
                    let mut fields = Vec::new();
                    ast::ERecord::cast(&tree, n).expect("a record").fields_into(&mut fields);
                    fields.retain(|&c| tree.node(c).kind == SyntaxKind::EField);
                    fields
                })
                .filter(|f| f.len() >= 2)
                .collect();
            let fields = pick(rng, &records)?;
            let (s, e) = drop_entry(fields, rng.below(fields.len()), node_bytes)?;
            splice(s, e, b"")
        }
        Operator::DropBranch
        | Operator::NarrowWildcard
        | Operator::RepeatBranch
        | Operator::SubsumedBranch => {
            // Each `case`'s branches, with their patterns (CST children in source order).
            let cases: Vec<Vec<nuni_syntax::NodeId>> = nodes_of(&tree, SyntaxKind::ECase)
                .map(|n| {
                    let mut branches = Vec::new();
                    ast::ECase::cast(&tree, n).expect("a case").branches_into(&mut branches);
                    branches.retain(|&c| tree.node(c).kind == SyntaxKind::CaseBranch);
                    branches
                })
                .filter(|b: &Vec<_>| b.len() >= 2)
                .collect();
            let pattern = |b| ast::CaseBranch::cast(&tree, b).and_then(|b| b.pattern());
            let kind = |n: nuni_syntax::NodeId| tree.node(n).kind;
            // The text that starts a branch at `at` after another: the blank line and the
            // branches' indentation.
            let gap = |at: usize| {
                let line = src[..at].iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
                let mut g = b"\n\n".to_vec();
                g.extend(std::iter::repeat_n(b' ', at - line));
                g
            };
            match op {
                Operator::DropBranch => {
                    let bs = pick(rng, &cases)?;
                    let (s, e) = drop_entry(bs, rng.below(bs.len()), node_bytes)?;
                    splice(s, e, b"")
                }
                Operator::NarrowWildcard => {
                    // Cases with a branch of anything and a constructor branch.
                    let fit: Vec<_> = cases
                        .iter()
                        .filter(|bs| {
                            let has = |k: SyntaxKind| {
                                bs.iter().any(|&b| pattern(b).is_some_and(|p| kind(p) == k))
                            };
                            has(SyntaxKind::PCtor)
                                && (has(SyntaxKind::PAnything) || has(SyntaxKind::PVar))
                        })
                        .cloned()
                        .collect();
                    let bs = pick(rng, &fit)?;
                    let of_kind = |k: &[SyntaxKind]| -> Vec<nuni_syntax::NodeId> {
                        bs.iter()
                            .filter_map(|&b| pattern(b))
                            .filter(|&p| k.contains(&kind(p)))
                            .collect()
                    };
                    let wild = of_kind(&[SyntaxKind::PAnything, SyntaxKind::PVar]);
                    let ctors = of_kind(&[SyntaxKind::PCtor]);
                    let w = wild[rng.below(wild.len())];
                    let c = ctors[rng.below(ctors.len())];
                    let (hs, he) = bytes(tree.first_significant(c)?);
                    let mut put = src[hs..he].to_vec();
                    let mut args = Vec::new();
                    ast::PCtor::cast(&tree, c).expect("a constructor").args_into(&mut args);
                    for _ in 0..args.len() {
                        put.extend_from_slice(b" _");
                    }
                    let (s, e) = node_bytes(w)?;
                    splice(s, e, &put)
                }
                Operator::RepeatBranch => {
                    let bs = pick(rng, &cases)?;
                    let b = bs[rng.below(bs.len())];
                    let (s, e) = node_bytes(b)?;
                    let mut put = src[s..e].to_vec();
                    put.extend(gap(s));
                    splice(s, s, &put)
                }
                _ => {
                    let bs = pick(rng, &cases)?;
                    let last = *bs.last()?;
                    let earlier = bs[rng.below(bs.len() - 1)];
                    let (ps, pe) = node_bytes(pattern(earlier)?)?;
                    let (ls, le) = node_bytes(last)?;
                    let after_pattern = node_bytes(pattern(last)?)?.1;
                    let mut put = src[ps..pe].to_vec();
                    put.extend_from_slice(&src[after_pattern..le]);
                    put.extend(gap(ls));
                    splice(ls, ls, &put)
                }
            }
        }
        _ => return None,
    };
    (out != src).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_operator_changes_the_file_as_named() {
        let src = b"module M exposing (..)\n\nimport A exposing (b, c)\n\n\nx =\n    f a b\n\n\ny =\n    { p = Just 1, q = \"s\" }\n";
        let count = |b: &[u8], c: u8| b.iter().filter(|&&x| x == c).count();
        let has = |b: &[u8], w: &[u8]| b.windows(w.len()).filter(|x| *x == w).count();
        let cases = b"module M exposing (..)\n\n\nf m =\n    case m of\n        Just a ->\n            a\n\n        _ ->\n            0\n";
        let branches = |b: &[u8]| has(b, b" ->");
        for op in Operator::ALL {
            let src: &[u8] = if op.stratum() == Stratum::Patterns { cases } else { src };
            let mut rng = SplitMix64::new(7);
            let out = (0..50).find_map(|_| mutate(src, op, &mut rng)).expect("a mutant");
            assert_ne!(out, src, "{op:?}");
            match op {
                Operator::Delete => assert!(out.len() < src.len()),
                Operator::Duplicate | Operator::Insert => assert!(out.len() > src.len()),
                Operator::Swap => assert_eq!(out.len(), src.len()),
                Operator::Reindent => assert_eq!(count(&out, b'\n'), count(src, b'\n')),
                Operator::SplitJoin => assert_ne!(count(&out, b'\n'), count(src, b'\n')),
                Operator::Comment => assert!(out.windows(2).any(|w| w == b"--" || w == b"{-")),
                Operator::Rename => assert_eq!(count(&out, b'_'), 1),
                Operator::SwapCase => assert_eq!(out.len(), src.len()),
                Operator::DropImport => assert_eq!(has(&out, b"import"), 0),
                Operator::DropExposing => {
                    assert!(
                        out.len() < src.len() && has(&out, b"import") == 1,
                        "{}",
                        String::from_utf8_lossy(&out)
                    )
                }
                Operator::DuplicateDefinition => {
                    assert!(has(&out, b"x =") == 2 || has(&out, b"y =") == 2)
                }
                Operator::SwapArgs => assert_eq!(has(&out, b"f b a"), 1),
                Operator::LiteralKind => {
                    assert!(has(&out, b"Just \"0\"") == 1 || has(&out, b"q = 0") == 1)
                }
                Operator::DropField => assert_eq!(has(&out, b"="), 3),
                Operator::WrapList => assert_eq!(count(&out, b'['), 1),
                Operator::DropCtorArg => assert_eq!(has(&out, b"Just,"), 1),
                Operator::DropBranch => assert_eq!(branches(&out), 1),
                Operator::NarrowWildcard => assert_eq!(has(&out, b"        Just _ ->"), 1),
                Operator::RepeatBranch | Operator::SubsumedBranch => {
                    assert_eq!(branches(&out), 3);
                    // Still a module: every branch at the branches' column.
                    let text = String::from_utf8_lossy(&out);
                    assert!(
                        text.lines()
                            .filter(|l| l.ends_with("->"))
                            .all(|l| l.starts_with("        ") && !l.starts_with("         ")),
                        "{text}"
                    );
                    if op == Operator::SubsumedBranch {
                        assert!(
                            text.contains("Just a ->\n            0\n\n        _ ->"),
                            "{text}"
                        );
                    }
                }
            }
        }
    }
}
