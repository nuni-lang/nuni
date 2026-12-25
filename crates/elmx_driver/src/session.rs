//! One module analyzed against a checked project (architecture: the per-module path): the job
//! builder for callers outside the pool (the fuzz target, the pipeline tests, the purity test
//! and, later, the LSP). A module goes through the same steps as in [`crate::check`] (parse,
//! resolve its imports through the package scopes, find its cycles, [`crate::decide`], then
//! `Module::analyze`), with its imports' verdicts and interfaces taken from the check.
//!
//! Nothing a call does joins the session: each copies the session interner, merges the
//! module's names into the copy and ranks its fields there, so every call starts from the same
//! state and a fuzz find reproduces from its input alone.

use std::sync::{Arc, OnceLock};

use elmx_base::{Diagnostic, FileId, Interner, ModuleId, Phase};
use elmx_ir::{Interface, TypedIr};

use crate::decide::{self, Reason};
use crate::imports::{self, Scope, Target};
use crate::{
    ModuleSource, Options, Package, Project, ProjectResult, Retain, Verdict, empty_interface,
    parse_one, sorted_order,
};

/// A checked project, to analyze single modules against.
pub struct Session {
    project: Project,
    /// Per position in the sorted order `check` uses: each module's package and name, as the
    /// package scopes read them.
    packages: Vec<usize>,
    names: Vec<String>,
    /// Per position in the order: the module's `ModuleId` in the check, if it was read.
    ids: Vec<Option<ModuleId>>,
    /// Per position in the order: the modules it imports, by position (the check's
    /// syntax-clean modules' resolved imports, the graph its cycles are found in).
    imports: Vec<Vec<u32>>,
    /// Per position in the order: the modules that import it, by position (the same edges).
    importers: Vec<Vec<u32>>,
    /// Per `ModuleId`: the check's verdicts and interfaces.
    verdicts: Vec<Verdict>,
    interfaces: Vec<Arc<Interface>>,
    /// Per `ModuleId`: an accepted module's file and typed IR, if the check retained it.
    typed: Vec<Option<(FileId, TypedIr)>>,
    interner: Interner,
}

