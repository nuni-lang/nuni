//! Elm 0.19.1's checks on `main` (`Optimize/Module.hs`, `addDecls` and `addDefHelp`), parity
//! scaffolding deleted with it: a module's `main` is a `VirtualDom.Node`, or a
//! `Platform.Program` whose flags JSON can carry, and is not in a recursive group.

use nuni_base::{Diagnostic, FileId, Interner, Phase, Span, Symbol, codes};
use nuni_ir::elm_compat::{named, payload_ok};
use nuni_ir::{DefIndex, TypeView, TypedIr};

/// The `main` diagnostics of a module: one per definition named `main` that is not one
/// (more than one only beside a Names error, as when a broken file repeats it). A `main`
/// whose type holds the poison type passes: its error is reported where it arose.
pub(crate) fn check_main(
    typed: &TypedIr,
    file: FileId,
    interner: &Interner,
    tainted: &[bool],
) -> Vec<Diagnostic> {
    let hir = &typed.hir;
    let mains = hir.defs.iter_enumerated().filter(|(_, d)| d.name == Symbol::MAIN);
    mains.filter_map(|(d, _)| check(typed, d, file, interner, tainted)).collect()
}

/// The diagnostic of definition `d`, named `main`, if it is not a valid one.
fn check(
    typed: &TypedIr,
    d: DefIndex,
    file: FileId,
    interner: &Interner,
    tainted: &[bool],
) -> Option<Diagnostic> {
    let hir = &typed.hir;
    let at = hir.defs[d].name_span;
    let error = |code, msg: String| {
        Some(Diagnostic::error(Phase::Main, code, Span::new(file, at.0, at.1), msg))
    };
    if hir.recursive(d) {
        return error(codes::BAD_MAIN, "`main` cannot be defined in terms of itself".into());
    }
    let table = &typed.types;
    let ty = typed.def_scheme[d].ty;
    if tainted[ty.0 as usize] {
        return None;
    }
    let mut t = ty;
    while let TypeView::Alias { actual, .. } = table.view(t) {
        t = actual;
    }
    match table.view(t) {
        TypeView::App(c, [_])
            if named(interner, c, ["elm", "virtual-dom", "VirtualDom", "Node"]) =>
        {
            None
        }
        TypeView::App(c, [flags, _, _])
            if named(interner, c, ["elm", "core", "Platform", "Program"]) =>
        {
            match payload_ok(table, interner, *flags) {
                Ok(()) => None,
                Err(why) => error(codes::BAD_FLAGS, format!("`main`'s flags: {why}")),
            }
        }
        _ => {
            let shown = nuni_ir::display_type(table, ty, interner);
            error(
                codes::BAD_MAIN_TYPE,
                format!(
                    "`main` must be an `Html msg` or a `Program flags model msg`, not `{shown}`"
                ),
            )
        }
    }
}
