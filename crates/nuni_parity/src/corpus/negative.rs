//! The negative suite (milestone 2, 3 and 4 plans, "Negative suite"): `nuni_parity negative
//! check`.
//!
//! Three sources of cases, each judged by the oracle and compared with nuni through
//! `CHECKED_THROUGH` (verdicts: Gate A; Gate B runs on the corpus, which has typed builds):
//!
//! - **elm-format's `tests/test-files`** at a pinned commit, each file a one-module application
//!   at its module's path (GLSL excluded). Many are old (0.16–0.18) syntax, so many are
//!   rejected.
//! - **The conformance tests** (hand-written, one per rule).
//! - **Corpus mutants**, fixed by `(seed, count)` per operator in `parity/negative.toml`, in
//!   four strata. Syntax: deleting, duplicating or swapping a token, inserting one from the
//!   same file, re-indenting a line by 1–4 columns, splitting or joining lines, or inserting a
//!   comment between tokens. Names: renaming a name, swapping a name's case, dropping an import
//!   or an exposed entry, repeating a definition. Types: swapping two arguments of a call,
//!   changing a literal's kind, dropping a record expression's field, wrapping an argument in
//!   a list, dropping a constructor application's last argument. Patterns: dropping a `case`
//!   branch, narrowing a branch of anything to one constructor, repeating a branch, inserting
//!   a branch earlier ones cover. Each is one package build in a
//!   private home holding the member's solution, cached by content. **Sanity rule:** in each
//!   stratum, the oracle rejects at least 15% of the mutants in its phases (Syntax; Imports or
//!   Names; Types; Patterns), or the suite is too tame to judge (exit 2).

use std::path::{Path, PathBuf};

use nuni_base::Phase;
use nuni_base::rng::SplitMix64;

use super::{Corpus, has_glsl_block, module_paths};
use crate::oracle::{OracleVerdict, Variant, module_verdicts};
use crate::run::{Hooks, Report};
use nuni_suite::header::TEST_ELM_JSON;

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

/// One operator's share of the mutants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutantSpec {
    /// The operator.
    pub op: Operator,
    /// The seed of its random sequence.
    pub seed: u64,
    /// How many mutants it makes.
    pub count: usize,
}

/// `parity/negative.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    /// `(repo, commit)` of elm-format, whose `tests/test-files` join the suite.
    pub elm_format: Option<(String, String)>,
    /// The mutants.
    pub mutants: Vec<MutantSpec>,
}

/// The value of `name = …` in `line`: a quoted string or a bare word.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let at = line.find(&format!("{name} = "))? + name.len() + 3;
    let rest = &line[at..];
    match rest.strip_prefix('"') {
        Some(q) => q.split('"').next(),
        None => rest.split([',', ' ', '}']).next(),
    }
}

/// Parses the manifest: `elm_format = { repo = "…", commit = "…" }` and, inside
/// `mutants = [ … ]`, one `{ operator = "…", seed = N, count = N }` per line.
pub fn parse_spec(text: &str) -> Result<Spec, String> {
    let mut spec = Spec::default();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.starts_with("elm_format") {
            let (Some(repo), Some(commit)) = (field(line, "repo"), field(line, "commit")) else {
                return Err(format!("line {}: elm_format needs repo and commit", n + 1));
            };
            spec.elm_format = Some((repo.to_owned(), commit.to_owned()));
        } else if let Some(op) = field(line, "operator") {
            let op = Operator::ALL
                .into_iter()
                .find(|o| o.name() == op)
                .ok_or_else(|| format!("line {}: unknown operator {op:?}", n + 1))?;
            let num = |k: &str| -> Result<u64, String> {
                field(line, k)
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| format!("line {}: {k} must be a number", n + 1))
            };
            spec.mutants.push(MutantSpec { op, seed: num("seed")?, count: num("count")? as usize });
        }
    }
    Ok(spec)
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
    let range = |t: u32| {
        let (s, e) = toks.range(t);
        (s as usize, e as usize)
    };
    let splice = |at: usize, cut: usize, put: &[u8]| -> Vec<u8> {
        let mut out = Vec::with_capacity(src.len() + put.len());
        out.extend_from_slice(&src[..at]);
        out.extend_from_slice(put);
        out.extend_from_slice(&src[cut..]);
        out
    };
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

