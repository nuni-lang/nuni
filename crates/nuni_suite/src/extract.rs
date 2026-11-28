//! Type and resolution-digest extraction: nuni's results in the terms tests compare (normalized
//! types per definition, digests per definition), for the suite and the parity harness alike.

use std::collections::BTreeMap;

use nuni_base::Interner;
use nuni_driver::ModuleOutcome;
use nuni_ir::{ExprId, ExprKind, Hir, TypeId, TypeTable, TypeView};

use crate::normtype::{RawType, normalize};

/// The most nodes [`to_raw`] expands: a shared type can be exponential as a tree. A larger
/// type becomes the marker `nuni:Internal.TooLarge`, which never matches the oracle.
const RAW_NODE_LIMIT: usize = 1_000_000;

/// Converts a type of nuni's table to a [`RawType`]. Variables are named by identity and
/// class (`number<id>`, `t<id>`), so normalization renumbers them in Gate B's canonical way.
fn to_raw(table: &TypeTable, ty: TypeId, interner: &Interner) -> RawType {
    let mut budget = RAW_NODE_LIMIT;
    to_raw_in(table, ty, interner, 0, &mut budget)
}

fn to_raw_in(
    table: &TypeTable,
    ty: TypeId,
    interner: &Interner,
    depth: u32,
    budget: &mut usize,
) -> RawType {
    if depth > 10_000 || *budget == 0 {
        return RawType::Con("nuni:Internal.TooLarge".into(), Vec::new());
    }
    *budget -= 1;
    let go = |t: TypeId, budget: &mut usize| to_raw_in(table, t, interner, depth + 1, budget);
    match table.view(ty) {
        TypeView::Var { id, class, .. } => {
            RawType::Var(format!("{}{id}", class.map_or("t", |c| c.name())))
        }
        // An alias prints as its expansion, as the oracle's (expanded) types do.
        TypeView::Alias { actual, .. } => go(actual, budget),
        TypeView::App(c, args) => {
            let name = format!(
                "{}:{}.{}",
                package_name(interner.resolve(c.author), interner.resolve(c.project)),
                interner.resolve(c.module),
                interner.resolve(c.name)
            );
            RawType::Con(name, args.iter().map(|a| go(*a, budget)).collect())
        }
        TypeView::Fn(a, b) => {
            let a = go(a, budget);
            RawType::Fn(Box::new(a), Box::new(go(b, budget)))
        }
        TypeView::Unit => RawType::Unit,
        TypeView::Tuple(xs) => RawType::Tuple(xs.iter().map(|x| go(*x, budget)).collect()),
        TypeView::Record { fields, ext, .. } => {
            let ext = ext.map(|e| match go(e, budget) {
                RawType::Var(v) => v,
                _ => "nuni:Internal.BadExtension".into(),
            });
            let fields = fields
                .iter()
                .map(|(f, t)| (interner.resolve(*f).to_owned(), go(*t, budget)))
                .collect();
            RawType::Record(ext, fields)
        }
        TypeView::Error => RawType::Con("nuni:Internal.Error".into(), Vec::new()),
    }
}

/// The normalized type of every top-level value of a module, by name: definitions, ports and
/// an effect manager's generated `command` / `subscription` (all in Elm's `.elmi`).
pub fn module_types(m: &ModuleOutcome, interner: &Interner) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(typed) = &m.typed else { return out };
    let named =
        typed.hir.defs.iter_enumerated().map(|(i, d)| (d.name, typed.def_scheme[i])).chain(
            typed.hir.other_values.iter().zip(&typed.other_scheme).map(|(o, &s)| (o.name, s)),
        );
    for (name, scheme) in named {
        let raw = to_raw(&typed.types, scheme.ty, interner);
        out.insert(interner.resolve(name).to_owned(), normalize(&raw).to_string());
    }
    out
}

