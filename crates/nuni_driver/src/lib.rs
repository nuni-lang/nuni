//! The driver: a pure function from an in-memory [`Project`] to per-module results.
//!
//! It touches no filesystem, network or `elm.json` (that is `nuni_elm_project`'s job). The
//! pipeline (architecture: Concurrency model):
//!
//! 1. **Phase 1:** lex and parse every file, interning names into file-local tables.
//! 2. **Phase 2 (serial):** merge the local tables into the session interner in sorted
//!    (package, module) order, so symbol IDs are deterministic, and rewrite each tree's name
//!    symbols to session IDs.
//! 3. **Phase 3:** analyze each module, under `catch_unwind`: a panic becomes an `Internal`
//!    verdict instead of aborting the check.
//!
//! In milestone 1 all three phases run serially on one thread spawned with a 64 MiB stack;
//! imports and the parallel scheduler come in milestone 3. Results are sorted by module and
//! each module's diagnostics by (span, phase, code, message), so output never depends on
//! scheduling (I8).

use std::panic::{AssertUnwindSafe, catch_unwind};

use nuni_base::{DiagKind, Diagnostic, FileId, Interner, LineIndex, ModuleId, Phase, Span, codes};
use nuni_ir::TypedIr;
use nuni_syntax::{SourceText, SyntaxKind, SyntaxTree};

/// One module's source.
#[derive(Clone, Debug)]
pub struct ModuleSource {
    /// The dotted module name its path implies (`src/A/B.elm` is `A.B`).
    pub name: String,
    /// The file's bytes.
    pub bytes: Vec<u8>,
    /// Whether the file was found in a source directory, as every module of a project is.
    /// Such a module must have a `module` header naming it. A file checked on its own
    /// (`nuni dump`) need not: Elm 0.19.1 accepts a headerless file outside the source
    /// directories as `Main` (`builder/src/Build.hs`: `LInside` modules go through
    /// `crawlModule`, which rejects a missing name; `LOutside` roots do not).
    pub in_source_dir: bool,
}

/// A package (or the root application) and its modules.
#[derive(Clone, Debug, Default)]
pub struct Package {
    /// `author/project`, or the application's name.
    pub name: String,
    /// Indices of the packages it depends on directly.
    pub direct_deps: Vec<usize>,
    /// Modules it exposes to its dependents.
    pub exposed: Vec<String>,
    /// Modules for which a kernel `.js` file exists (`Elm.Kernel.*` imports).
    pub kernel_modules: Vec<String>,
    /// Its modules.
    pub modules: Vec<ModuleSource>,
}

/// Everything to check.
#[derive(Clone, Debug, Default)]
pub struct Project {
    /// All packages; the root is one of them.
    pub packages: Vec<Package>,
    /// The index of the root application or package.
    pub root: usize,
}

/// What to keep after a module is analyzed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Retain {
    /// Only interfaces and diagnostics (`check`; bounds memory).
    InterfacesOnly,
    /// Also the typed IR (`dump`, the parity harness).
    TypedIr,
}

/// Options for [`check`].
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Worker threads (milestone 1 uses one regardless).
    pub threads: usize,
    /// What to keep.
    pub retain: Retain,
    /// The I12 test mode: a seeded interner (see `nuni_base::Interner::with_seed`).
    pub interner_seed: Option<u64>,
}

impl Default for Options {
    fn default() -> Self {
        Options { threads: 1, retain: Retain::InterfacesOnly, interner_seed: None }
    }
}

/// A module's verdict.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// No errors.
    Accept,
    /// Rejected; the phase that decides it (see [`verdict`]).
    Reject(Phase),
    /// A transitive import was rejected.
    Blocked,
    /// A member of an import cycle.
    ProjectError,
    /// A resource limit fired.
    Limit,
    /// A caught panic: always a nuni bug.
    Internal,
}

/// One module's result.
#[derive(Debug)]
pub struct ModuleOutcome {
    /// The package index.
    pub package: usize,
    /// The module name.
    pub name: String,
    /// The file ID its spans use.
    pub file: FileId,
    /// The verdict.
    pub verdict: Verdict,
    /// Diagnostics, sorted.
    pub diagnostics: Vec<Diagnostic>,
    /// The typed IR, with [`Retain::TypedIr`].
    pub typed: Option<TypedIr>,
    /// The source text (for spans and the line index).
    pub source: SourceText,
    /// The line index.
    pub line_index: LineIndex,
    /// The tree, with [`Retain::TypedIr`] (`dump cst`).
    pub tree: Option<SyntaxTree>,
}

