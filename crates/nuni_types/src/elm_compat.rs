//! Elm 0.19.1's checks on `main`, parity scaffolding deleted with it: a module's `main` is
//! not in a recursive group (`Optimize/Module.hs:188` `addDecls`, `:207` `findMain`), and its
//! type, its aliases expanded, is a `VirtualDom.Node` or a `Platform.Program` whose flags JSON
//! can carry (`:245` `addDefHelp`; `Canonicalize/Effects.hs:160` `checkPayload`).

use nuni_base::{Diagnostic, FileId, Interner, Phase, Symbol, codes};
use nuni_ir::elm_compat::{named, payload_ok};
use nuni_ir::{DefIndex, GlobalRef, TypeView, TypedIr};

use crate::messages;

/// The `main` diagnostics of a module: one per definition named `main` that is not one
/// (more than one only beside a Names error, as when a broken file repeats it). A `main`
/// whose type holds the poison type passes: its error is reported where it arose. `num` is the
/// class of numbers, if the module sees it.
pub(crate) fn check_main(
    typed: &TypedIr,
    file: FileId,
    interner: &Interner,
    tainted: &[bool],
    num: Option<GlobalRef>,
    earlier_errors: bool,
) -> Vec<Diagnostic> {
    let hir = &typed.hir;
    let mains = hir.defs.iter_enumerated().filter(|(_, d)| d.name == Symbol::MAIN);
    mains.filter_map(|(d, _)| check(typed, d, file, interner, tainted, num, earlier_errors)).collect()
}

/// The diagnostic of definition `d`, named `main`, if it is not a valid one: recursion first,
/// then the type, as `addDecls` reaches `addDefHelp`.
fn check(
    typed: &TypedIr,
    d: DefIndex,
    file: FileId,
    interner: &Interner,
    tainted: &[bool],
    num: Option<GlobalRef>,
    earlier_errors: bool,
) -> Option<Diagnostic> {
    let hir = &typed.hir;
    let at = hir.defs[d].name_span;
    let error =
        |code, msg: String| Some(Diagnostic::error(Phase::Main, code, at.in_file(file), msg));
    let table = &typed.types;
    let ty = typed.def_scheme[d].ty;
    let string = |t| matches!(table.view(table.unalias(t)),
        TypeView::App(c, []) if named(interner, c, ["elm", "core", "String", "String"]));
    // What nuni runs, and Elm does not know: a task, which may repeat itself.
    if let TypeView::App(c, [x, a]) = table.view(table.unalias(ty))
        && named(interner, c, ["elm", "core", "Host", "Task"])
    {
        // Match the backend's instantiation of Task String (). The same variable
        // cannot occupy both slots, and a type with a context is not run at one.
        let error_ty = table.view(table.unalias(*x));
        let result_ty = table.view(table.unalias(*a));
        let shared = matches!((error_ty, result_ty),
            (TypeView::Var { id: l, .. }, TypeView::Var { id: r, .. }) if l == r);
        if !shared
            && (string(*x)
                || matches!(error_ty, TypeView::Var { .. }))
            && matches!(result_ty, TypeView::Unit | TypeView::Var { .. })
            && typed.def_scheme[d].context.len == 0
        {
            return None;
        }
    }
    if hir.recursive(d) {
        return error(codes::BAD_MAIN, messages::RECURSIVE_MAIN.into());
    }
    if tainted[ty.0 as usize] || string(ty) {
        return None;
    }
    // Nothing is known of it, which is likely due to what else is wrong.
    if earlier_errors && matches!(table.view(ty), TypeView::Var { .. }) {
        return None;
    }
    match table.view(table.unalias(ty)) {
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
                Err(why) => error(codes::BAD_FLAGS, messages::bad_flags(why)),
            }
        }
        _ => {
            let is_number = matches!(table.view(ty), TypeView::Var { .. })
                && typed.context(typed.def_scheme[d]).iter().any(|p| Some(p.class) == num);
            let shown = (!is_number).then(|| messages::show_type(table, ty, interner));
            error(codes::BAD_MAIN_TYPE, messages::bad_main_type(shown.as_deref()))
        }
    }
}