/// Check R on nuni's side: each value definition's resolution digest, `G ; O` (architecture:
/// Data formats, "Check R"). `G` is the sorted set of globals its expression references,
/// without itself: values, ports, effect functions, constructors and record-alias
/// constructors used as values (`True`/`False` are literals; patterns, kernel values and
/// locals are not globals), each `pkg:Module.name`. `O` is the sorted multiset of operator
/// trees: one per call of an operator's function (any analyzed interface's binops, and
/// `Basics.negate` for `-e`) that is not a direct argument of another such call, printed
/// `callee(arg,…)` with nested trees and `_` for other arguments. Walks are iterative.
pub fn module_digests(
    m: &ModuleOutcome,
    result: &nuni_driver::ProjectResult,
) -> BTreeMap<String, String> {
    use nuni_base::ModuleId;
    use nuni_ir::{GlobalRef, ItemKind, ItemRef};
    use std::collections::{BTreeSet, HashSet};

    let mut out = BTreeMap::new();
    let Some(typed) = &m.typed else { return out };
    let hir = &typed.hir;
    let interner = &result.interner;
    let text = |s| interner.resolve(s);
    let pkg_of = |c: &nuni_ir::ModuleName| package_name(text(c.author), text(c.project));
    let name_of = |g: GlobalRef| -> Option<String> {
        let iface = result.interfaces.get(g.module.0 as usize)?;
        let canonical = &iface.canonical;
        let i = g.item.index() as usize;
        let name = match g.item.kind() {
            ItemKind::Value => iface.values.get(i)?.name,
            ItemKind::Ctor => iface.ctors.get(i)?.name,
            ItemKind::Alias => iface.aliases.get(i)?.name,
            ItemKind::Union => return None,
        };
        let module = text(canonical.module);
        let pkg = pkg_of(canonical);
        // `True` and `False` are `Bool` literals in Elm's output.
        if g.item.kind() == ItemKind::Ctor && pkg == "elm/core" && module == "Basics" {
            let n = text(name);
            if n == "True" || n == "False" {
                return None;
            }
        }
        Some(format!("{pkg}:{module}.{}", text(name)))
    };
    let targets: HashSet<GlobalRef> = result
        .interfaces
        .iter()
        .enumerate()
        .flat_map(|(i, iface)| {
            iface.binops.iter().map(move |b| GlobalRef {
                module: ModuleId(i as u32),
                item: ItemRef::new(ItemKind::Value, b.func),
            })
        })
        .collect();
    const NEGATE: &str = "elm/core:Basics.negate";
    // An operator call: its callee's name and its arguments.
    let op_call = |e: ExprId| -> Option<(String, Vec<ExprId>)> {
        match hir.exprs[e] {
            ExprKind::Call { func, args } => match hir.exprs[func] {
                // `negate x` written as a call is an operator call too, as on the oracle side.
                ExprKind::Global(g) => {
                    let name = name_of(g)?;
                    (targets.contains(&g) || name == NEGATE)
                        .then(|| (name, hir.extra(args).iter().map(|&a| ExprId(a)).collect()))
                }
                _ => None,
            },
            ExprKind::Negate(x) => Some((NEGATE.to_owned(), vec![x])),
            _ => None,
        }
    };
    let children = |e: ExprId, out: &mut Vec<ExprId>| expr_children(hir, e, out);
    // A tree, printed iteratively: frames of (callee, arguments, next argument).
    let tree = |root: ExprId| -> String {
        let mut s = String::new();
        let mut stack: Vec<(Vec<ExprId>, usize)> = Vec::new();
        let (callee, args) = op_call(root).expect("an operator call");
        s.push_str(&callee);
        s.push('(');
        stack.push((args, 0));
        while let Some((args, k)) = stack.last_mut() {
            if *k == args.len() {
                s.push(')');
                stack.pop();
                continue;
            }
            if *k > 0 {
                s.push(',');
            }
            let a = args[*k];
            *k += 1;
            match op_call(a) {
                Some((callee, inner)) => {
                    s.push_str(&callee);
                    s.push('(');
                    stack.push((inner, 0));
                }
                None => s.push('_'),
            }
        }
        s
    };
    for (i, def) in hir.defs.iter_enumerated() {
        let me = GlobalRef { module: m.id, item: ItemRef::new(ItemKind::Value, i.0) };
        let mut globals: BTreeSet<String> = BTreeSet::new();
        let mut trees: Vec<String> = Vec::new();
        // (expression, whether it is a direct argument of an operator call)
        let mut stack = vec![(def.body, false)];
        let mut kids = Vec::new();
        while let Some((e, in_op)) = stack.pop() {
            let op = op_call(e);
            if op.is_some() && !in_op {
                trees.push(tree(e));
            }
            match hir.exprs[e] {
                ExprKind::Global(g) if g != me => {
                    if let Some(n) = name_of(g) {
                        globals.insert(n);
                    }
                }
                ExprKind::Negate(_) => {
                    globals.insert(NEGATE.to_owned());
                }
                _ => {}
            }
            kids.clear();
            children(e, &mut kids);
            let args: Vec<ExprId> = op.map(|(_, a)| a).unwrap_or_default();
            for &k in &kids {
                stack.push((k, args.contains(&k)));
            }
        }
        trees.sort();
        // Without itself, also when it is named through `-e` (`Basics.negate n = -n`).
        if let Some(me) = name_of(me) {
            globals.remove(&me);
        }
        let g: Vec<String> = globals.into_iter().collect();
        out.insert(text(def.name).to_owned(), format!("{} ; {}", g.join(","), trees.join(" ")));
    }
    out
}

/// A package's name as the oracle prints it: an application (nuni's `author/project`
/// placeholder) is `app`.
fn package_name(author: &str, project: &str) -> String {
    if author == "author" && project == "project" {
        "app".to_owned()
    } else {
        format!("{author}/{project}")
    }
}

/// Appends an expression's direct subexpressions to `out` (a `let`'s definitions' bodies and
/// its body; a `case`'s scrutinee and branch bodies; a record's or update's field values).
pub fn expr_children(hir: &Hir, e: ExprId, out: &mut Vec<ExprId>) {
    match hir.exprs[e] {
        ExprKind::Lambda { body, .. } => out.push(body),
        ExprKind::Call { func, args } => {
            out.push(func);
            out.extend(hir.extra(args).iter().map(|&a| ExprId(a)));
        }
        ExprKind::Negate(x) => out.push(x),
        ExprKind::List(r) | ExprKind::Tuple(r) => {
            out.extend(hir.extra(r).iter().map(|&a| ExprId(a)))
        }
        ExprKind::If { branches, otherwise } => {
            out.extend(hir.extra(branches).iter().map(|&a| ExprId(a)));
            out.push(otherwise);
        }
        ExprKind::Let { defs, body } => {
            out.extend(hir.extra(defs).iter().map(|&d| hir.let_defs[nuni_ir::LetDefId(d)].body));
            out.push(body);
        }
        ExprKind::Case { scrutinee, branches } => {
            out.push(scrutinee);
            out.extend(hir.extra(branches).chunks(2).map(|p| ExprId(p[1])));
        }
        ExprKind::Access { record, .. } => out.push(record),
        ExprKind::Update { record, fields } => {
            out.push(record);
            out.extend(hir.extra(fields).chunks(2).map(|p| ExprId(p[1])));
        }
        ExprKind::Record(r) => out.extend(hir.extra(r).chunks(2).map(|p| ExprId(p[1]))),
        _ => {}
    }
}