/// The result of [`check`].
#[derive(Debug)]
pub struct ProjectResult {
    /// Per-module outcomes, sorted by (package name, module name).
    pub modules: Vec<ModuleOutcome>,
    /// The session interner, for resolving symbols in outputs.
    pub interner: Interner,
}

/// The verdict for a module's own diagnostics, by the architecture plan's precedence
/// (Interfaces, `nuni_driver`), restricted to the rules milestone 1 can reach:
/// own syntax errors, then internal errors, then limits, then the earliest phase with an
/// error, then accept.
pub fn verdict(diags: &[Diagnostic]) -> Verdict {
    let errors = || diags.iter().filter(|d| d.kind == DiagKind::Error);
    if errors().any(|d| d.phase == Phase::Syntax) {
        return Verdict::Reject(Phase::Syntax);
    }
    if errors().any(|d| d.phase == Phase::Imports) {
        return Verdict::Reject(Phase::Imports);
    }
    if diags.iter().any(|d| d.kind == DiagKind::Internal) {
        return Verdict::Internal;
    }
    if diags.iter().any(|d| d.kind == DiagKind::Limit) {
        return Verdict::Limit;
    }
    match errors().map(|d| d.phase).min() {
        Some(p) => Verdict::Reject(p),
        None => Verdict::Accept,
    }
}

struct Slot {
    package: usize,
    name: String,
    canonical: nuni_ir::ModuleName,
    file: FileId,
    source: SourceText,
    tree: SyntaxTree,
    diagnostics: Vec<Diagnostic>,
}

/// What the parser must know about a package, from its name (`Elm/Package.hs:83`): a name
/// with a `/` is a package, and its author `elm` or `elm-explorations` makes it a kernel
/// package. Applications are named without a `/`.
pub fn parse_options(package_name: &str) -> nuni_syntax::ParseOptions {
    let author = package_name.split_once('/').map(|(a, _)| a);
    nuni_syntax::ParseOptions {
        package: author.is_some(),
        kernel: matches!(author, Some("elm" | "elm-explorations")),
    }
}

#[cfg(test)]
mod options_tests {
    #[test]
    fn options_follow_the_package_name() {
        let o = super::parse_options("elm/core");
        assert!(o.package && o.kernel);
        let o = super::parse_options("elm-explorations/test");
        assert!(o.package && o.kernel);
        let o = super::parse_options("rtfeldman/elm-css");
        assert!(o.package && !o.kernel);
        let o = super::parse_options("app");
        assert!(!o.package && !o.kernel);
    }
}

/// The module name written in a header, if any.
fn header_name(tree: &SyntaxTree, src: &[u8], file: FileId) -> Option<(String, Span)> {
    let header = tree
        .children(tree.root())
        .into_iter()
        .find(|&c| tree.node(c).kind == SyntaxKind::ModuleHeader)?;
    let name =
        tree.children(header).into_iter().find(|&c| tree.node(c).kind == SyntaxKind::ModuleName)?;
    let n = tree.node(name);
    let i = tree.tokens.sig.partition_point(|&s| s < n.first_token);
    let tok = *tree.tokens.sig.get(i)?;
    let (s, e) = tree.tokens.range(tok);
    Some((
        String::from_utf8_lossy(&src[s as usize..e as usize]).into_owned(),
        Span::new(file, s, e),
    ))
}

/// Checks a project. Never fails: every problem is a diagnostic or a verdict.
pub fn check(project: &Project, options: &Options) -> ProjectResult {
    nuni_base::on_big_stack(|| check_on_this_thread(project, options))
}

