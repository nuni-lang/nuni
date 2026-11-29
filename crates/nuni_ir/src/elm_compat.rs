//! Elm 0.19.1 rules over types that exist only for parity (architecture: Non-goals, parity
//! scaffolding), deleted with it: what a port or `main`'s flags may carry
//! (`Canonicalize/Effects.hs`, `checkPayload`), and the canonical names those rules compare.

use nuni_base::Interner;

use crate::{TyCon, TypeId, TypeNode, TypeTable, TypeView};

/// Whether `c` is the type `[author, project, module, name]`: full canonical names, as Elm
/// compares them (`ModuleName.basics`, `jsonEncode`, …).
pub fn named(interner: &Interner, c: TyCon, [author, project, module, name]: [&str; 4]) -> bool {
    let text = |s| interner.resolve(s);
    text(c.author) == author
        && text(c.project) == project
        && text(c.module) == module
        && text(c.name) == name
}

/// Whether JSON can carry `t` (`checkPayload`), with the reason it cannot.
pub fn payload_ok(table: &TypeTable, interner: &Interner, t: TypeId) -> Result<(), &'static str> {
    let mut t = t;
    while let TypeView::Alias { actual, .. } = table.view(t) {
        t = actual;
    }
    match table.view(t).to_node() {
        TypeNode::App(c, args) => {
            let core = |module, name| named(interner, c, ["elm", "core", module, name]);
            let ok0 = named(interner, c, ["elm", "json", "Json.Encode", "Value"])
                || core("String", "String")
                || core("Basics", "Int")
                || core("Basics", "Float")
                || core("Basics", "Bool");
            let ok1 = core("List", "List") || core("Maybe", "Maybe") || core("Array", "Array");
            match args.as_slice() {
                [] if ok0 => Ok(()),
                [a] if ok1 => payload_ok(table, interner, *a),
                _ => Err("JSON cannot carry this type"),
            }
        }
        TypeNode::Unit => Ok(()),
        TypeNode::Tuple(xs) => xs.iter().try_for_each(|&x| payload_ok(table, interner, x)),
        TypeNode::Var { .. } => Err("JSON cannot carry a type variable"),
        TypeNode::Fn(..) => Err("JSON cannot carry a function"),
        TypeNode::Record(r) if r.ext.is_some() || r.written_ext => {
            Err("JSON cannot carry an extensible record")
        }
        TypeNode::Record(r) => {
            r.fields.iter().try_for_each(|&(_, x)| payload_ok(table, interner, x))
        }
        TypeNode::Alias(_) | TypeNode::Error => Ok(()),
    }
}
