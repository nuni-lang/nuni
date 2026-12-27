//! The checks on `main`: its type, its aliases expanded, is a `Task String ()` or a `String`, and a
//! `String` is not in a recursive group.

use nuni_base::{Diagnostic, FileId, Interner, Phase, Symbol, codes};
use nuni_ir::{DefIndex, GlobalRef, TyCon, TypeView, TypedIr};

use crate::messages;

/// The `main` diagnostics of a module: one per definition named `main` that is not one
/// (more than one only beside a Names error, as when a broken file repeats it). A `main`
/// whose type holds the poison type passes: its error is reported where it arose. `num` is the
/// class of numbers, if the module sees it, and `named` whether the module is `Main`: elsewhere a
/// function is one like any other.
pub(crate) fn check_main(
    typed: &TypedIr,
    file: FileId,
    interner: &Interner,
    tainted: &[bool],
    num: Option<GlobalRef>,
    earlier_errors: bool,
    named: bool,
) -> Vec<Diagnostic> {
    let hir = &typed.hir;
    let is_function = |d| matches!(typed.types.view(typed.types.unalias(typed.def_scheme[d].ty)), TypeView::Fn(..));
    let mains = (hir.defs.iter_enumerated())
        .filter(|&(d, def)| def.name == Symbol::MAIN && (named || !is_function(d)));
    mains.filter_map(|(d, _)| check(typed, d, file, interner, tainted, num, earlier_errors)).collect()
}

/// The diagnostic of definition `d`, named `main`, if it is not a valid one: recursion first,
/// then the type.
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
    let string = |t| matches!(table.view(table.unalias(t)), TypeView::App(TyCon::STRING, []));
    // A task may repeat itself.
    if let TypeView::App(TyCon::TASK, [x, a]) = table.view(table.unalias(ty))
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
    let is_number = matches!(table.view(ty), TypeView::Var { .. })
        && typed.context(typed.def_scheme[d]).iter().any(|p| Some(p.class) == num);
    let shown = (!is_number).then(|| messages::show_type(table, ty, interner));
    error(codes::BAD_MAIN_TYPE, messages::bad_main_type(shown.as_deref()))
}
