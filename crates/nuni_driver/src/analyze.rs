//! One module's analysis: canonicalization, then types, through a phase (architecture: the
//! per-module path). Phase 3's workers and [`crate::Session`] both call [`Module::analyze`],
//! which builds the job, runs [`analyze_module`] and concludes it, so a module is analyzed one
//! way wherever it is.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use nuni_base::{Diagnostic, FileId, Interner, ModuleId, Phase, Span, codes};
use nuni_ir::{Interface, ModuleName, TypedIr};
use nuni_syntax::SyntaxTree;

use crate::decide::{self, Analysis};
use crate::{Module, Options, Retain, Verdict};

/// Everything one module's analysis reads.
struct ModuleJob<'a> {
    /// Its ID, which its interface and typed IR carry.
    module: ModuleId,
    /// The file its spans use.
    file: FileId,
    /// Its source bytes.
    source: &'a [u8],
    /// Its tree, its name symbols merged into `interner`.
    tree: &'a SyntaxTree,
    /// The session interner.
    interner: &'a Interner,
    /// Its canonical name.
    canonical: ModuleName,
    /// Whether its package is a kernel package.
    kernel: bool,
    /// Its package's default imports.
    defaults: &'static [nuni_canon::ImportSpec],
    /// Per import, in order (the default ones first): the module and its interface (`None`
    /// for a kernel module or a failed import).
    imports: &'a [nuni_ir::Import<'a>],
    /// [`nuni_types::field_rank`] of `interner`: it must cover every symbol.
    field_rank: &'a [u32],
    /// The last phase to run.
    through: Phase,
    /// Whether to keep the typed IR.
    retain: Retain,
    /// Faults the robustness tests inject.
    faults: Faults,
}

/// Faults injected into one analysis, inside its `catch_unwind`.
#[derive(Clone, Copy, Debug, Default)]
struct Faults {
    /// The analysis panics.
    panic: bool,
    /// The analysis ends in a work limit.
    limit: bool,
}

/// What an analysis produced.
#[derive(Debug, Default)]
pub(crate) struct Analyzed {
    /// Its diagnostics up to `through`, unsorted.
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// The typed IR, with [`Retain::TypedIr`].
    pub(crate) typed: Option<TypedIr>,
    /// The interface, unless the analysis panicked or did not run.
    pub(crate) interface: Option<Arc<Interface>>,
}

/// Analyzes one module through `job.through`, under `catch_unwind`: a panic is an `Internal`
/// diagnostic. Before Names nothing runs. It runs on the caller's thread, which must have a
/// big stack ([`nuni_base::STACK_SIZE`]; the pool's workers have one).
fn analyze_module(job: &ModuleJob<'_>) -> Analyzed {
    if job.through < Phase::Names {
        return Analyzed::default();
    }
    debug_assert!(job.field_rank.len() >= job.interner.len(), "the field rank covers the interner");
    let input = nuni_canon::ModuleInput {
        module: job.module,
        file: job.file,
        source: job.source,
        tree: job.tree,
        interner: job.interner,
        canonical: job.canonical,
        kernel: job.kernel,
        defaults: job.defaults,
        imports: job.imports,
    };
    let types = nuni_types::TypesInput {
        module: job.module,
        file: job.file,
        interner: job.interner,
        canonical: job.canonical,
        imports: job.imports,
        through: job.through,
        field_rank: job.field_rank,
    };
    let run = || {
        if job.faults.panic {
            panic!("injected by the robustness test");
        }
        let (hir, diagnostics) = nuni_canon::canonicalize(&input);
        let mut out = nuni_types::check(hir, diagnostics, &types);
        if job.faults.limit {
            out.diagnostics.push(Diagnostic::limit(
                Phase::Names,
                codes::WORK_LIMIT,
                Span::new(job.file, 0, 0),
                "injected by the robustness test".to_owned(),
            ));
        }
        out
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(out) => Analyzed {
            diagnostics: out.diagnostics.into_iter().filter(|d| d.phase <= job.through).collect(),
            // Unless kept, the typed IR is freed here, in parallel, not by the caller.
            typed: (job.retain == Retain::TypedIr).then_some(out.typed),
            interface: Some(out.interface),
        },
        Err(panic) => Analyzed {
            diagnostics: vec![Diagnostic::internal(
                Phase::Names,
                Span::new(job.file, 0, 0),
                format!("internal error: {}", crate::panic_message(&*panic)),
            )],
            typed: None,
            interface: None,
        },
    }
}

impl Module {
    /// Runs analysis `a` of this module as `id`, with `interfaces` (per import, its interface,
    /// once every import finished `Accept`), and concludes it ([`decide::conclude`]): the
    /// verdict a counted analysis gives, and what the analysis leaves. An `Alone` analysis
    /// reads no imports and leaves no interface (made against nothing, no importer may read
    /// it); a recovering one's is kept, since its typed IR names its own values through it.
    /// `options` gives what to retain and the faults injected by module name.
    pub(crate) fn analyze(
        &self,
        id: ModuleId,
        a: Analysis,
        interner: &Interner,
        field_rank: &[u32],
        interfaces: &[Option<&Interface>],
        options: &Options,
    ) -> (Option<Verdict>, Analyzed) {
        let imports: Vec<nuni_ir::Import<'_>> = self
            .targets
            .iter()
            .enumerate()
            .map(|(k, t)| nuni_ir::Import {
                module: t.unwrap_or(ModuleId(u32::MAX)),
                interface: if a == Analysis::Alone { None } else { interfaces[k] },
            })
            .collect();
        let out = analyze_module(&ModuleJob {
            module: id,
            file: self.file,
            source: self.source.bytes(),
            tree: &self.tree,
            interner,
            canonical: self.canonical(),
            kernel: self.kernel,
            defaults: self.defaults,
            imports: &imports,
            field_rank,
            through: self.through,
            retain: options.retain,
            faults: Faults {
                panic: options.inject.panic.contains(&self.name),
                limit: options.inject.limit.contains(&self.name),
            },
        });
        let (verdict, diagnostics) =
            decide::conclude(a, &self.diagnostics, self.trusted, out.diagnostics);
        let interface = if a == Analysis::Alone { None } else { out.interface };
        (verdict, Analyzed { diagnostics, typed: out.typed, interface })
    }
}
