//! The backend's stages over checked modules: Core, monomorphic Core,
//! Low and C text, each kept, until one stops with diagnostics. [`build`] is a program's
//! whole way: the frontend through `Patterns`, the entry rule, then [`backend`]. Nothing
//! here writes a file or starts a process: compiling the C is the caller's.

use std::sync::Arc;
use std::time::{Duration, Instant};

use elmx_base::{ByteRange, Diagnostic, FileId, Interner, ModuleId, Phase, Range, Symbol, codes};
use elmx_core::{Body, Core, Def, DefId, Expr, Type};
use elmx_ir::{Class, DefIndex, Interface};

use crate::{ModuleOutcome, Options, Project, ProjectResult, Retain, Verdict, check};

/// Every stage a program reached: those past the stage that reported `diagnostics` are
/// `None`.
#[derive(Debug)]
pub struct Stages {
    /// The program lowered to Core.
    pub core: Core,
    /// The roots in `core`.
    pub roots: Vec<DefId>,
    /// Monomorphized from the roots, and the roots in it.
    pub mono: Option<(Core, Vec<DefId>)>,
    /// The monomorphic program optimized, and the roots in it.
    pub optimized: Option<(Core, Vec<DefId>)>,
    /// Low, from the optimized program, recursion under constructors a loop and its
    /// references counted.
    pub low: Option<elmx_low::Low>,
    /// The C program of Low, runtime included.
    pub c: Option<String>,
    /// The same program in parts, for a development build.
    pub parts: Option<elmx_c::Parts>,
    /// Why the stages stopped, in phase `Backend`: the roots' rule or a stage's.
    pub diagnostics: Vec<Diagnostic>,
    /// Each stage run and its time: `core`, `mono`, `optimize`, `low`, `trmc`, `perceus`,
    /// `reuse`, `c` and `parts`.
    pub timings: Vec<(&'static str, Duration)>,
}

/// Every backend stage of `modules` (checked, each with its typed IR) from the roots `roots`
/// picks in their Core, or from none, with the diagnostic it gives instead.
pub fn backend(
    modules: &[elmx_core::Module<'_>],
    interfaces: &[Arc<Interface>],
    names: &Interner,
    roots: impl FnOnce(&mut Core) -> Result<Vec<DefId>, Diagnostic>,
) -> Stages {
    let mut timings = Vec::new();
    let core = timed(&mut timings, "core", || elmx_core::lower(modules, interfaces, names));
    let mut stages = Stages {
        core,
        roots: Vec::new(),
        mono: None,
        optimized: None,
        low: None,
        c: None,
        parts: None,
        diagnostics: Vec::new(),
        timings,
    };
    match roots(&mut stages.core) {
        Ok(roots) => stages.roots = roots,
        Err(d) => {
            stages.diagnostics.push(d);
            return stages;
        }
    }
    let mono = timed(&mut stages.timings, "mono", || {
        elmx_middle::monomorphize(&stages.core, &stages.roots, names)
    });
    let (mono, roots) = match mono {
        Ok(mono) => stages.mono.insert(mono),
        Err(d) => {
            stages.diagnostics = d;
            return stages;
        }
    };
    let optimized =
        timed(&mut stages.timings, "optimize", || elmx_middle::optimize(mono, roots));
    let (optimized, roots) = stages.optimized.insert(optimized);
    match timed(&mut stages.timings, "low", || elmx_middle::lower(optimized, roots, names)) {
        Ok(low) => {
            let low = stages.low.insert(low);
            timed(&mut stages.timings, "trmc", || {
                elmx_middle::builders(low);
                elmx_middle::trmc(low);
                elmx_middle::early(low);
            });
            timed(&mut stages.timings, "perceus", || elmx_middle::perceus(low));
            timed(&mut stages.timings, "reuse", || {
                elmx_middle::reuse(low);
                elmx_middle::refill(low);
            });
            stages.c = Some(timed(&mut stages.timings, "c", || elmx_c::c(low, names)));
            stages.parts = Some(timed(&mut stages.timings, "parts", || elmx_c::parts(low, names)));
        }
        Err(d) => stages.diagnostics = d,
    }
    stages
}

/// `run`'s result, its time recorded in `timings` as stage `name`.
fn timed<T>(
    timings: &mut Vec<(&'static str, Duration)>,
    name: &'static str,
    run: impl FnOnce() -> T,
) -> T {
    let started = Instant::now();
    let result = run();
    timings.push((name, started.elapsed()));
    result
}

/// Every top-level definition of module `id` (of `count` definitions) whose type is
/// monomorphic: the roots of a module run without `main`.
pub fn monomorphic_roots(core: &Core, id: ModuleId, count: usize) -> Vec<DefId> {
    (0..count as u32)
        .filter_map(|d| core.def(id, DefIndex(d)))
        .filter(|&d| core.defs[d].quant.is_empty())
        .collect()
}

/// Where a build starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Roots {
    /// The entry module's `main`, which must be a `Task String ()` or a `String` (the entry rule).
    Main,
    /// Every monomorphic top-level definition of the root package ([`monomorphic_roots`]),
    /// with no entry rule.
    Monomorphic,
}

/// Options for [`build`].
#[derive(Clone, Debug)]
pub struct BuildOptions {
    /// Worker threads for the frontend.
    pub threads: usize,
    /// The root package's module whose `main` the program starts from; `None` for its only
    /// module (a file built on its own, whose module is named by its header).
    pub entry: Option<String>,
    /// Which of its definitions.
    pub roots: Roots,
    /// The I12 test mode: a seeded interner (see `elmx_base::Interner::with_seed`).
    pub interner_seed: Option<u64>,
}

/// The result of [`build`].
#[derive(Debug)]
pub struct Build {
    /// The frontend's result, for its diagnostics and their rendering.
    pub result: ProjectResult,
    /// The backend's stages, if the frontend accepted every module of the root package.
    pub stages: Option<Stages>,
}

impl Build {
    /// The C program, if the build made it that far.
    pub fn c(&self) -> Option<&str> {
        self.stages.as_ref()?.c.as_deref()
    }
}

/// A program of `project`: the frontend through `Patterns` with every typed IR kept, then
/// [`backend`] from the entry module's roots.
pub fn build(project: &Project, options: &BuildOptions) -> Build {
    let check_options = Options {
        threads: options.threads,
        interner_seed: options.interner_seed,
        retain: Retain::TypedIr,
        through: Phase::Patterns,
        ..Options::default()
    };
    let result = check(project, &check_options);
    let root_package = || result.modules.iter().filter(|m| m.package == project.root);
    if root_package().any(|m| m.verdict != Verdict::Accept) {
        return Build { result, stages: None };
    }
    let stages = backend(&program(&result), &result.interfaces, &result.interner, |core| {
        match options.roots {
            Roots::Main => main(core, root_package(), options.entry.as_deref(), &result.interner),
            Roots::Monomorphic => Ok(root_package()
                .flat_map(|m| {
                    let count = m.typed.as_ref().map_or(0, |t| t.hir.defs.len());
                    monomorphic_roots(core, m.id, count)
                })
                .collect()),
        }
    });
    Build { stages: Some(stages), result }
}

/// Every module of `result` the frontend accepted, with its typed IR: the program the
/// backend is given (a check with [`Retain::TypedIr`]).
fn program(result: &ProjectResult) -> Vec<elmx_core::Module<'_>> {
    let accepted = result.modules.iter().filter(|m| m.verdict == Verdict::Accept);
    accepted
        .filter_map(|m| Some(elmx_core::Module { typed: m.typed.as_ref()?, file: m.file }))
        .collect()
}

/// The entry rule: the module named `entry` among `modules` (or the only one, if `None`)
/// defines `main`, a `Task String ()` or a `String`.
fn main<'r>(
    core: &mut Core,
    mut modules: impl Iterator<Item = &'r ModuleOutcome> + Clone,
    entry: Option<&str>,
    names: &Interner,
) -> Result<Vec<DefId>, Diagnostic> {
    let module = match entry {
        Some(name) => modules.find(|m| m.name == name),
        None => modules.clone().next().filter(|_| modules.count() == 1),
    };
    let Some(module) = module else {
        let message = match entry {
            Some(name) => format!("there is no module `{name}` to build"),
            None => "which module to build? The project has more than one".into(),
        };
        return Err(entry_rule(ByteRange::default(), FileId(0), message));
    };
    let defs = &module.typed.as_ref().expect("an accepted module was analyzed").hir.defs;
    let index = names.get("main").and_then(|main| defs.iter().position(|d| d.name == main));
    let Some(main) = index.and_then(|i| core.def(module.id, DefIndex(i as u32))) else {
        let message = format!("module `{}` has no `main` to run", module.name);
        return Err(entry_rule(ByteRange::default(), module.file, message));
    };
    if core.types[core.defs[main].ty] == Type::String {
        return Ok(vec![main]);
    }
    if let Some(first) = first_step(core, main, names) {
        return Ok(vec![first]);
    }
    let message = "`main` is neither a `Task String ()` nor a `String`: elmx runs the task, whose \
                   failure is its message, or prints the text";
    Err(entry_rule(core.defs[main].site.span, module.file, message.into()))
}