/// The names, types and patterns strata's operators, on the parsed module: each touches a
/// name, an import, a definition, an expression or a `case`, so most mutants break a rule of
/// their stratum rather than the syntax.
fn mutate_parsed(src: &[u8], op: Operator, rng: &mut SplitMix64) -> Option<Vec<u8>> {
    use nuni_syntax::{SyntaxKind, TokenKind};
    let text = nuni_syntax::SourceText::new(src.to_vec()).ok()?;
    let (tree, _) = nuni_syntax::parse(
        nuni_syntax::lex(&text, nuni_base::FileId(0)),
        nuni_base::FileId(0),
        Default::default(),
    );
    let toks = &tree.tokens;
    let bytes = |t: u32| {
        let (s, e) = toks.range(t);
        (s as usize, e as usize)
    };
    let splice = |at: usize, cut: usize, put: &[u8]| -> Vec<u8> {
        let mut out = Vec::with_capacity(src.len() + put.len());
        out.extend_from_slice(&src[..at]);
        out.extend_from_slice(put);
        out.extend_from_slice(&src[cut..]);
        out
    };
    let node_bytes = |n: nuni_syntax::NodeId| -> Option<(usize, usize)> {
        Some((bytes(tree.first_significant(n)?).0, bytes(tree.last_significant(n)?).1))
    };
    let top = tree.children(tree.root());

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
            let t = *names.get(rng.below(names.len().max(1)))?;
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
            let n = *imports.get(rng.below(imports.len().max(1)))?;
            let (s, e) = node_bytes(n)?;
            splice(s, e, b"")
        }
        Operator::DropExposing => {
            let mut lists = Vec::new();
            for &n in top.iter().filter(|&&n| tree.node(n).kind == SyntaxKind::Import) {
                for e in tree
                    .children(n)
                    .into_iter()
                    .filter(|&c| tree.node(c).kind == SyntaxKind::Exposing)
                {
                    let items: Vec<_> = tree
                        .children(e)
                        .into_iter()
                        .filter(|&c| {
                            matches!(
                                tree.node(c).kind,
                                SyntaxKind::ExposedName | SyntaxKind::ExposedOperator
                            )
                        })
                        .collect();
                    if items.len() >= 2 {
                        lists.push(items);
                    }
                }
            }
            let items = &lists.get(rng.below(lists.len().max(1)))?;
            let k = rng.below(items.len());
            // The entry and the comma after it, or before it for the last one.
            let (s, e) = if k + 1 < items.len() {
                (node_bytes(items[k])?.0, node_bytes(items[k + 1])?.0)
            } else {
                (node_bytes(items[k - 1])?.1, node_bytes(items[k])?.1)
            };
            splice(s, e, b"")
        }
        Operator::DuplicateDefinition => {
            let defs: Vec<_> = top
                .iter()
                .copied()
                .filter(|&n| tree.node(n).kind == SyntaxKind::ValueDecl)
                .collect();
            let n = *defs.get(rng.below(defs.len().max(1)))?;
            let (s, e) = node_bytes(n)?;
            let mut put = b"\n\n\n".to_vec();
            put.extend_from_slice(&src[s..e]);
            splice(e, e, &put)
        }
        Operator::SwapArgs | Operator::WrapList | Operator::DropCtorArg => {
            // Calls, with their function and arguments (CST children in source order).
            let calls: Vec<Vec<nuni_syntax::NodeId>> = (0..tree.nodes.len())
                .map(<nuni_syntax::NodeId as nuni_base::Idx>::from_usize)
                .filter(|&n| tree.node(n).kind == SyntaxKind::ECall)
                .map(|n| tree.children(n))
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
            let c = calls.get(rng.below(calls.len().max(1)))?;
            match op {
                Operator::SwapArgs => {
                    let i = 1 + rng.below(c.len() - 2);
                    let (a, b) = (node_bytes(c[i])?, node_bytes(c[i + 1])?);
                    let mut out = src[..a.0].to_vec();
                    out.extend_from_slice(&src[b.0..b.1]);
                    out.extend_from_slice(&src[a.1..b.0]);
                    out.extend_from_slice(&src[a.0..a.1]);
                    out.extend_from_slice(&src[b.1..]);
                    out
                }
                Operator::WrapList => {
                    let (a, b) = node_bytes(c[1 + rng.below(c.len() - 1)])?;
                    let mut out = src[..a].to_vec();
                    out.push(b'[');
                    out.extend_from_slice(&src[a..b]);
                    out.push(b']');
                    out.extend_from_slice(&src[b..]);
                    out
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
            let t = *lits.get(rng.below(lits.len().max(1)))?;
            let (s, e) = bytes(t);
            let numeric = matches!(toks.kind[t as usize], TokenKind::Int | TokenKind::Float);
            splice(s, e, if numeric { b"\"0\"" } else { b"0" })
        }
        Operator::DropField => {
            let records: Vec<Vec<nuni_syntax::NodeId>> = (0..tree.nodes.len())
                .map(<nuni_syntax::NodeId as nuni_base::Idx>::from_usize)
                .filter(|&n| tree.node(n).kind == SyntaxKind::ERecord)
                .map(|n| {
                    tree.children(n)
                        .into_iter()
                        .filter(|&c| tree.node(c).kind == SyntaxKind::EField)
                        .collect::<Vec<_>>()
                })
                .filter(|f| f.len() >= 2)
                .collect();
            let fields = records.get(rng.below(records.len().max(1)))?;
            let k = rng.below(fields.len());
            // The field and the comma after it, or before it for the last one.
            let (s, e) = if k + 1 < fields.len() {
                (node_bytes(fields[k])?.0, node_bytes(fields[k + 1])?.0)
            } else {
                (node_bytes(fields[k - 1])?.1, node_bytes(fields[k])?.1)
            };
            splice(s, e, b"")
        }
        Operator::DropBranch
        | Operator::NarrowWildcard
        | Operator::RepeatBranch
        | Operator::SubsumedBranch => {
            // Each `case`'s branches, with their patterns (CST children in source order).
            let cases: Vec<Vec<nuni_syntax::NodeId>> = (0..tree.nodes.len())
                .map(<nuni_syntax::NodeId as nuni_base::Idx>::from_usize)
                .filter(|&n| tree.node(n).kind == SyntaxKind::ECase)
                .map(|n| {
                    let kids = tree.children(n).into_iter();
                    kids.filter(|&c| tree.node(c).kind == SyntaxKind::CaseBranch).collect()
                })
                .filter(|b: &Vec<_>| b.len() >= 2)
                .collect();
            let pattern = |b: nuni_syntax::NodeId| tree.children(b)[0];
            let kind = |n: nuni_syntax::NodeId| tree.node(n).kind;
            // Where a branch starts, and the text that starts a branch there after another:
            // the blank line and the branches' indentation.
            let start = |b| node_bytes(b).map(|r| r.0);
            let gap = |at: usize| {
                let line = src[..at].iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
                let mut g = b"\n\n".to_vec();
                g.extend(std::iter::repeat_n(b' ', at - line));
                g
            };
            let pick = |rng: &mut SplitMix64, of: &[Vec<nuni_syntax::NodeId>]| {
                of.get(rng.below(of.len().max(1))).cloned()
            };
            match op {
                Operator::DropBranch => {
                    let bs = pick(rng, &cases)?;
                    let k = rng.below(bs.len());
                    let (s, e) = if k + 1 < bs.len() {
                        (start(bs[k])?, start(bs[k + 1])?)
                    } else {
                        (node_bytes(bs[k - 1])?.1, node_bytes(bs[k])?.1)
                    };
                    splice(s, e, b"")
                }
                Operator::NarrowWildcard => {
                    // Cases with a branch of anything and a constructor branch.
                    let fit: Vec<_> = cases
                        .iter()
                        .filter(|bs| {
                            let has = |k: SyntaxKind| bs.iter().any(|&b| kind(pattern(b)) == k);
                            has(SyntaxKind::PCtor)
                                && (has(SyntaxKind::PAnything) || has(SyntaxKind::PVar))
                        })
                        .cloned()
                        .collect();
                    let bs = pick(rng, &fit)?;
                    let of_kind = |k: &[SyntaxKind]| -> Vec<nuni_syntax::NodeId> {
                        bs.iter().map(|&b| pattern(b)).filter(|&p| k.contains(&kind(p))).collect()
                    };
                    let wild = of_kind(&[SyntaxKind::PAnything, SyntaxKind::PVar]);
                    let ctors = of_kind(&[SyntaxKind::PCtor]);
                    let w = wild[rng.below(wild.len())];
                    let c = ctors[rng.below(ctors.len())];
                    let (hs, he) = bytes(tree.first_significant(c)?);
                    let mut put = src[hs..he].to_vec();
                    for _ in 0..tree.children(c).len() {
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
                    let (ps, pe) = node_bytes(pattern(earlier))?;
                    let (ls, le) = node_bytes(last)?;
                    let after_pattern = node_bytes(pattern(last))?.1;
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

impl Corpus {
    /// The corpus members mutants are drawn from, each with its syntax-clean modules: built
    /// packages of at most 30 modules.
    pub fn mutable_members(&self) -> Result<Vec<(super::Member, Vec<String>)>, String> {
        Ok(self
            .members()?
            .into_iter()
            .filter(|x| x.key.contains('@') && x.outcome.is_some() && x.modules.len() <= 30)
            .filter_map(|x| {
                let clean: Vec<String> = x.syntax_clean().into_iter().cloned().collect();
                (!clean.is_empty()).then_some((x, clean))
            })
            .collect())
    }
}

/// The mutants of one `negative.toml` line, in order: for each, a member and module drawn by
/// the line's seed (up to 1,000 draws until one mutates) and the mutated bytes.
pub fn mutants<'m>(
    members: &'m [(super::Member, Vec<String>)],
    ms: &MutantSpec,
) -> impl Iterator<Item = Result<(&'m super::Member, String, Vec<u8>), String>> + use<'m> {
    let mut rng = SplitMix64::new(ms.seed);
    let op = ms.op;
    (0..ms.count).map(move |_| {
        (0..1000)
            .find_map(|_| {
                let (member, clean) = &members[rng.below(members.len())];
                let path = &clean[rng.below(clean.len())];
                let src = std::fs::read(member.dir.join(path)).ok()?;
                mutate(&src, op, &mut rng).map(|b| (member, path.clone(), b))
            })
            .ok_or_else(|| "no mutable module found".to_owned())
    })
}

/// The sanity rule's inputs: of the judged mutants, how many the oracle rejected at Syntax.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sanity {
    judged: usize,
    rejected: usize,
    share: f64,
}

impl Sanity {
    fn of(judged: &[bool]) -> Sanity {
        let rejected = judged.iter().filter(|&&r| r).count();
        Sanity {
            judged: judged.len(),
            rejected,
            share: 100.0 * rejected as f64 / judged.len().max(1) as f64,
        }
    }

    /// At least 15% rejected at Syntax (or no mutants at all).
    fn holds(&self) -> bool {
        self.judged == 0 || self.share >= 15.0
    }
}

/// `negative check`'s exit code: the harness rule, with a failed sanity rule counting as
/// "cannot judge" (2).
fn negative_exit_code(all: &crate::run::Tally, strata: &[Sanity]) -> u8 {
    all.exit_code_with(strata.iter().any(|s| !s.holds()))
}

/// One case's comparison.
struct Case {
    id: String,
    report: Result<Report, String>,
    /// For a mutant: its stratum, and whether the oracle rejected it in that stratum's
    /// phases (Syntax; Imports or Names; Types).
    stratum_hit: Option<(Stratum, bool)>,
}

/// A mutant's ledger firings that its member's pristine sources do not have go back to being
/// mismatches: the rules explain Elm bugs left in place, never a change the mutation made.
fn keep_pristine_firings(r: &mut Report, pristine: &std::collections::BTreeSet<String>) {
    let (keep, back): (Vec<String>, Vec<String>) =
        std::mem::take(&mut r.ledger_fired).into_iter().partition(|l| pristine.contains(l));
    r.ledger_fired = keep;
    r.mismatches.extend(back.into_iter().map(|l| match l.split_once(": ") {
        Some((_, line)) => line.to_owned(),
        None => l,
    }));
}

/// Gate A through `through`: the mutants and elm-format's files have no typed build, so no
/// types are compared (Gate B runs on the corpus).
fn compare_verdicts(
    project: &nuni_driver::Project,
    id: &str,
    outcome: Result<crate::oracle::Outcome, crate::oracle::OracleError>,
    through: Phase,
    hooks: &Hooks,
    targets: &std::collections::BTreeSet<String>,
) -> Result<Report, crate::oracle::OracleError> {
    let skipped = Err(crate::oracle::OracleError::Setup("types not compared".into()));
    crate::run::compare_project(project, id, outcome, skipped, through, false, hooks, targets)
}

impl Corpus {
    /// elm-format's test files as one-module applications under the cache, fetched once.
    fn elm_format_cases(&self, repo: &str, commit: &str) -> Result<Vec<PathBuf>, String> {
        let root = self.cache.join("negative/elm-format").join(commit);
        if !root.exists() {
            let zip =
                super::fetch::get(&format!("https://codeload.github.com/{repo}/zip/{commit}"))?;
            crate::oracle::stage_then_publish(&root, |stage| {
                let mut archive =
                    zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| e.to_string())?;
                let mut n = 0;
                for i in 0..archive.len() {
                    let mut f = archive.by_index(i).map_err(|e| e.to_string())?;
                    let name = f.name().map_err(|e| e.to_string())?.into_owned();
                    let Some((_, rel)) = name.split_once("/tests/test-files/") else { continue };
                    if !rel.ends_with(".elm") || f.is_dir() {
                        continue;
                    }
                    let mut src = Vec::new();
                    std::io::Read::read_to_end(&mut f, &mut src).map_err(|e| e.to_string())?;
                    let module = nuni_driver::parse_file(src.clone()).name;
                    let dir = stage.join(format!("{n:03}-{}", rel.replace(['/', '.'], "_")));
                    let path = dir.join("src").join(module.replace('.', "/") + ".elm");
                    std::fs::create_dir_all(path.parent().expect("a parent"))
                        .map_err(|e| e.to_string())?;
                    std::fs::write(dir.join("elm.json"), TEST_ELM_JSON)
                        .map_err(|e| e.to_string())?;
                    std::fs::write(&path, &src).map_err(|e| e.to_string())?;
                    n += 1;
                }
                Ok(())
            })?;
        }
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
            .map_err(|e| format!("{}: {e}", root.display()))?
            .flatten()
            .map(|e| e.path())
            .collect();
        dirs.sort();
        Ok(dirs)
    }

    /// `negative check`: the whole suite through Syntax, building what is not cached (at most
    /// `jobs` oracle builds at once). Returns the output and the exit code: 1 on any mismatch
    /// or nuni internal error, else 2 if anything was not comparable or the sanity rule fails,
    /// else 0.
    pub fn negative_check(
        &self,
        spec: &Spec,
        jobs: usize,
        hooks: &Hooks,
    ) -> Result<(String, u8), String> {
        let through = nuni_suite::runner::CHECKED_THROUGH;
        let mut cases: Vec<(&str, Case)> = Vec::new();

        // elm-format's files.
        let mut glsl = 0;
        if let Some((repo, commit)) = &spec.elm_format {
            for dir in self.elm_format_cases(repo, commit)? {
                let id = dir.file_name().expect("a name").to_string_lossy().into_owned();
                let modules = module_paths(&dir)?;
                let src = std::fs::read(dir.join(&modules[0])).map_err(|e| e.to_string())?;
                if has_glsl_block(&src) {
                    glsl += 1;
                    continue;
                }
                let packages = self.oracle.ensure_elm_home().map_err(|e| e.to_string())?;
                let packages = packages.join("0.19.1/packages");
                let pkgs = nuni_elm_project::Packages { root: &packages, solution: None };
                let report = nuni_elm_project::load_with(&dir, &pkgs)
                    .map_err(|e| e.to_string())
                    .and_then(|(p, _)| {
                        let o = self.oracle.run(&dir, Variant::Pristine, &modules);
                        let targets = crate::run::home_targets(&dir, &packages);
                        compare_verdicts(&p, &id, o, through, hooks, &targets)
                            .map_err(|e| e.to_string())
                    });
                cases.push(("elm-format", Case { id, report, stratum_hit: None }));
            }
        }

        // The conformance tests.
        let conformance = self.repo.join("tests/conformance");
        for t in crate::conformance::run_all(&self.oracle, &conformance, through, hooks)? {
            cases.push((
                "conformance",
                Case { id: t.name, report: Ok(t.report), stratum_hit: None },
            ));
        }

        // The mutants. A mutant is a corpus member's sources: the corpus's ledger rules apply
        // (a module the mutation does not reach keeps its Elm bug).
        let ledger = crate::ledger::load(&self.repo)?;
        let m = self.load()?;
        let members = self.mutable_members()?;
        if members.is_empty() && !spec.mutants.is_empty() {
            return Err("no built corpus package to mutate (run `corpus build`)".into());
        }
        let mut planned = Vec::new();
        for ms in &spec.mutants {
            for (i, mutant) in mutants(&members, ms).enumerate() {
                let (member, path, bytes) = mutant?;
                let id = format!("{}-{}-{i}", ms.op.name(), ms.seed);
                // One directory per (member, mutant): a mutant ID can draw another member when
                // the corpus changes, and the old member's files must not be read with the
                // new one's (Elm builds only the modules it is given; nuni reads `src/`).
                let dir = self
                    .cache
                    .join("negative/mutants")
                    .join(member.key.replace(['/', '@'], "_"))
                    .join(&id);
                for p in member.modules.iter().map(String::as_str).chain(["elm.json"]) {
                    let to = dir.join(p);
                    let want = if p == path {
                        bytes.clone()
                    } else {
                        std::fs::read(member.dir.join(p)).map_err(|e| e.to_string())?
                    };
                    if std::fs::read(&to).ok().as_ref() != Some(&want) {
                        super::fetch::write_atomic(&to, &want)?;
                    }
                }
                // A kernel package's own `Elm.Kernel.X` imports need its `.js` files.
                let kernel = member.dir.join("src/Elm/Kernel");
                for js in std::fs::read_dir(&kernel).into_iter().flatten().flatten() {
                    let from = js.path();
                    if from.extension().is_some_and(|x| x == "js") {
                        let want = std::fs::read(&from).map_err(|e| e.to_string())?;
                        let to = dir.join("src/Elm/Kernel").join(js.file_name());
                        if std::fs::read(&to).ok().as_ref() != Some(&want) {
                            super::fetch::write_atomic(&to, &want)?;
                        }
                    }
                }
                planned.push((id, member, path, dir, ms.op.stratum()));
            }
        }
        // Each mutant is compared as soon as its build is judged, and only its comparison is
        // kept: holding every outcome (each with its member's `.elmi` and `.elmo` bytes) until
        // the end took more than 6 GiB on 2,500 mutants.
        let mut judged_cases: std::collections::BTreeMap<String, Case> =
            std::collections::BTreeMap::new();
        // The ledger firings of each mutated member's pristine sources, computed when a mutant
        // of it fires (rarely): a mutant may keep only those (a mutation must not be excused
        // by a rule that the member, unmutated, does not need).
        let pristine_fired: std::cell::RefCell<
            std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
        > = Default::default();
        let judge = |id: &String,
                     member: &&super::Member,
                     path: &String,
                     dir: &PathBuf,
                     stratum: Stratum,
                     outcome: Result<crate::oracle::Outcome, crate::oracle::OracleError>|
         -> Case {
            let name =
                nuni_elm_project::module_name(Path::new(path.strip_prefix("src/").unwrap_or(path)))
                    .unwrap_or_default();
            // The sanity rule: a mutant counts when the oracle rejects it in its stratum's
            // phases.
            let hit = outcome.as_ref().ok().map(|o: &crate::oracle::Outcome| {
                module_verdicts(o, std::slice::from_ref(&name)).iter().any(|(_, v)| match v {
                    OracleVerdict::Reject(p, _) => match stratum {
                        Stratum::Syntax => *p == Phase::Syntax,
                        Stratum::Names => matches!(p, Phase::Imports | Phase::Names),
                        Stratum::Types => *p == Phase::Types,
                        Stratum::Patterns => *p == Phase::Patterns,
                    },
                    _ => false,
                })
            });
            let stratum_hit = hit.map(|h| (stratum, h));
            let src = self.cache.join("src");
            let pkgs = nuni_elm_project::Packages { root: &src, solution: Some(&member.solution) };
            let targets = self.dependency_targets(&member.solution);
            let report = nuni_elm_project::load_with(dir, &pkgs)
                .map_err(|e| e.to_string())
                .and_then(|(p, _)| {
                    compare_verdicts(&p, id, outcome, through, hooks, &targets)
                        .map_err(|e| e.to_string())
                })
                .map(|mut r| {
                    crate::ledger::apply_corpus_rules(&ledger, &mut r);
                    if !r.ledger_fired.is_empty() {
                        let mut memo = pristine_fired.borrow_mut();
                        let own = memo.entry(member.key.clone()).or_insert_with(|| {
                            let pristine = member.outcome.clone().ok_or_else(|| {
                                crate::oracle::OracleError::Setup("never built".into())
                            });
                            nuni_elm_project::load_with(&member.dir, &pkgs)
                                .ok()
                                .and_then(|(p, _)| {
                                    compare_verdicts(
                                        &p,
                                        &member.key,
                                        pristine,
                                        through,
                                        hooks,
                                        &targets,
                                    )
                                    .ok()
                                })
                                .map(|mut pr| {
                                    crate::ledger::apply_corpus_rules(&ledger, &mut pr);
                                    pr.ledger_fired.into_iter().collect()
                                })
                                .unwrap_or_default()
                        });
                        keep_pristine_firings(&mut r, own);
                    }
                    r.oracle.clear();
                    r.nuni.clear();
                    r
                });
            Case { id: id.clone(), report, stratum_hit }
        };
        if !planned.is_empty() {
            // Fail once, early, when there is no snapshot to write `registry.dat` from.
            self.registry_dat(&m)?;
            let mut built = 0usize;
            super::parallel(
                &planned,
                jobs,
                |(id, member, _, dir, _)| {
                    let e = &m.packages[&member.key];
                    self.run_staged(&m, id, e, dir, &member.modules, Variant::Pristine)
                },
                |(id, member, path, dir, stratum), r| {
                    built += 1;
                    if built % 100 == 0 {
                        eprintln!("judged {built} of {} mutants", planned.len());
                    }
                    judged_cases.insert(id.clone(), judge(id, member, path, dir, *stratum, r));
                },
            );
        }
        for (id, ..) in &planned {
            let case = judged_cases.remove(id).expect("every mutant was judged");
            cases.push(("mutants", case));
        }

        // The report.
        let judged: Vec<(Stratum, bool)> =
            cases.iter().filter_map(|(_, c)| c.stratum_hit).collect();
        let stratum = |which: Stratum| -> Vec<bool> {
            judged.iter().filter(|(s, _)| *s == which).map(|(_, h)| *h).collect()
        };
        const SOURCES: [&str; 3] = ["elm-format", "conformance", "mutants"];
        let mut tallies: [crate::run::Tally; 3] = Default::default();
        for (source, c) in cases {
            let k = SOURCES.iter().position(|&s| s == source).expect("a known source");
            tallies[k].absorb(&c.id, c.report);
        }
        let (mut out, mut lines, mut all) =
            (String::new(), String::new(), crate::run::Tally::default());
        for (source, t) in SOURCES.iter().zip(tallies) {
            out.push_str(&t.listing());
            for l in &t.ledger_fired {
                out.push_str(&format!("LEDGER {l}\n"));
            }
            lines.push_str(&format!(
                "  {source}: {} cases, {} modules match, {} mismatches, {} internal errors, {} not compared\n",
                t.cases,
                t.matched,
                t.mismatches.len(),
                t.internal.len(),
                t.not_comparable.len()
            ));
            all.merge(t);
        }
        let strata = [
            (Sanity::of(&stratum(Stratum::Syntax)), "", "at Syntax"),
            (Sanity::of(&stratum(Stratum::Names)), " (names)", "at Imports or Names"),
            (Sanity::of(&stratum(Stratum::Types)), " (types)", "at Types"),
            (Sanity::of(&stratum(Stratum::Patterns)), " (patterns)", "at Patterns"),
        ];
        out.push_str(&format!(
            "negative check through {}: {} mismatches, {} internal errors, {} not compared, {} unjudged, {} ledger firings\n",
            through.as_str(),
            all.mismatches.len(),
            all.internal.len(),
            all.not_comparable.len(),
            all.unjudged.len(),
            all.ledger_fired.len()
        ));
        out.push_str(&lines);
        out.push_str(&format!("  {}\n", all.first_errors));
        if glsl > 0 {
            out.push_str(&format!("  excluded glsl: {glsl}\n"));
        }
        for (sanity, label, phases) in &strata {
            out.push_str(&format!(
                "  sanity{label}: the oracle rejects {} of {} mutants {phases} ({:.1}%; at least 15% needed)\n",
                sanity.rejected, sanity.judged, sanity.share
            ));
        }
        let sanities: Vec<Sanity> = strata.iter().map(|(s, _, _)| *s).collect();
        Ok((out, negative_exit_code(&all, &sanities)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_parses() {
        let spec = parse_spec(
            "# x\nelm_format = { repo = \"avh4/elm-format\", commit = \"abc\" }\nmutants = [\n  { operator = \"delete\", seed = 1, count = 3 },\n  { operator = \"split-join\", seed = 6, count = 2 },\n]\n",
        )
        .unwrap();
        assert_eq!(spec.elm_format, Some(("avh4/elm-format".into(), "abc".into())));
        assert_eq!(
            spec.mutants,
            [
                MutantSpec { op: Operator::Delete, seed: 1, count: 3 },
                MutantSpec { op: Operator::SplitJoin, seed: 6, count: 2 },
            ]
        );
        assert!(parse_spec("{ operator = \"bogus\", seed = 1, count = 1 }").is_err());
    }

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

    #[test]
    fn a_mutant_keeps_only_its_members_pristine_firings() {
        let mut r = Report {
            ledger_fired: vec![
                "ill-typed-recursive-group: Mark.Edit: oracle accept, nuni reject (types)".into(),
                // The mutation's own: nuni accepting what Elm rightly rejects.
                "ill-typed-recursive-group: Mark.Parser: oracle reject (types), nuni accept".into(),
            ],
            ..Report::default()
        };
        let pristine: std::collections::BTreeSet<String> =
            ["ill-typed-recursive-group: Mark.Edit: oracle accept, nuni reject (types)".to_owned()]
                .into();
        keep_pristine_firings(&mut r, &pristine);
        assert_eq!(r.ledger_fired.len(), 1);
        assert_eq!(r.mismatches, ["Mark.Parser: oracle reject (types), nuni accept"]);
    }

    #[test]
    fn the_exit_code_covers_mismatches_not_comparable_cases_and_the_sanity_rule() {
        use crate::run::{Report, Tally};
        let rejecting =
            |n: usize, of: usize| Sanity::of(&(0..of).map(|i| i < n).collect::<Vec<_>>());
        let none = rejecting(0, 0);
        let ok = Tally::default();
        assert_eq!(negative_exit_code(&ok, &[rejecting(150, 1000), none]), 0);
        assert_eq!(negative_exit_code(&ok, &[rejecting(149, 1000), none]), 2, "14.9% is too tame");
        assert_eq!(negative_exit_code(&ok, &[rejecting(0, 0), none]), 0, "no mutants");
        // The names stratum has its own 15%.
        assert_eq!(negative_exit_code(&ok, &[none, rejecting(149, 1000)]), 2, "names too tame");
        assert_eq!(negative_exit_code(&ok, &[none, rejecting(150, 1000)]), 0);
        // So has the types stratum.
        assert_eq!(negative_exit_code(&ok, &[none, none, rejecting(149, 1000)]), 2, "types");
        assert_eq!(negative_exit_code(&ok, &[none, none, rejecting(150, 1000)]), 0);
        let mut nc = Tally::default();
        nc.absorb("x", Err("cannot load".into()));
        assert_eq!(nc.not_comparable, ["x: cannot load"]);
        assert_eq!(negative_exit_code(&nc, &[rejecting(500, 1000), none]), 2);
        let mut bad = Tally::default();
        bad.absorb(
            "y",
            Ok(Report {
                mismatches: vec!["M: oracle accept, nuni reject".into()],
                ..Report::default()
            }),
        );
        assert_eq!(bad.listing(), "MISMATCH y M: oracle accept, nuni reject\n");
        assert_eq!(negative_exit_code(&bad, &[rejecting(149, 1000), none]), 1, "a mismatch wins");
    }

    #[test]
    fn elm_format_cases_are_named_like_elm_paths() {
        // The driver's header reader, as the elm-format cases use it ("Main" without one).
        let name = |s: &[u8]| nuni_driver::parse_file(s.to_vec()).name;
        assert_eq!(name(b"module A.B exposing (..)"), "A.B");
        assert_eq!(name(b"port module P exposing (..)"), "P");
        assert_eq!(name(b"x = 1"), "Main");
        assert_eq!(name(b"module a exposing (..)"), "Main");
        assert_eq!(name(b"module {- A -} B.C exposing (..)"), "B.C");
        assert_eq!(name(b"-- x\nmodule\n  -- y\n  D exposing (..)"), "D");
    }
}
