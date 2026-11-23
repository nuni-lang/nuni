//! Semantic analysis of one module: canonicalization, type inference and interface
//! extraction. Pure: no IO, and other modules are seen only through their interfaces.
//!
//! [`analyze`] always produces an interface and a typed IR, even for a broken module:
//! erroneous parts carry the poison type, so dependents can keep checking (I6).

pub mod canon;
pub mod infer;

use std::sync::Arc;

use nuni_base::{Diagnostic, FileId, Interner, ModuleId};
use nuni_ir::{DefIndex, IValue, Interface, ItemKind, ItemRef, TypedIr};
use nuni_syntax::SyntaxTree;

/// What [`analyze`] reads.
pub struct ModuleInput<'a> {
    /// The module's session ID.
    pub module: ModuleId,
    /// Its file, for spans.
    pub file: FileId,
    /// The parsed tree, with name symbols remapped to session IDs.
    pub tree: &'a SyntaxTree,
    /// The session interner (read-only).
    pub interner: &'a Interner,
}

/// What [`analyze`] produces.
#[derive(Debug)]
pub struct ModuleOutput {
    /// The interface importers see.
    pub interface: Arc<Interface>,
    /// The typed IR.
    pub typed: TypedIr,
    /// Names and Types diagnostics (and Syntax ones Elm reports late, such as annotation
    /// name mismatches).
    pub diagnostics: Vec<Diagnostic>,
}

/// Canonicalizes, infers and extracts the interface of one module.
pub fn analyze(input: &ModuleInput<'_>) -> ModuleOutput {
    let c = canon::Canon {
        module: input.module,
        file: input.file,
        tree: input.tree,
        interner: input.interner,
    };
    let (hir, mut diagnostics) = canon::canonicalize(&c);
    let (typed, type_diags) = infer::infer(hir, input.file, input.interner);
    diagnostics.extend(type_diags);
    let interface = interface(input, &typed);
    ModuleOutput { interface: Arc::new(interface), typed, diagnostics }
}

fn interface(input: &ModuleInput<'_>, typed: &TypedIr) -> Interface {
    let values: Vec<IValue> = typed
        .hir
        .defs
        .iter_enumerated()
        .map(|(i, d): (DefIndex, _)| IValue {
            name: d.name,
            scheme: typed.def_scheme[i].clone(),
            exposed: d.exposed,
        })
        .collect();
    let mut by_name: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(i, v)| (v.name, ItemRef::new(ItemKind::Value, i as u32)))
        .collect();
    by_name.sort_by_key(|(s, r)| (*s, r.index()));
    Interface { module: input.module, values, by_name, types: Arc::new(typed.types.clone()) }
}
