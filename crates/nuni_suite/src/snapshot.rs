//! The self-snapshot recorder (architecture D21, plan E1): everything nuni outputs for a
//! project, as plain-text entries a later commit's output can be compared with.
//!
//! An entry is `(module, key, value)`. Keys use names this format owns, never Rust enum names
//! or ID numbers, so a refactor that renumbers or renames internals leaves them unchanged:
//!
//! - `verdict`, for every module the CLI lists (dependencies included);
//! - `diag <kind> <phase> <code> <start>-<end>`: the message, labels and Elm position;
//! - `type <name>`: a top-level value's type;
//! - `expr <start>-<end> <kind>`: one per expression, its type;
//! - `resolve <name>`: the resolution digest (Check R's);
//! - `tokens`, `cst`: digests of what `dump tokens` and `dump cst` print.
//!
//! A type's value is a bounded rendering plus a structural digest of the whole type (aliases
//! and their expansions, constructors by full name, fields by name, variables numbered in order
//! of first occurrence within the entry), so a change past the rendering's bound still shows.
//! Entries with equal keys are a multiset: [`record`] sorts them by key, then value.

use std::collections::HashMap;

use nuni_base::{DiagKind, Interner};
use nuni_driver::{ModuleOutcome, Options, Project, ProjectResult, Retain, Verdict, check};
use nuni_ir::{ExprKind, TypeId, TypeTable, TypeView};

/// The format's version. A commit that changes what is recorded or how changes this, and
/// changes no frontend behaviour (D21).
pub const FORMAT: &str = "nuni-snapshot 1";

/// One recorded fact.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Entry {
    /// `package/Module`.
    pub module: String,
    /// What the fact is about (see the module documentation).
    pub key: String,
    /// The fact.
    pub value: String,
}

/// The type rendering's bounds: those of messages (`nuni_types`' freeze).
const RENDER_NODES: usize = 60;
const RENDER_BYTES: usize = 400;

/// Records `project`, checked under `options` with the typed IR kept. It is checked again with
/// only interfaces kept (as `nuni check` runs), and the two must agree in every verdict and
/// diagnostic: otherwise an error naming the first difference.
pub fn record(project: &Project, options: &Options) -> Result<Vec<Entry>, String> {
    let typed = check(project, &Options { retain: Retain::TypedIr, ..options.clone() });
    let entries = entries(project, &typed);
    let lean = check(project, &Options { retain: Retain::InterfacesOnly, ..options.clone() });
    retention_agrees(&entries, &outcome_entries(project, &lean))?;
    Ok(entries)
}

/// Every entry of a checked project, sorted.
fn entries(project: &Project, result: &ProjectResult) -> Vec<Entry> {
    let mut out = outcome_entries(project, result);
    for m in listed(result).filter(|m| m.package == project.root) {
        let module = module_name(project, m);
        let mut push = |key: String, value: String| {
            out.push(Entry { module: module.clone(), key, value });
        };
        if let Some(tree) = &m.tree {
            let src = m.source.bytes();
            push("tokens".into(), digest_text(&nuni_syntax::dump::tokens(src, tree, false)));
            push("cst".into(), digest_text(&nuni_syntax::dump::cst(tree, false)));
        }
        let Some(ir) = &m.typed else { continue };
        let mut types = Types::new(&ir.types, &result.interner);
        let hir = &ir.hir;
        let named = hir
            .defs
            .iter_enumerated()
            .map(|(i, d)| (d.name, ir.def_scheme[i].ty))
            .chain(hir.other_values.iter().zip(&ir.other_scheme).map(|(o, s)| (o.name, s.ty)));
        for (name, ty) in named {
            push(format!("type {}", result.interner.resolve(name)), types.value(ty));
        }
        for (e, kind) in hir.exprs.iter_enumerated() {
            let (start, end) = hir.expr_span[e];
            push(format!("expr {start}-{end} {}", expr_kind(kind)), types.value(ir.expr_type[e]));
        }
        for (name, digest) in crate::extract::module_digests(m, result) {
            push(format!("resolve {name}"), digest);
        }
    }
    out.sort();
    out
}

