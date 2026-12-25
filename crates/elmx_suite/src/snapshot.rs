//! The self-snapshot recorder (architecture D21, plan E1): everything elmx outputs for a
//! project, as plain-text entries a later commit's output can be compared with.
//!
//! An entry is `(module, key, value)`. Keys use names this format owns, never Rust enum names
//! or ID numbers, so a refactor that renumbers or renames internals leaves them unchanged:
//!
//! - `verdict` (and the shadowing package, if any) and `diag <kind> <phase> <code>
//!   <start>-<end>` (the message, labels and Elm position), for every module the CLI lists,
//!   dependencies included, and `listing`: whether the CLI prints its diagnostics and the line
//!   it gives it ([`elmx_driver::listing`]); and one `exit` entry, the exit code, under the
//!   module name `<project>`;
//! - for the root package's modules: `type <name>`: a top-level value's type;
//! - `expr <start>-<end> <kind>`: one per expression, its type; `pat <start>-<end>`: one per
//!   pattern, its type; `local <start>-<end> <name>`: one per local binder, its type;
//!   `ann <start>-<end>`: one per annotation node; `binder value|union|ctor|alias <name>
//!   <start>-<end>`: where each top-level name is bound (these place every name canon reads);
//! - `flagged <start>-<end>`: each top-level item with a syntax error, by its extent (the
//!   range no Names diagnostic comes from; plan E5, D2);
//! - `resolve <name>`: the resolution digest (Check R's);
//! - `iface value|union|ctor|alias|binop <name>`: the module's interface, what importers see
//!   (its alias bodies and constructor arguments are where aliases are kept);
//! - `tokens`, `cst`: digests of what `dump tokens` and `dump cst` print.
//!
//! A type's value is a bounded rendering plus a structural digest of the whole type (aliases
//! and their expansions, constructors by full name, fields by name, variables numbered in order
//! of first occurrence within the entry), so a change past the rendering's bound still shows.
//! Entries with equal keys are a multiset: [`record`] sorts them by key, then value.

use elmx_base::hash::{Fnv1a, FxHashMap};
use elmx_base::{DiagKind, Interner};
use elmx_driver::{
    Line, Listing, ModuleOutcome, Options, Project, ProjectResult, Retain, Verdict, check,
};
use elmx_ir::{ExprKind, ItemKind, TyCon, TypeId, TypeTable, TypeView};

/// The format's version. A commit that changes what is recorded or how changes this, and
/// changes no frontend behaviour (D21).
pub const FORMAT: &str = "elmx-snapshot 6";

/// The module name of the entries about the whole project.
pub const PROJECT: &str = "<project>";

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

/// The type rendering's bounds: those of messages (`elmx_types::messages`), kept as the
/// recorder's own (D21).
const RENDER_NODES: usize = 60;
const RENDER_BYTES: usize = 400;

/// Records `project`, checked under `options` with the typed IR kept. It is checked again with
/// only interfaces kept (as `elmx check` runs), and the two must agree in every verdict and
/// diagnostic: otherwise an error naming the first difference. A module whose verdict has no
/// diagnostic that says why is an error too.
pub fn record(project: &Project, options: &Options) -> Result<Vec<Entry>, String> {
    let typed = check(project, &Options { retain: Retain::TypedIr, ..options.clone() });
    let lean = check(project, &Options { retain: Retain::InterfacesOnly, ..options.clone() });
    let (outcome, listing) = outcome_entries(project, &typed);
    let (lean_outcome, _) = outcome_entries(project, &lean);
    if let Some(d) = first_difference(&outcome, &lean_outcome) {
        return Err(format!("retention modes differ: {d}"));
    }
    if let Some(m) = typed.modules.iter().find(|m| unexplained(m)) {
        let module = module_name(project, m);
        return Err(format!("{module} is {:?} with no diagnostic that says why", m.verdict));
    }
    Ok(entries(project, &typed, &listing, outcome))
}

/// Whether `m`'s verdict lacks a diagnostic that says why. Every verdict but `Accept` has one
/// (architecture E7: the import graph's are notes), except a shadowed module's: Elm never
/// reads it.
fn unexplained(m: &ModuleOutcome) -> bool {
    m.verdict != Verdict::Accept && m.shadowed_by.is_none() && m.diagnostics.is_empty()
}