fn check_on_this_thread(project: &Project, options: &Options) -> ProjectResult {
    // Modules in sorted (package, module) order: this order fixes symbol IDs and outputs.
    let mut order: Vec<(usize, usize)> = project
        .packages
        .iter()
        .enumerate()
        .flat_map(|(p, pkg)| (0..pkg.modules.len()).map(move |m| (p, m)))
        .collect();
    order.sort_by(|a, b| {
        let ka = (&project.packages[a.0].name, &project.packages[a.0].modules[a.1].name);
        let kb = (&project.packages[b.0].name, &project.packages[b.0].modules[b.1].name);
        ka.cmp(&kb)
    });

    let mut interner = match options.interner_seed {
        Some(seed) => Interner::with_seed(seed),
        None => Interner::new(),
    };

    // Phases 1 and 2. A file that is too large gets an empty tree and a Limit.
    let mut slots: Vec<Slot> = Vec::with_capacity(order.len());
    for (i, &(p, m)) in order.iter().enumerate() {
        let file = FileId(i as u32);
        let module = &project.packages[p].modules[m];
        let (source, mut diags) = match SourceText::new(module.bytes.clone()) {
            Ok(s) => (s, Vec::new()),
            Err(e) => (
                SourceText::new(Vec::new()).expect("empty input"),
                vec![Diagnostic::limit(
                    Phase::Syntax,
                    codes::FILE_TOO_LARGE,
                    Span::new(file, 0, 0),
                    e.to_string(),
                )],
            ),
        };
        let lexed = nuni_syntax::lex(&source, file);
        let opts = parse_options(&project.packages[p].name);
        let (mut tree, local) = nuni_syntax::parse(lexed, file, opts);
        tree.name_syms.remap(&interner.merge(&local));
        drop(local);
        diags.append(&mut tree.diagnostics);
        let has_header = tree
            .children(tree.root())
            .iter()
            .any(|&c| tree.node(c).kind == SyntaxKind::ModuleHeader);
        if module.in_source_dir && !has_header {
            diags.push(Diagnostic::error(
                Phase::Syntax,
                codes::MODULE_NAME_MISSING,
                Span::new(file, 0, 0),
                format!(
                    "this module needs a header, such as `module {} exposing (..)`",
                    module.name
                ),
            ));
        }
        if let Some((written, span)) = header_name(&tree, source.bytes(), file)
            && module.in_source_dir
            && written != module.name
        {
            diags.push(Diagnostic::error(
                Phase::Syntax,
                codes::MODULE_NAME_MISMATCH,
                span,
                format!(
                    "this file should be named after `{written}`, but its path says `{}`",
                    module.name
                ),
            ));
        }
        // Package and module names are interned now (phase 2), before analysis reads them.
        let pkg = &project.packages[p].name;
        let (author, proj) = pkg.split_once('/').unwrap_or(("author", "project"));
        let canonical = nuni_ir::ModuleName {
            author: interner.intern(author),
            project: interner.intern(proj),
            module: interner.intern(&module.name),
        };
        slots.push(Slot {
            package: p,
            canonical,
            name: module.name.clone(),
            file,
            source,
            tree,
            diagnostics: diags,
        });
    }

    // Phase 3.
    let mut modules = Vec::with_capacity(slots.len());
    for (i, slot) in slots.into_iter().enumerate() {
        let tree = slot.tree;
        let input = nuni_sema::ModuleInput {
            module: ModuleId(i as u32),
            file: slot.file,
            tree: &tree,
            interner: &interner,
            canonical: slot.canonical,
        };
        let analyzed = catch_unwind(AssertUnwindSafe(|| nuni_sema::analyze(&input)));
        let mut diagnostics = slot.diagnostics;
        let typed = match analyzed {
            Ok(out) => {
                diagnostics.extend(out.diagnostics);
                Some(out.typed)
            }
            Err(panic) => {
                let what = panic
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_owned())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "a panic".to_owned());
                diagnostics.push(Diagnostic::internal(
                    Phase::Names,
                    Span::new(slot.file, 0, 0),
                    format!("internal error: {what}"),
                ));
                None
            }
        };
        diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let line_index = LineIndex::new(slot.source.bytes(), &tree.tokens.cr_ranges);
        let keep = options.retain == Retain::TypedIr;
        modules.push(ModuleOutcome {
            package: slot.package,
            name: slot.name,
            file: slot.file,
            verdict: verdict(&diagnostics),
            diagnostics,
            typed: if keep { typed } else { None },
            source: slot.source,
            line_index,
            tree: keep.then_some(tree),
        });
    }
    ProjectResult { modules, interner }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(kind: DiagKind, phase: Phase) -> Diagnostic {
        Diagnostic {
            kind,
            ..Diagnostic::error(phase, codes::PARSE_ERROR, Span::new(FileId(0), 0, 0), "")
        }
    }

    #[test]
    fn verdict_precedence() {
        use DiagKind::*;
        assert_eq!(verdict(&[]), Verdict::Accept);
        assert_eq!(
            verdict(&[d(Error, Phase::Types), d(Error, Phase::Names)]),
            Verdict::Reject(Phase::Names)
        );
        // Own syntax errors win over everything, limits included.
        assert_eq!(
            verdict(&[d(Limit, Phase::Types), d(Error, Phase::Syntax)]),
            Verdict::Reject(Phase::Syntax)
        );
        // Limits win over later-phase errors.
        assert_eq!(verdict(&[d(Error, Phase::Types), d(Limit, Phase::Types)]), Verdict::Limit);
        assert_eq!(
            verdict(&[d(Internal, Phase::Names), d(Limit, Phase::Types)]),
            Verdict::Internal
        );
        assert_eq!(verdict(&[d(Error, Phase::Types)]), Verdict::Reject(Phase::Types));
    }
}