/// The entries both retention modes produce: verdicts and diagnostics.
fn outcome_entries(project: &Project, result: &ProjectResult) -> Vec<Entry> {
    let mut out = Vec::new();
    for m in listed(result) {
        let module = module_name(project, m);
        out.push(Entry {
            module: module.clone(),
            key: "verdict".into(),
            value: verdict(m.verdict),
        });
        if m.package != project.root {
            continue;
        }
        let src = m.source.bytes();
        for d in &m.diagnostics {
            let p = m.line_index.elm_position(src, d.primary.start);
            let mut value = format!("{}:{} {}", p.line, p.col, d.message);
            for (span, text) in &d.labels {
                value.push_str(&format!(" | {}-{} {text}", span.start, span.end));
            }
            let key = format!(
                "diag {} {} {} {}-{}",
                diag_kind(d.kind),
                d.phase.as_str(),
                d.code.0,
                d.primary.start,
                d.primary.end
            );
            out.push(Entry { module: module.clone(), key, value });
        }
    }
    out.sort();
    out
}

/// The `InterfacesOnly` run's verdicts and diagnostics against the full run's.
fn retention_agrees(full: &[Entry], lean: &[Entry]) -> Result<(), String> {
    let outcome = |e: &&Entry| e.key == "verdict" || e.key.starts_with("diag ");
    let full: Vec<&Entry> = full.iter().filter(outcome).collect();
    let lean: Vec<&Entry> = lean.iter().collect();
    if full == lean {
        return Ok(());
    }
    let first = full.iter().zip(&lean).find(|(a, b)| a != b);
    Err(match first {
        Some((a, b)) => format!("retention modes differ: {a:?} against {b:?}"),
        None => format!("retention modes differ: {} entries against {}", full.len(), lean.len()),
    })
}

/// The modules the CLI lists: all but those Elm never reads (`ModuleOutcome::hidden`).
fn listed(result: &ProjectResult) -> impl Iterator<Item = &ModuleOutcome> {
    result.modules.iter().filter(|m| !m.hidden)
}

fn module_name(project: &Project, m: &ModuleOutcome) -> String {
    format!("{}/{}", project.packages[m.package].name, m.name)
}

fn verdict(v: Verdict) -> String {
    match v {
        Verdict::Accept => "accept".into(),
        Verdict::Reject(phase) => format!("reject {}", phase.as_str()),
        Verdict::Blocked => "blocked".into(),
        Verdict::ProjectError => "project-error".into(),
        Verdict::Limit => "limit".into(),
        Verdict::Internal => "internal".into(),
    }
}

fn diag_kind(k: DiagKind) -> &'static str {
    match k {
        DiagKind::Error => "error",
        DiagKind::Limit => "limit",
        DiagKind::Internal => "internal",
    }
}

fn expr_kind(k: &ExprKind) -> &'static str {
    match k {
        ExprKind::Literal(_) => "literal",
        ExprKind::Local(_) => "local",
        ExprKind::Global(_) => "global",
        ExprKind::Lambda { .. } => "lambda",
        ExprKind::Call { .. } => "call",
        ExprKind::Kernel(..) => "kernel",
        ExprKind::Negate(_) => "negate",
        ExprKind::List(_) => "list",
        ExprKind::If { .. } => "if",
        ExprKind::Let { .. } => "let",
        ExprKind::Case { .. } => "case",
        ExprKind::Accessor(_) => "accessor",
        ExprKind::Access { .. } => "access",
        ExprKind::Update { .. } => "update",
        ExprKind::Record(_) => "record",
        ExprKind::Tuple(_) => "tuple",
        ExprKind::Error => "error",
    }
}