/// What [`Session::analyze`] found.
#[derive(Debug)]
pub struct SessionOutput {
    /// The module's ID: the one of the module it stands in for, or the next free one.
    pub id: ModuleId,
    /// Its name, from its header (`Main` without one).
    pub name: String,
    /// Its file ID: past the project's files.
    pub file: FileId,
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
    /// With [`Retain::TypedIr`], it keeps the accepted modules' typed IRs ([`Session::program`]).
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
        let mut imports = vec![Vec::new(); order.len() + 1];
        let mut importers = vec![Vec::new(); order.len() + 1];
        for m in result.modules.iter().filter(|m| m.verdict != Verdict::Reject(Phase::Syntax)) {
            let at = m.file.0 as usize;
            for id in &m.imports {
                let to = position[id.0 as usize];
                imports[at].push(to as u32);
                importers[to].push(at as u32);
            }
        }
        let (packages, names) = imports::scope_inputs(project, &order);
        let typed = result
            .modules
            .into_iter()
            .map(|m| m.typed.filter(|_| m.verdict == Verdict::Accept).map(|t| (m.file, t)))
            .collect();
        Session {
            project: project.clone(),
            packages,
            names,
            ids,
            imports,
            importers,
            verdicts,
            interfaces: result.interfaces,
            typed,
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

    /// Which positions reach position `at` through the check's imports (`at` itself, and the
    /// new position past the order, which nothing imports, included). A stale edge out of the
    /// module `at` stands in for leads back only to `at`, which is marked already.
    fn reaching(&self, at: usize) -> Vec<bool> {
        let mut reaches = vec![false; self.importers.len()];
        reaches[at] = true;
        let mut stack = vec![at];
        while let Some(v) = stack.pop() {
            for &u in &self.importers[v] {
                let u = u as usize;
                if !std::mem::replace(&mut reaches[u], true) {
                    stack.push(u);
                }
            }
        }
        reaches
    }

    /// The program `out` is a module of, as the backend is given it: the file and typed IR of
    /// each accepted module the check retained one of ([`Session::new`]), with `out`'s in
    /// place of the module it stands in for if it was accepted. Its symbols resolve in
    /// `out.interner`, its references in `out.deps()`.
    pub fn program<'s>(&'s self, out: &'s SessionOutput) -> Vec<elmx_core::Module<'s>> {
        let others = self.typed.iter().enumerate().filter(|&(id, _)| id != out.id.0 as usize);
        let own = out.typed.as_ref().filter(|_| out.verdict == Verdict::Accept);
        let module = |file: FileId, typed| elmx_core::Module { typed, file };
        others
            .filter_map(|(_, t)| t.as_ref().map(|(file, typed)| module(*file, typed)))
            .chain(own.map(|typed| module(out.file, typed)))
            .collect()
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
        elmx_base::on_big_stack(|| self.analyze_on_this_thread(bytes, package, through))
    }

    fn analyze_on_this_thread(
        &self,
        bytes: Vec<u8>,
        package: usize,
        through: Phase,
    ) -> SessionOutput {
        let project = &self.project;
        let n = self.names.len();
        let written = ModuleSource { name: "Main".to_owned(), bytes, in_source_dir: false };
        let cell = OnceLock::new();
        // Parsed first as a new file; once its name is known, it takes the place (and the
        // file ID) of the module it stands in for.
        let (mut m, local) = parse_one(project, package, &written, FileId(n as u32), &cell);
        let at =
            (0..n).find(|&i| self.packages[i] == package && self.names[i] == m.name).unwrap_or(n);
        let id =
            self.ids.get(at).copied().flatten().unwrap_or(ModuleId(self.verdicts.len() as u32));

        // Its imports, through the package scopes over the project's modules and this one.
        let (mut packages, mut names) = (self.packages.clone(), self.names.clone());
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

        // The modules that reach this one: the check decided them with the old module in its
        // place, so their verdicts do not hold for it. It reaches itself (a self-import).
        let reaches = self.reaching(at);
        // `check` finds cycles among the syntax-clean modules' imports: here the check's, with
        // this module's own in place of those of the module it stands in for. Only an import
        // that reaches this module can close one, so the search runs only then.
        let in_cycle = m.ok && targets.iter().filter_map(|t| t.module()).any(|t| reaches[t]);
        let cycles = in_cycle.then(|| {
            let own = imports::edges_of(&targets);
            let mut edges: Vec<&[u32]> = self.imports.iter().map(Vec::as_slice).collect();
            edges[at] = &own;
            imports::components(&edges)
        });
        let cycle = cycles.as_deref().and_then(|cs| cs[at].map(|c| (c, cs)));

        // Its names, in a copy of the session interner.
        let mut interner = self.interner.clone();
        m.tree.name_syms.remap(&interner.merge(&local));
        drop(local);
        m.source = cell.into_inner().expect("parse_one made the source");
        let ids = |t: usize| if t == at { Some(id) } else { self.ids[t] };
        m.settle(project, &mut interner, through, &targets, ids, cycle);
        let rank = elmx_types::field_rank(&interner);

        // An import the check never read has no verdict: the session's callers read every
        // module they can import, so this is their bug.
        let unread = targets.iter().filter_map(|t| t.module()).any(|t| ids(t).is_none());
        debug_assert!(!unread, "{} imports a module the session's check did not read", m.name);
        let accepted = |t: &Target| match t.module() {
            Some(t) => {
                !reaches[t]
                    && ids(t)
                        .is_some_and(|i| self.verdicts.get(i.0 as usize) == Some(&Verdict::Accept))
            }
            None => true,
        };
        let imports_accept = targets.iter().all(accepted);
        let (after, analysis) = decide::after_imports(m.decision, m.through, imports_accept);
        let mut verdict = decide::own_verdict(m.decision).or(after);
        let mut diagnostics = m.diagnostics.clone();
        if after == Some(Verdict::Blocked) {
            diagnostics.extend(decide::notes(&m, Reason::Blocked, |k| !accepted(&targets[k])));
        }
        let (mut typed, mut interface) = (None, None);
        if let Some(a) = analysis {
            let interfaces: Vec<Option<&Interface>> = m
                .targets
                .iter()
                .map(|t| t.and_then(|t| self.interfaces.get(t.0 as usize)).map(Arc::as_ref))
                .collect();
            // Its dependencies, through the check's imports from its own.
            let position = |id: ModuleId| self.ids.iter().position(|&i| i == Some(id));
            let roots = m.imports.iter().filter_map(|&d| position(d));
            let imports_of = |p: usize| self.imports[p].iter().map(|&q| q as usize).collect();
            let deps: Vec<&Interface> = crate::analyze::dependencies(roots, imports_of)
                .into_iter()
                .filter_map(|p| self.ids[p])
                .map(|d| self.interfaces[d.0 as usize].as_ref())
                .collect();
            let options = Options { retain: Retain::TypedIr, ..Options::default() };
            let others = crate::analyze::Others { imports: &interfaces, deps: &deps };
            let (v, out) = m.analyze(id, a, &interner, &rank, &others, &options);
            verdict = verdict.or(v);
            diagnostics.extend(out.diagnostics);
            typed = out.typed;
            interface = out.interface;
        }
        diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let interface = interface.unwrap_or_else(|| empty_interface(id, m.canonical()));
        // Its ID is one of the check's, or the next free one.
        let mut deps = self.interfaces.clone();
        match deps.get_mut(id.0 as usize) {
            Some(d) => *d = interface.clone(),
            None => {
                debug_assert_eq!(id.0 as usize, deps.len(), "a new module takes the next ID");
                deps.push(interface.clone());
            }
        }
        SessionOutput {
            id,
            file: m.file,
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