/// The first difference between two recordings, or `None` when they are equal.
pub fn first_difference(a: &[Entry], b: &[Entry]) -> Option<String> {
    if a == b {
        return None;
    }
    Some(match a.iter().zip(b).find(|(x, y)| x != y) {
        Some((x, y)) => format!("{x:?} against {y:?}"),
        None => format!("{} entries against {}", a.len(), b.len()),
    })
}

/// Every entry of a checked project, sorted: its `outcome` entries, then the rest.
fn entries(
    project: &Project,
    result: &ProjectResult,
    listing: &Listing,
    mut out: Vec<Entry>,
) -> Vec<Entry> {
    let listed = listing.modules.iter().map(|l| &result.modules[l.module]);
    for m in listed.filter(|m| m.package == project.root) {
        let module = module_name(project, m);
        let mut push = |key: String, value: String| {
            out.push(Entry { module: module.clone(), key, value });
        };
        if let Some(tree) = &m.tree {
            let src = m.source.bytes();
            push("tokens".into(), digest_text(&elmx_syntax::dump::tokens(src, tree, false)));
            push("cst".into(), digest_text(&elmx_syntax::dump::cst(tree, false)));
            for item in elmx_syntax::ast::Module::of(tree).items_rev() {
                if tree.node(item).errored() {
                    let elmx_base::ByteRange { start, end } = tree.extent(item);
                    push(format!("flagged {start}-{end}"), String::new());
                }
            }
        }
        let Some(ir) = &m.typed else { continue };
        for (key, value) in type_entries(ir, &result.interner) {
            push(key, value);
        }
        for (name, digest) in crate::extract::module_digests(m, result) {
            push(format!("resolve {name}"), digest);
        }
        if let Some(iface) = result.interfaces.get(m.id.0 as usize) {
            for (key, value) in interface_entries(iface, &ir.hir, &result.interner) {
                push(key, value);
            }
        }
    }
    out.sort();
    out
}

/// A typed module's `type`, `expr`, `pat`, `local`, `ann` and `binder` entries (keys and
/// values), in IR order.
pub fn type_entries(ir: &elmx_ir::TypedIr, interner: &Interner) -> Vec<(String, String)> {
    let mut types = Types::new(&ir.types, interner);
    let hir = &ir.hir;
    let schemes = ir.def_scheme.iter().chain(&ir.other_scheme);
    let mut out = Vec::new();
    for ((name, at), s) in values(hir).zip(schemes) {
        let key = format!("type {} {}-{}", name_of(interner, name), at.start, at.end);
        out.push((key, types.value(s.ty)));
    }
    for (e, kind) in hir.exprs.iter_enumerated() {
        let elmx_base::ByteRange { start, end } = hir.expr_span[e];
        out.push((format!("expr {start}-{end} {}", expr_kind(kind)), types.value(ir.expr_type[e])));
    }
    for (p, &elmx_base::ByteRange { start, end }) in hir.pat_span.iter_enumerated() {
        out.push((format!("pat {start}-{end}"), types.value(ir.pat_type[p])));
    }
    for (l, &(name, elmx_base::ByteRange { start, end })) in hir.locals.iter_enumerated() {
        let key = format!("local {start}-{end} {}", name_of(interner, name));
        out.push((key, types.value(ir.local_type[l])));
    }
    for &elmx_base::ByteRange { start, end } in hir.ann_span.iter() {
        out.push((format!("ann {start}-{end}"), String::new()));
    }
    let mut binder = |what: &str, name, at: elmx_base::ByteRange| {
        let key = format!("binder {what} {} {}-{}", name_of(interner, name), at.start, at.end);
        out.push((key, String::new()));
    };
    for (name, at) in values(hir) {
        binder("value", name, at);
    }
    for u in &hir.unions {
        binder("union", u.name, u.name_span);
        for c in &u.ctors {
            binder("ctor", c.name, c.name_span);
        }
    }
    for a in &hir.aliases {
        binder("alias", a.name, a.name_span);
    }
    for b in &hir.binops {
        binder("binop", b.name, b.name_span);
    }
    out
}

