//! One module analyzed against a checked project (architecture: the per-module path): the job
//! builder for callers outside the pool (the fuzz target, the pipeline tests, the purity test
//! and, later, the LSP). A module goes through the same steps as in [`crate::check`] (parse,
//! resolve its imports through the package scopes, find its cycles, [`crate::decide`], then
//! [`analyze_module`]), with its imports' verdicts and interfaces taken from the check.
//!
//! Nothing a call does joins the session: each copies the session interner, merges the
//! module's names into the copy and ranks its fields there, so every call starts from the same
//! state and a fuzz find reproduces from its input alone.

use std::sync::{Arc, OnceLock};

use nuni_base::{Diagnostic, FileId, Interner, ModuleId, Phase};
use nuni_ir::{Interface, TypedIr};

use crate::decide::{self, Analysis};
use crate::imports::{self, Scope, Target};
use crate::{
    Faults, ModuleJob, ModuleSource, Package, Project, ProjectResult, Retain, Verdict,
    analyze_module, empty_interface, parse_one, sorted_order,
};

/// A checked project, to analyze single modules against.
pub struct Session {
    project: Project,
    /// Every module of the project, in the sorted order `check` uses.
    order: Vec<(usize, usize)>,
    /// Per position in the order: the module's `ModuleId` in the check, if it was read.
    ids: Vec<Option<ModuleId>>,
    /// Per position in the order: its resolved imports, for the cycle search (none for a
    /// module the check did not read or found syntax-broken, as in `check`).
    edges: Vec<Vec<Target>>,
    /// Per `ModuleId`: the check's verdicts and interfaces.
    verdicts: Vec<Verdict>,
    interfaces: Vec<Arc<Interface>>,
    interner: Interner,
}

/// What [`Session::analyze`] found.
#[derive(Debug)]
pub struct SessionOutput {
    /// The module's ID: the one of the module it stands in for, or the next free one.
    pub id: ModuleId,
    /// Its name, from its header (`Main` without one).
    pub name: String,
    /// The verdict.
    pub verdict: Verdict,
    /// Its diagnostics, sorted.
    pub diagnostics: Vec<Diagnostic>,
    /// The typed IR, if it was analyzed.
    pub typed: Option<TypedIr>,
    /// Its interface (empty if it was not analyzed).
    pub interface: Arc<Interface>,
    /// The call's interner, which resolves the output's symbols.
    pub interner: Interner,
    deps: Vec<Arc<Interface>>,
}

impl SessionOutput {
    /// The interfaces its typed IR refers to, by `ModuleId`, as recheck reads them: the
    /// session's, with this module's own at its ID.
    pub fn deps(&self) -> &[Arc<Interface>] {
        &self.deps
    }
}

impl Session {
    /// A session over `project`, checked as `result` (the result must be `check`'s of it).
    pub fn new(project: &Project, result: ProjectResult) -> Session {
        let order = sorted_order(project);
        let mut ids = vec![None; order.len()];
        let mut verdicts = Vec::with_capacity(result.modules.len());
        for m in &result.modules {
            ids[m.file.0 as usize] = Some(m.id);
            verdicts.push(m.verdict);
        }
        // A read module's edges are its resolved imports; the check's results keep them as
        // `ModuleId`s, so map them back to positions in the order. `check` leaves out a
        // syntax-broken module's (`!ok`): only phase 1 reports Syntax errors, so its verdict
        // says which modules those are.
        let position: Vec<usize> = result.modules.iter().map(|m| m.file.0 as usize).collect();
        let mut edges = vec![Vec::new(); order.len()];
        for m in &result.modules {
            if m.verdict != Verdict::Reject(Phase::Syntax) {
                edges[m.file.0 as usize] =
                    m.imports.iter().map(|id| Target::Module(position[id.0 as usize])).collect();
            }
        }
        Session {
            project: project.clone(),
            order,
            ids,
            edges,
            verdicts,
            interfaces: result.interfaces,
            interner: result.interner,
        }
    }

    /// A session over one application package with no dependencies and no modules.
    pub fn empty() -> Session {
        let project = Project {
            packages: vec![Package { name: "app".to_owned(), ..Package::default() }],
            root: 0,
        };
        let result = crate::check(&project, &crate::Options::default());
        Session::new(&project, result)
    }

    /// The index of the project's root package.
    pub fn root(&self) -> usize {
        self.project.root
    }

    /// Analyzes `bytes` as a module of package `package` (an index into the session's
    /// project) through `through`. The module is named by its header, as a standalone file,
    /// and stands in for the package's module of that name if there is one. It runs on a big
    /// stack of its own, as `check` does.
    pub fn analyze(&self, bytes: Vec<u8>, package: usize, through: Phase) -> SessionOutput {
        nuni_base::on_big_stack(|| self.analyze_on_this_thread(bytes, package, through))
    }

