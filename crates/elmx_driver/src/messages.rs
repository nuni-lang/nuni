//! The wording of the driver's notes (D23: a phase crate owns its texts), one function per
//! note; [`crate::decide::notes`] places them. Elm names one import cycle per build ("Your
//! module imports form a cycle:", `builder/src/Reporting/Exit.hs:1870`) and says nothing about
//! a blocked module. Each text is one line whose size does not depend on the graph: a cycle
//! is described by its size and the next module, never by its path.

/// `IMPORT_CYCLE`, on an import of `next`, a module of the importer's own cycle of `size`
/// modules.
pub(crate) fn import_cycle(size: u32, next: &str) -> String {
    if size == 1 {
        "this module imports itself".to_owned()
    } else {
        format!("this import is part of an import cycle of {size} modules, through `{next}`")
    }
}

/// `BLOCKED_BY`, on an import of `failed`, a module that did not finish `Accept`.
pub(crate) fn blocked_by(failed: &str) -> String {
    format!("`{failed}` has problems, so this module is not checked")
}

/// `DEBUG_IN_PACKAGE`, on a use of `Debug` in a package of somebody else's.
pub(crate) const DEBUG_IN_PACKAGE: &str =
    "a package cannot use `Debug`: it is for a program while it is being written";