/// FNV-1a, 64 bits: stable across platforms and releases, unlike `std`'s hasher.
#[derive(Clone, Copy)]
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(mut self, bytes: &[u8]) -> Self {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        self
    }

    /// A length-prefixed string, so concatenations cannot collide.
    fn str(self, s: &str) -> Self {
        self.bytes(&(s.len() as u64).to_le_bytes()).bytes(s.as_bytes())
    }

    fn u64(self, n: u64) -> Self {
        self.bytes(&n.to_le_bytes())
    }
}

fn digest_text(text: &str) -> String {
    format!("{:016x}", Fnv::new().str(text).0)
}

/// Type values of one module's table.
struct Types<'a> {
    table: &'a TypeTable,
    interner: &'a Interner,
    /// Digests of variable-free nodes, which do not depend on the entry they occur in.
    ground: HashMap<TypeId, u64>,
}

impl<'a> Types<'a> {
    fn new(table: &'a TypeTable, interner: &'a Interner) -> Self {
        Types { table, interner, ground: HashMap::new() }
    }

    /// The rendering and the digest.
    fn value(&mut self, ty: TypeId) -> String {
        let shown =
            nuni_ir::display_type_within(self.table, ty, self.interner, RENDER_NODES, RENDER_BYTES);
        format!("{shown} #{:016x}", self.digest(ty))
    }

    /// The structural digest of `ty`, without recursion: a post-order walk over an explicit
    /// stack, each node's digest combining its children's. Within the entry every node is
    /// digested once (`seen`), so the cost is linear in its distinct nodes; a variable's number
    /// is fixed at its first occurrence, so a shared node digests the same at every use.
    fn digest(&mut self, ty: TypeId) -> u64 {
        let mut seen: HashMap<TypeId, (u64, bool)> = HashMap::new();
        let mut vars: HashMap<u32, u64> = HashMap::new();
        let mut stack = vec![(ty, false)];
        while let Some((t, expanded)) = stack.pop() {
            if seen.contains_key(&t) {
                continue;
            }
            if let Some(&d) = self.ground.get(&t) {
                seen.insert(t, (d, true));
                continue;
            }
            let children = self.children(t);
            if !expanded && !children.is_empty() {
                stack.push((t, true));
                // Reversed, so the first child is digested (and numbers its variables) first.
                stack.extend(children.iter().rev().map(|&c| (c, false)));
                continue;
            }
            let child = |c: TypeId| seen[&c];
            let ground = children.iter().all(|&c| child(c).1);
            let mut h = Fnv::new();
            let text = |s| self.interner.resolve(s);
            match self.table.view(t) {
                TypeView::Var { id, class, name } => {
                    let next = vars.len() as u64;
                    let n = *vars.entry(id).or_insert(next);
                    h = h.str("var").u64(n).str(class.map_or("", |c| c.name()));
                    h = h.str(name.map_or("", text));
                }
                TypeView::App(c, _) | TypeView::Alias { con: c, .. } => {
                    let alias = matches!(self.table.view(t), TypeView::Alias { .. });
                    h = h.str(if alias { "alias" } else { "app" });
                    h = h.str(text(c.author)).str(text(c.project)).str(text(c.module));
                    h = h.str(text(c.name));
                }
                TypeView::Fn(..) => h = h.str("fn"),
                TypeView::Unit => h = h.str("unit"),
                TypeView::Tuple(_) => h = h.str("tuple"),
                TypeView::Record { fields, ext, written_ext } => {
                    h = h.str("record").u64(u64::from(written_ext)).u64(u64::from(ext.is_some()));
                    // By name, not by symbol: symbol order depends on the session (I12).
                    let mut named: Vec<(&str, TypeId)> =
                        fields.iter().map(|&(f, ty)| (text(f), ty)).collect();
                    named.sort_by_key(|&(f, _)| f);
                    for (f, ty) in named {
                        h = h.str(f).u64(child(ty).0);
                    }
                    if let Some(e) = ext {
                        h = h.u64(child(e).0);
                    }
                }
                TypeView::Error => h = h.str("error"),
            }
            if !matches!(self.table.view(t), TypeView::Record { .. }) {
                for &c in &children {
                    h = h.u64(child(c).0);
                }
            }
            let ground = ground && !matches!(self.table.view(t), TypeView::Var { .. });
            if ground {
                self.ground.insert(t, h.0);
            }
            seen.insert(t, (h.0, ground));
        }
        seen[&ty].0
    }

