//! nuni's side of a parity comparison: converting nuni's results into parity terms.

use std::collections::BTreeMap;

use nuni_base::Interner;
use nuni_driver::ModuleOutcome;
use nuni_ir::{TypeId, TypeNode, TypeTable};

use crate::normtype::{RawType, normalize};

/// The most nodes [`to_raw`] expands: a shared type can be exponential as a tree. A larger
/// type becomes the marker `nuni:Internal.TooLarge`, which never matches the oracle.
pub const RAW_NODE_LIMIT: usize = 1_000_000;

/// Converts a type of nuni's table to a [`RawType`]. Variables are named by identity and
/// class (`number<id>`, `t<id>`), so normalization renumbers them in Gate B's canonical way.
pub fn to_raw(table: &TypeTable, ty: TypeId, interner: &Interner, depth: u32) -> RawType {
    let mut budget = RAW_NODE_LIMIT;
    to_raw_in(table, ty, interner, depth, &mut budget)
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
    match table.get(ty) {
        TypeNode::Var { id, class, .. } => {
            RawType::Var(format!("{}{id}", class.map_or("t", |c| c.name())))
        }
        // An alias prints as its expansion (the last element), as the oracle's types do.
        // An alias prints as its expansion, as the oracle's (expanded) types do.
        TypeNode::Alias(a) => go(a.actual, budget),
        TypeNode::App(c, args) => {
            let name = format!(
                "{}/{}:{}.{}",
                interner.resolve(c.author),
                interner.resolve(c.project),
                interner.resolve(c.module),
                interner.resolve(c.name)
            );
            RawType::Con(name, args.iter().map(|a| go(*a, budget)).collect())
        }
        TypeNode::Fn(a, b) => {
            let a = go(*a, budget);
            RawType::Fn(Box::new(a), Box::new(go(*b, budget)))
        }
        TypeNode::Unit => RawType::Unit,
        TypeNode::Tuple(xs) => RawType::Tuple(xs.iter().map(|x| go(*x, budget)).collect()),
        TypeNode::Record(r) => {
            let (fields, ext) = (&r.fields, r.ext);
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
        TypeNode::Error => RawType::Con("nuni:Internal.Error".into(), Vec::new()),
    }
}

/// The normalized type of every top-level definition of a module, by name.
pub fn module_types(m: &ModuleOutcome, interner: &Interner) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(typed) = &m.typed else { return out };
    for (i, def) in typed.hir.defs.iter_enumerated() {
        let raw = to_raw(&typed.types, typed.def_scheme[i].ty, interner, 0);
        out.insert(interner.resolve(def.name).to_owned(), normalize(&raw).to_string());
    }
    out
}
