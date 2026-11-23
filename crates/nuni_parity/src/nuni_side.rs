//! nuni's side of a parity comparison: converting nuni's results into parity terms.

use std::collections::BTreeMap;

use nuni_base::Interner;
use nuni_driver::ModuleOutcome;
use nuni_ir::{TypeId, TypeNode, TypeTable};

use crate::normtype::{RawType, normalize};

/// Converts a type of nuni's table to a [`RawType`]. Variables are named by identity and
/// class (`number<id>`, `t<id>`), so normalization renumbers them in Gate B's canonical way.
pub fn to_raw(table: &TypeTable, ty: TypeId, interner: &Interner, depth: u32) -> RawType {
    if depth > 10_000 {
        return RawType::Con("nuni:Internal.TooDeep".into(), Vec::new());
    }
    match table.get(ty) {
        TypeNode::Var { id, class, .. } => {
            RawType::Var(format!("{}{id}", class.map_or("t", |c| c.name())))
        }
        TypeNode::Con(c, args) => {
            let name = format!(
                "{}/{}:{}.{}",
                interner.resolve(c.author),
                interner.resolve(c.project),
                interner.resolve(c.module),
                interner.resolve(c.name)
            );
            RawType::Con(
                name,
                args.iter().map(|a| to_raw(table, *a, interner, depth + 1)).collect(),
            )
        }
        TypeNode::Fn(a, b) => RawType::Fn(
            Box::new(to_raw(table, *a, interner, depth + 1)),
            Box::new(to_raw(table, *b, interner, depth + 1)),
        ),
        TypeNode::Unit => RawType::Unit,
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