    /// A node's children, in the order the digest reads them.
    fn children(&self, t: TypeId) -> Vec<TypeId> {
        match self.table.view(t) {
            TypeView::Var { .. } | TypeView::Unit | TypeView::Error => Vec::new(),
            TypeView::App(_, args) | TypeView::Tuple(args) => args.to_vec(),
            TypeView::Fn(a, b) => vec![a, b],
            TypeView::Record { fields, ext, .. } => {
                let mut named: Vec<(&str, TypeId)> =
                    fields.iter().map(|&(f, ty)| (self.interner.resolve(f), ty)).collect();
                named.sort_by_key(|&(f, _)| f);
                named.into_iter().map(|(_, ty)| ty).chain(ext).collect()
            }
            TypeView::Alias { args, actual, .. } => {
                args.iter().copied().chain(std::iter::once(actual)).collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(src: &str) -> Project {
        let prelude = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
        crate::load::load_file(src.as_bytes().to_vec(), &prelude).expect("loads")
    }

    fn options(seed: Option<u64>) -> Options {
        Options { threads: 1, interner_seed: seed, ..Options::default() }
    }

    const PROGRAM: &str = "module Main exposing (..)\n\n\
        type alias Point = { y : Int, x : Int }\n\n\
        swap : (a, b) -> (b, a)\nswap (a, b) = (b, a)\n\n\
        origin : Point\norigin = { x = 0, y = 0 }\n\n\
        twice f x = f (f x)\n\n\
        broken = 1 + \"one\"\n";

    #[test]
    fn records_every_class() {
        let e = record(&project(PROGRAM), &options(None)).expect("records");
        for key in ["verdict", "tokens", "cst", "type swap", "type origin", "resolve twice"] {
            assert!(e.iter().any(|x| x.key == key), "no {key} entry in {e:#?}");
        }
        assert!(e.iter().any(|x| x.key.starts_with("diag error types ")));
        assert!(e.iter().any(|x| x.key.starts_with("expr ") && x.key.ends_with(" call")));
        assert!(e.iter().all(|x| x.module.contains('/')));
    }

    #[test]
    fn symbol_numbering_changes_nothing() {
        let p = project(PROGRAM);
        let want = record(&p, &options(None)).expect("records");
        for seed in [7, 8, 9, 10] {
            assert_eq!(record(&p, &options(Some(seed))).expect("records"), want, "seed {seed}");
        }
    }

    #[test]
    fn variables_are_numbered_by_first_occurrence() {
        // `swap`'s `(a, b) -> (b, a)` and a flipped copy differ; renaming variables does not.
        let types = |src: &str| {
            let e = record(&project(src), &options(None)).expect("records");
            e.into_iter().find(|x| x.key == "type f").expect("f").value
        };
        let base = "module Main exposing (..)\n\nf : (a, b) -> (b, a)\nf (x, y) = (y, x)\n";
        let renamed = "module Main exposing (..)\n\nf : (p, q) -> (q, p)\nf (x, y) = (y, x)\n";
        let flipped = "module Main exposing (..)\n\nf : (a, b) -> (a, b)\nf (x, y) = (x, y)\n";
        let digest = |v: String| v.rsplit_once('#').expect("digest").1.to_owned();
        assert_ne!(digest(types(base)), digest(types(flipped)));
        // Written names are recorded: renaming them is an output change.
        assert_ne!(types(base), types(renamed));
    }

    #[test]
    fn a_type_past_the_rendering_bound_still_differs() {
        let deep = |inner: &str| {
            let ty = (0..80).fold(inner.to_owned(), |t, _| format!("List ({t})"));
            let src = format!("module Main exposing (..)\n\nf : {ty} -> ()\nf _ = ()\n");
            let e = record(&project(&src), &options(None)).expect("records");
            e.into_iter().find(|x| x.key == "type f").expect("f").value
        };
        let (a, b) = (deep("Int"), deep("Float"));
        assert_eq!(a.rsplit_once('#').unwrap().0, b.rsplit_once('#').unwrap().0, "same rendering");
        assert_ne!(a, b);
    }

    /// The digest of the last node of a table built by `build`.
    fn digest_of(build: impl FnOnce(&mut TypeTable, &mut Interner) -> TypeId) -> u64 {
        let mut table = TypeTable::from_distinct(Vec::new());
        let mut interner = Interner::new();
        let ty = build(&mut table, &mut interner);
        Types::new(&table, &interner).digest(ty)
    }

    #[test]
    fn digests_ignore_variable_ids_and_symbol_order() {
        use nuni_ir::{RecordType, TypeNode};
        let arrow = |ids: [u32; 2], same: bool| {
            digest_of(|t, _| {
                let a = t.push_var(ids[0], None, None);
                let b = t.push_var(ids[1], None, None);
                t.intern(TypeNode::Fn(a, if same { a } else { b }))
            })
        };
        assert_eq!(arrow([5, 3], false), arrow([1, 9], false));
        assert_ne!(arrow([5, 3], false), arrow([5, 3], true));
        // A shared inner node with a variable: `a -> (b -> a)` against `a -> (b -> c)`.
        let nested = |close: bool| {
            digest_of(|t, _| {
                let a = t.push_var(0, None, None);
                let b = t.push_var(1, None, None);
                let c = t.push_var(2, None, None);
                let inner = t.intern(TypeNode::Fn(b, if close { a } else { c }));
                t.intern(TypeNode::Fn(a, inner))
            })
        };
        assert_ne!(nested(true), nested(false));
        // Fields by name, whichever symbol was interned first.
        let record = |first: &str, second: &str| {
            digest_of(|t, i| {
                let (s1, s2) = (i.intern(first), i.intern(second));
                let unit = t.intern(TypeNode::Unit);
                let int = t.push_var(0, None, None);
                let (x, y) = if first == "x" { (s1, s2) } else { (s2, s1) };
                let mut fields = vec![(x, unit), (y, int)];
                fields.sort();
                t.intern(TypeNode::Record(Box::new(RecordType {
                    fields,
                    ext: None,
                    written_ext: false,
                })))
            })
        };
        assert_eq!(record("x", "y"), record("y", "x"));
    }

    #[test]
    fn nothing_is_merged() {
        // One entry per expression, whatever their keys: equal keys are a multiset.
        let p = project(PROGRAM);
        let result = check(&p, &Options { retain: Retain::TypedIr, ..options(None) });
        let e = entries(&p, &result);
        let m = result.modules.iter().find(|m| m.package == p.root).expect("Main");
        let exprs = m.typed.as_ref().expect("typed").hir.exprs.len();
        assert_eq!(e.iter().filter(|x| x.key.starts_with("expr ")).count(), exprs);
        assert!(e.windows(2).all(|w| w[0] <= w[1]), "sorted");
    }

    #[test]
    fn a_retention_difference_is_an_error() {
        let p = project(PROGRAM);
        let full = entries(&p, &check(&p, &Options { retain: Retain::TypedIr, ..options(None) }));
        let mut lean = outcome_entries(&p, &check(&p, &options(None)));
        assert!(retention_agrees(&full, &lean).is_ok());
        lean[0].value.push('!');
        assert!(retention_agrees(&full, &lean).is_err());
        lean.pop();
        assert!(retention_agrees(&full, &lean).is_err());
    }
}