/// A new definition, the first step of `main` (`Host.perform main`), if `main` is a task that
/// gives `()` and whose failure is a `String` or of any type.
fn first_step(core: &mut Core, main: DefId, names: &Interner) -> Option<DefId> {
    let (host, name) = (names.get("Host")?, names.get("perform")?);
    let perform = core.defs.iter_enumerated().find_map(|(d, def)| {
        let home = def.site.home;
        ((home.author, home.project, home.module, def.site.name) == (Symbol::ELM, Symbol::CORE, host, name))
            .then_some(d)
    })?;
    let takes = core.defs[perform].ty;
    let Type::Fn([wanted, int]) = core.types[takes] else { return None };
    let Type::Union(union, ref want) = core.types[wanted] else { return None };
    let want = want.clone();
    let Def { ref quant, ty, site, .. } = core.defs[main];
    let Type::Union(of, ref have) = core.types[ty] else { return None };
    if of != union {
        return None;
    }
    // What `main` is not particular about is as `perform` takes it.
    let mut at = Vec::new();
    for &q in quant {
        let mut uses = have.iter().zip(&want).filter_map(|(&h, &w)| (h == q).then_some(w));
        let ty = uses.next()?;
        // A shared variable in Task a a cannot be both String and ().
        if uses.any(|other| other != ty) {
            return None;
        }
        // Of the two possible arguments only String admits any classes.
        if let Type::Var { class: Some(class), .. } = core.types[q]
            && (class == Class::Number || core.types[ty] != Type::String)
        {
            return None;
        }
        at.push(ty.0);
    }
    if have.iter().zip(&want).any(|(h, w)| h != w && !quant.contains(h)) {
        return None;
    }
    let mut body = Body::default();
    let at = body.list(at);
    let main = body.push(Expr::Global(main, at), wanted, site.span);
    let func = body.push(Expr::Global(perform, Range::default()), takes, site.span);
    let args = body.list([main.0]);
    body.root = body.push(Expr::App { func, args }, int, site.span);
    Some(core.defs.push(Def { site, rank: u32::MAX, quant: Vec::new(), ty: int, body }))
}

fn entry_rule(at: ByteRange, file: FileId, message: String) -> Diagnostic {
    Diagnostic::error(Phase::Backend, codes::ENTRY, at.in_file(file), message)
}