/// The module's values, names and spans, in the interface's order: the definitions, then the
/// ports and effect functions.
fn values(hir: &elmx_ir::Hir) -> impl Iterator<Item = (elmx_base::Symbol, elmx_base::ByteRange)> {
    let defs = hir.defs.iter().map(|d| (d.name, d.name_span));
    defs.chain(hir.other_values.iter().map(|o| (o.name, o.name_span)))
}

/// A symbol's text, or `<no name>` for `NO_NAME`: a declaration that failed to parse keeps
/// its interface slot under that placeholder (a syntax-rejected `type type alias R` does). Any
/// other symbol the interner does not hold is a bug, and `resolve` panics on it.
fn name_of(interner: &Interner, s: elmx_base::Symbol) -> &str {
    if s == elmx_ir::NO_NAME { "<no name>" } else { interner.resolve(s) }
}

/// A module's interface as entries: every value, union, constructor, alias and operator. A
/// value's, union's, constructor's or alias's key ends with its declaration's span in `hir`,
/// the module's own HIR, which lists them in the interface's order (`?` where it does not).
fn interface_entries(
    iface: &elmx_ir::Interface,
    hir: &elmx_ir::Hir,
    interner: &Interner,
) -> Vec<(String, String)> {
    use elmx_ir::{Assoc, Visibility};
    let text = |s| name_of(interner, s);
    let span = |at: Option<elmx_base::ByteRange>| {
        at.map_or("?".into(), |a| format!("{}-{}", a.start, a.end))
    };
    let value_spans: Vec<_> = values(hir).map(|(_, at)| at).collect();
    let ctor_spans: Vec<_> =
        hir.unions.iter().flat_map(|u| u.ctors.iter().map(|c| c.name_span)).collect();
    let names =
        |xs: &[elmx_base::Symbol]| xs.iter().map(|&x| text(x)).collect::<Vec<_>>().join(" ");
    let exposed = |e: bool| if e { "exposed" } else { "private" };
    let mut types = Types::new(&iface.types, interner);
    let mut out = Vec::new();
    for (i, v) in iface.values.iter().enumerate() {
        let value = format!("{} {}", exposed(v.exposed), types.value(v.scheme.ty));
        let at = span(value_spans.get(i).copied());
        out.push((format!("iface value {} {at}", text(v.name)), value));
    }
    for (i, u) in iface.unions.iter().enumerate() {
        let vis = match u.visibility {
            Visibility::Open => "open",
            Visibility::Closed => "closed",
            Visibility::Private => "private",
        };
        let ctors: Vec<&str> =
            u.ctors.iter().map(|&c| text(iface.ctors[c as usize].name)).collect();
        let value = format!("{vis} ({}) = {}", names(&u.params), ctors.join(" | "));
        let at = span(hir.unions.get(i).map(|u| u.name_span));
        out.push((format!("iface union {} {at}", text(u.name)), value));
    }
    for (i, c) in iface.ctors.iter().enumerate() {
        let args: Vec<String> = c.args.iter().map(|&a| types.value(a)).collect();
        let value = format!(
            "{} {}: {}",
            text(iface.unions[c.union as usize].name),
            c.tag,
            args.join(" | ")
        );
        let at = span(ctor_spans.get(i).copied());
        out.push((format!("iface ctor {} {at}", text(c.name)), value));
    }
    for (i, a) in iface.aliases.iter().enumerate() {
        let fields =
            a.record_fields.as_deref().map_or(String::new(), |f| format!(" {{{}}}", names(f)));
        let value = format!(
            "{} ({}){fields} = {}",
            exposed(a.exposed),
            names(&a.params),
            types.value(a.body)
        );
        let at = span(hir.aliases.get(i).map(|a| a.name_span));
        out.push((format!("iface alias {} {at}", text(a.name)), value));
    }
    for b in &iface.binops {
        let assoc = match b.assoc {
            Assoc::Left => "left",
            Assoc::Non => "non",
            Assoc::Right => "right",
        };
        let k = b.func.index() as usize;
        let func = match b.func.kind() {
            ItemKind::Method => iface.methods.get(k).map(|m| m.name),
            _ => iface.values.get(k).map(|v| v.name),
        };
        let func = func.map_or("?", text);
        out.push((format!("iface binop {}", text(b.name)), format!("{assoc} {} {func}", b.prec)));
    }
    out
}