    fn analyze_on_this_thread(
        &self,
        bytes: Vec<u8>,
        package: usize,
        through: Phase,
    ) -> SessionOutput {
        let project = &self.project;
        let n = self.order.len();
        let written = ModuleSource { name: "Main".to_owned(), bytes, in_source_dir: false };
        let cell = OnceLock::new();
        // Parsed first as a new file; once its name is known, it takes the place (and the
        // file ID) of the module it stands in for.
        let (mut m, local) = parse_one(project, package, &written, FileId(n as u32), &cell);
        let at = (0..n)
            .find(|&i| {
                let (p, k) = self.order[i];
                p == package && project.packages[p].modules[k].name == m.name
            })
            .unwrap_or(n);
        let id =
            self.ids.get(at).copied().flatten().unwrap_or(ModuleId(self.verdicts.len() as u32));

        // Its imports, through the package scopes over the project's modules and this one.
        let mut names: Vec<String> =
            self.order.iter().map(|&(p, k)| project.packages[p].modules[k].name.clone()).collect();
        let mut packages: Vec<usize> = self.order.iter().map(|&(p, _)| p).collect();
        if at == n {
            names.push(m.name.clone());
            packages.push(package);
        }
        let scope = Scope::new(project, packages, &names);
        m.shadowed_by = scope.shadowed(at, &m.name);
        let targets = if m.analyzable && m.shadowed_by.is_none() {
            scope.resolve(at, &m.written, &mut m.diagnostics)
        } else {
            Vec::new()
        };

        // Its cycles: the check's graph, with this module's edges in place of the old one's.
        let mut edges = self.edges.clone();
        edges.resize(names.len(), Vec::new());
        edges[at] = if m.ok { targets.clone() } else { Vec::new() };
        let mut reachable: Vec<bool> = self.ids.iter().map(Option::is_some).collect();
        reachable.resize(names.len(), false);
        reachable[at] = true;
        let in_cycle = imports::cycles(&edges, &reachable)[at];
        // The modules that reach this one: the check decided them with the old module in its
        // place, so their verdicts do not hold for this one. (For a syntax-clean module, an
        // import among them is a cycle; a broken one, as in `check`, is blocked by itself.)
        let mut importers = vec![Vec::new(); names.len()];
        for (u, out) in edges.iter().enumerate() {
            for t in out {
                if let Target::Module(v) = *t {
                    importers[v].push(u);
                }
            }
        }
        // It reaches itself: a self-import, which a broken module's (empty) edges do not show.
        let mut reaches = vec![false; names.len()];
        reaches[at] = true;
        let mut stack = vec![at];
        while let Some(v) = stack.pop() {
            for &u in &importers[v] {
                if !std::mem::replace(&mut reaches[u], true) {
                    stack.push(u);
                }
            }
        }

        // Its names, in a copy of the session interner.
        let mut interner = self.interner.clone();
        m.tree.name_syms.remap(&interner.merge(&local));
        drop(local);
        m.source = cell.into_inner().expect("parse_one made the source");
        let ids = |t: usize| if t == at { Some(id) } else { self.ids[t] };
        m.settle(project, &mut interner, through, &targets, ids, in_cycle);
        let rank = nuni_types::field_rank(&interner);

        // An import the check never read has no verdict: the session's callers read every
        // module they can import, so this is their bug.
        let unread = targets.iter().any(|t| matches!(*t, Target::Module(t) if ids(t).is_none()));
        debug_assert!(!unread, "{} imports a module the session's check did not read", m.name);
        let accepted = |t: &Target| match *t {
            Target::Module(t) => {
                !reaches[t]
                    && ids(t)
                        .is_some_and(|i| self.verdicts.get(i.0 as usize) == Some(&Verdict::Accept))
            }
            Target::Kernel | Target::Problem => true,
        };
        let imports_accept = targets.iter().all(accepted);
        let (after, analysis) = decide::after_imports(m.decision, m.through, imports_accept);
        let mut verdict = decide::own_verdict(m.decision).or(after);
        let mut diagnostics = m.diagnostics.clone();
        let (mut typed, mut interface) = (None, None);
        if let Some(a) = analysis {
            let imports: Vec<nuni_ir::Import<'_>> = m
                .targets
                .iter()
                .map(|&t| nuni_ir::Import {
                    module: t.unwrap_or(ModuleId(u32::MAX)),
                    interface: t
                        .filter(|_| a != Analysis::Alone)
                        .and_then(|t| self.interfaces.get(t.0 as usize))
                        .map(Arc::as_ref),
                })
                .collect();
            let out = analyze_module(&ModuleJob {
                module: id,
                file: m.file,
                source: m.source.bytes(),
                tree: &m.tree,
                interner: &interner,
                canonical: m.canonical(),
                kernel: m.kernel,
                defaults: m.defaults,
                imports: &imports,
                field_rank: &rank,
                through: m.through,
                retain: Retain::TypedIr,
                faults: Faults::default(),
            });
            let (v, found) = decide::conclude(a, &m.diagnostics, m.trusted, out.diagnostics);
            verdict = verdict.or(v);
            diagnostics.extend(found);
            typed = out.typed;
            if a != Analysis::Alone {
                interface = out.interface;
            }
        }
        diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let interface = interface.unwrap_or_else(|| empty_interface(id, m.canonical()));
        let mut deps = self.interfaces.clone();
        if deps.len() <= id.0 as usize {
            deps.resize(id.0 as usize + 1, interface.clone());
        }
        deps[id.0 as usize] = interface.clone();
        SessionOutput {
            id,
            name: m.name,
            verdict: verdict.expect("a module's decision gives it a verdict"),
            diagnostics,
            typed,
            interface,
            interner,
            deps,
        }
    }
}