/// The entries both retention modes produce: every listed module's verdict and diagnostics.
fn outcome_entries(project: &Project, result: &ProjectResult) -> (Vec<Entry>, Listing) {
    let listing = elmx_driver::listing(project, result);
    let exit = listing.exit.to_string();
    let mut out = vec![Entry { module: PROJECT.into(), key: "exit".into(), value: exit }];
    for l in &listing.modules {
        let m = &result.modules[l.module];
        let module = module_name(project, m);
        let printed = if l.diagnostics { "printed" } else { "quiet" };
        let line = match l.line {
            Some(Line::Root(v)) => format!("root {}", verdict(v)),
            Some(Line::Shadowed(p)) => format!("shadowed {}", project.packages[p].name),
            Some(Line::Dependency(v)) => format!("dependency {}", verdict(v)),
            Some(Line::DependencyTypeErrors) => "dependency-type-errors".into(),
            None => "none".into(),
        };
        let value = format!("{printed} {line}");
        out.push(Entry { module: module.clone(), key: "listing".into(), value });
        let mut value = verdict(m.verdict);
        if let Some(p) = m.shadowed_by {
            value.push_str(&format!(" shadowed-by {}", project.packages[p].name));
        }
        out.push(Entry { module: module.clone(), key: "verdict".into(), value });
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
    (out, listing)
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
        DiagKind::Note => "note",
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

/// A digest over [`Fnv1a`] (fixed values, for what persists), fed length-prefixed strings so
/// concatenations cannot collide.
#[derive(Clone, Copy, Default)]
struct Digest(Fnv1a);

impl Digest {
    fn str(mut self, s: &str) -> Self {
        self.0.write(&(s.len() as u64).to_le_bytes());
        self.0.write(s.as_bytes());
        self
    }

    fn u64(mut self, n: u64) -> Self {
        self.0.write(&n.to_le_bytes());
        self
    }

    fn finish(self) -> u64 {
        self.0.finish()
    }
}

fn digest_text(text: &str) -> String {
    format!("{:016x}", Digest::default().str(text).finish())
}

/// The most distinct variable-carrying nodes one type's digest walks: a type that shares such
/// a spine with many others (`x1 = [x0]`, `x2 = [x1]`, …) costs at most this per entry. A larger
/// type's value says `capped`; a change past the cap is unseen, as past the rendering's bound.
const DIGEST_NODES: usize = 10_000;

/// Type values of one module's table.
struct Types<'a> {
    table: &'a TypeTable,
    interner: &'a Interner,
    /// Digests of variable-free nodes, which do not depend on the entry they occur in.
    ground: FxHashMap<TypeId, u64>,
}

impl<'a> Types<'a> {
    fn new(table: &'a TypeTable, interner: &'a Interner) -> Self {
        Types { table, interner, ground: FxHashMap::default() }
    }

    /// The rendering and the digest.
    fn value(&mut self, ty: TypeId) -> String {
        let shown =
            elmx_ir::display_type_within(self.table, ty, self.interner, RENDER_NODES, RENDER_BYTES);
        match self.digest(ty) {
            Some(d) => format!("{shown} #{d:016x}"),
            None => format!("{shown} #capped"),
        }
    }

    /// The structural digest of `ty`, or `None` past [`DIGEST_NODES`]. A post-order walk over
    /// an explicit stack, each node's digest combining its children's. Within the entry every
    /// node is digested once (`seen`), so the cost is linear in its distinct nodes; a
    /// variable's number is fixed at its first occurrence, so a shared node digests the same at
    /// every use.
    fn digest(&mut self, ty: TypeId) -> Option<u64> {
        // Per node: its digest and whether it is variable-free.
        let mut seen: FxHashMap<TypeId, (u64, bool)> = FxHashMap::default();
        let mut vars: FxHashMap<u32, u64> = FxHashMap::default();
        // (node, its children once expanded).
        let mut stack: Vec<(TypeId, Option<Vec<TypeId>>)> = vec![(ty, None)];
        // Distinct variable-carrying nodes digested: what the cap counts. Variable-free ones
        // are bounded per module by the memo, and counting them would make the cap depend on
        // which earlier entries filled it.
        let mut carrying = 0;
        while let Some((t, expanded)) = stack.pop() {
            if seen.contains_key(&t) {
                continue;
            }
            if let Some(&d) = self.ground.get(&t) {
                seen.insert(t, (d, true));
                continue;
            }
            let children = match expanded {
                Some(children) => children,
                None => {
                    let children = self.children(t);
                    if !children.is_empty() {
                        // Reversed, so the first child is digested (and numbers its variables)
                        // first.
                        let pending: Vec<_> = children.iter().rev().map(|&c| (c, None)).collect();
                        stack.push((t, Some(children)));
                        stack.extend(pending);
                        continue;
                    }
                    children
                }
            };
            let (d, ground) = self.node(t, &children, &seen, &mut vars);
            if ground {
                self.ground.insert(t, d);
            } else {
                carrying += 1;
                if carrying > DIGEST_NODES {
                    return None;
                }
            }
            seen.insert(t, (d, ground));
        }
        Some(seen[&ty].0)
    }

    /// One node's digest from its children's, and whether it is variable-free.
    fn node(
        &self,
        t: TypeId,
        children: &[TypeId],
        seen: &FxHashMap<TypeId, (u64, bool)>,
        vars: &mut FxHashMap<u32, u64>,
    ) -> (u64, bool) {
        let text = |s| name_of(self.interner, s);
        let con = |h: Digest, c: TyCon| {
            h.str(text(c.author)).str(text(c.project)).str(text(c.module)).str(text(c.name))
        };
        let mut h = Digest::default();
        match self.table.view(t) {
            TypeView::Var { id, name, .. } => {
                let next = vars.len() as u64;
                let n = *vars.entry(id).or_insert(next);
                let h = h.str("var").u64(n);
                return (h.str(name.map_or("", text)).finish(), false);
            }
            TypeView::App(c, _) => h = con(h.str("app"), c),
            TypeView::VarApp(..) => h = h.str("varapp"),
            TypeView::Alias { con: c, .. } => h = con(h.str("alias"), c),
            TypeView::Fn(..) => h = h.str("fn"),
            TypeView::Unit => h = h.str("unit"),
            TypeView::Tuple(_) => h = h.str("tuple"),
            TypeView::Record { ext, written_ext, .. } => {
                h = h.str("record").u64(u64::from(written_ext)).u64(u64::from(ext.is_some()));
                // The field names, in the order `children` gives their types.
                for f in self.field_names(t) {
                    h = h.str(f);
                }
            }
            TypeView::Error => h = h.str("error"),
        }
        let mut ground = true;
        for c in children {
            let (d, g) = seen[c];
            h = h.u64(d);
            ground &= g;
        }
        (h.finish(), ground)
    }

    /// A record's field names, by name (not by symbol: symbol order depends on the session,
    /// I12).
    fn field_names(&self, t: TypeId) -> Vec<&'a str> {
        self.sorted_fields(t).into_iter().map(|(f, _)| f).collect()
    }

    /// A record's fields in the digest's order: by name.
    fn sorted_fields(&self, t: TypeId) -> Vec<(&'a str, TypeId)> {
        let mut out: Vec<(&str, TypeId)> = match self.table.view(t) {
            TypeView::Record { fields, .. } => {
                fields.iter().map(|&(f, ty)| (name_of(self.interner, f), ty)).collect()
            }
            _ => Vec::new(),
        };
        out.sort_by_key(|&(f, _)| f);
        out
    }

    /// A node's children, in the order the digest reads them: a record's fields by name, then
    /// its extension.
    fn children(&self, t: TypeId) -> Vec<TypeId> {
        match self.table.view(t) {
            TypeView::Var { .. } | TypeView::Unit | TypeView::Error => Vec::new(),
            TypeView::App(_, args) | TypeView::Tuple(args) => args.to_vec(),
            TypeView::VarApp(f, args) => std::iter::once(f).chain(args.iter().copied()).collect(),
            TypeView::Fn(a, b) => vec![a, b],
            TypeView::Record { ext, .. } => {
                self.sorted_fields(t).into_iter().map(|(_, ty)| ty).chain(ext).collect()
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
        type Shape = Dot | Circle Float | Box Point Point\n\n\
        swap : (a, b) -> (b, a)\nswap (a, b) = (b, a)\n\n\
        origin : Point\norigin = { x = 0, y = 0 }\n\n\
        twice f x = f (f x)\n\n\
        broken = 1 + \"one\"\n";

    #[test]
    fn records_every_class() {
        let e = record(&project(PROGRAM), &options(None)).expect("records");
        for key in [
            "verdict",
            "listing",
            "exit",
            "tokens",
            "cst",
            "type swap 143-147",
            "type origin 180-186",
            "resolve twice",
            "iface value swap 143-147",
            "iface alias Point 38-43",
            "iface union Shape 73-78",
            "iface ctor Circle 87-93",
            "binder value swap 143-147",
            "binder union Shape 73-78",
        ] {
            assert!(e.iter().any(|x| x.key == key), "no {key} entry in {e:#?}");
        }
        assert!(e.iter().any(|x| x.key.starts_with("diag error types ")));
        assert!(e.iter().any(|x| x.key.starts_with("expr ") && x.key.ends_with(" call")));
        for prefix in ["pat ", "local ", "ann ", "binder ctor Circle "] {
            assert!(e.iter().any(|x| x.key.starts_with(prefix)), "no {prefix} entry");
        }
        assert!(e.iter().all(|x| x.module.contains('/') || x.module == PROJECT));
    }

    #[test]
    fn records_items_with_syntax_errors() {
        let src = "module Main exposing (..)\n\nfine = 1\n\nbroken = )\n";
        let e = record(&project(src), &options(None)).expect("records");
        // Two items: the definition up to its `=`, and the `)` the parser skipped after it.
        let flagged: Vec<&str> =
            e.iter().filter(|x| x.key.starts_with("flagged ")).map(|x| x.key.as_str()).collect();
        assert_eq!(flagged, ["flagged 37-45", "flagged 46-47"]);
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
    fn variable_structure_and_names_are_recorded() {
        // `(a, b) -> (b, a)` and `(a, b) -> (a, b)` differ; so do two written names for one
        // variable (written names are what the CLI prints).
        let types = |src: &str| {
            let e = record(&project(src), &options(None)).expect("records");
            e.into_iter().find(|x| x.key.starts_with("type f ")).expect("f").value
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
            e.into_iter().find(|x| x.key.starts_with("type f ")).expect("f").value
        };
        let (a, b) = (deep("Int"), deep("Float"));
        assert_eq!(a.rsplit_once('#').unwrap().0, b.rsplit_once('#').unwrap().0, "same rendering");
        assert_ne!(a, b);
    }

    /// The digest of the last node of a table built by `build`.
    fn digest_of(build: impl FnOnce(&mut TypeTable, &mut Interner) -> TypeId) -> Option<u64> {
        let mut table = TypeTable::from_distinct(Vec::new());
        let mut interner = Interner::new();
        let ty = build(&mut table, &mut interner);
        Types::new(&table, &interner).digest(ty)
    }

    #[test]
    fn digests_ignore_variable_ids_and_symbol_order() {
        use elmx_ir::{RecordType, TypeNode};
        let arrow = |ids: [u32; 2], same: bool| {
            digest_of(|t, _| {
                let a = t.push_var(ids[0], None, false);
                let b = t.push_var(ids[1], None, false);
                t.intern(TypeNode::Fn(a, if same { a } else { b }))
            })
        };
        assert_eq!(arrow([5, 3], false), arrow([1, 9], false));
        assert_ne!(arrow([5, 3], false), arrow([5, 3], true));
        // A shared inner node with a variable: `a -> (b -> a)` against `a -> (b -> c)`.
        let nested = |close: bool| {
            digest_of(|t, _| {
                let a = t.push_var(0, None, false);
                let b = t.push_var(1, None, false);
                let c = t.push_var(2, None, false);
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
                let int = t.push_var(0, None, false);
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
    fn a_type_past_the_digest_cap_says_so() {
        use elmx_ir::TypeNode;
        let wide = |n: u32| {
            digest_of(|t, _| {
                let mut ty = t.push_var(0, None, false);
                for i in 1..n {
                    let v = t.push_var(i, None, false);
                    ty = t.intern(TypeNode::Fn(v, ty));
                }
                ty
            })
        };
        assert!(wide(100).is_some());
        assert!(wide(DIGEST_NODES as u32 + 1).is_none());
    }

    #[test]
    fn the_cap_does_not_depend_on_entry_order() {
        use elmx_ir::TypeNode;
        // A deep variable-free spine under a variable, digested after or without its spine.
        let mut table = TypeTable::from_distinct(Vec::new());
        let interner = Interner::new();
        let mut spine = table.intern(TypeNode::Unit);
        for _ in 0..DIGEST_NODES * 2 {
            spine = table.intern(TypeNode::Fn(spine, spine));
        }
        let v = table.push_var(0, None, false);
        let top = table.intern(TypeNode::Fn(v, spine));
        let alone = Types::new(&table, &interner).digest(top);
        let mut types = Types::new(&table, &interner);
        types.digest(spine);
        assert_eq!(types.digest(top), alone);
        assert!(alone.is_some());
    }

    /// A project whose root `Main` imports `Dep`, a dependency with a type error, and has a
    /// module of the dependency's exposed name `Shadow`.
    fn with_dependency() -> Project {
        let mut p = project("module Main exposing (..)\n\nimport Dep\n\nmain = Dep.x\n");
        let source = |name: &str, text: &str| elmx_driver::ModuleSource {
            name: name.into(),
            bytes: text.as_bytes().to_vec(),
            in_source_dir: true,
        };
        let deps = p.packages[p.root].direct_deps.clone();
        p.packages.push(elmx_driver::Package {
            name: "author/dep".into(),
            direct_deps: deps,
            exposed: vec!["Dep".into(), "Shadow".into()],
            kernel_modules: Vec::new(),
            modules: vec![
                source("Dep", "module Dep exposing (x)\n\nx : Int\nx = \"one\"\n"),
                source("Shadow", "module Shadow exposing (y)\n\ny = 1\n"),
            ],
            ..elmx_driver::Package::default()
        });
        let dep = p.packages.len() - 1;
        let root = p.root;
        p.packages[root].direct_deps.push(dep);
        p.packages[root].modules.push(source("Shadow", "module Shadow exposing (z)\n\nz = 2\n"));
        p
    }

    #[test]
    fn dependencies_and_shadowing_are_recorded() {
        let e = record(&with_dependency(), &options(None)).expect("records");
        let of = |module: &'static str| e.iter().filter(move |x| x.module == module);
        assert!(of("author/dep/Dep").any(|x| x.key.starts_with("diag error types ")), "{e:#?}");
        let shadow = of("app/Shadow").find(|x| x.key == "verdict").expect("verdict");
        assert_eq!(shadow.value, "blocked shadowed-by author/dep");
    }

    #[test]
    fn a_verdict_with_no_reason_is_found() {
        let mut result = check(&project(PROGRAM), &options(None));
        let main = &mut result.modules[0];
        assert!(main.verdict != Verdict::Accept && !unexplained(main));
        main.diagnostics.clear();
        assert!(unexplained(main));
        // A shadowed module has nothing to say.
        let result = check(&with_dependency(), &options(None));
        let shadow = result.modules.iter().find(|m| m.shadowed_by.is_some()).expect("Shadow");
        assert!(shadow.diagnostics.is_empty() && !unexplained(shadow));
    }

    #[test]
    fn nothing_is_merged() {
        // One entry per expression, whatever their keys: equal keys are a multiset.
        let p = project(PROGRAM);
        let result = check(&p, &Options { retain: Retain::TypedIr, ..options(None) });
        let (outcome, listing) = outcome_entries(&p, &result);
        let e = entries(&p, &result, &listing, outcome);
        let m = result.modules.iter().find(|m| m.package == p.root).expect("Main");
        let exprs = m.typed.as_ref().expect("typed").hir.exprs.len();
        assert_eq!(e.iter().filter(|x| x.key.starts_with("expr ")).count(), exprs);
        assert!(e.windows(2).all(|w| w[0] <= w[1]), "sorted");
    }

    #[test]
    fn a_retention_difference_is_found() {
        let p = project(PROGRAM);
        let full =
            outcome_entries(&p, &check(&p, &Options { retain: Retain::TypedIr, ..options(None) }))
                .0;
        let mut lean = outcome_entries(&p, &check(&p, &options(None))).0;
        assert_eq!(first_difference(&full, &lean), None);
        lean[0].value.push('!');
        assert!(first_difference(&full, &lean).is_some_and(|d| d.contains("against")));
        lean[0].value.pop();
        lean.pop();
        assert!(first_difference(&full, &lean).is_some_and(|d| d.contains("entries against")));
    }
}
