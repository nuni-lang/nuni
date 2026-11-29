//! `nuni_parity run`: one project through nuni and through the oracle, compared.
//!
//! - **Oracle side.** One pristine `elm make` listing every module gives verdicts and phases
//!   (verdict method (b)); one `rewrite-exposing` run gives the `.elmi` of every accepted
//!   module, decoded and normalized into types.
//! - **nuni side.** `nuni_driver::check` with the typed IR retained.
//! - **Comparison** (milestone 1 plan, `run`): records are joined per module, and a module on
//!   one side only is a mismatch. Gate A compares `verdict` and `phase` after the milestone
//!   projection (an oracle rejection in a phase after `through` counts as accept). Gate B
//!   compares `types` of accepted modules. `first_error` is reported as a metric only.
//!   Records that are `excluded`, `limit` or `internal` on either side are counted and
//!   listed, never matched.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use nuni_base::{DiagKind, Phase};
use nuni_driver::{Options, Retain, Verdict as NuniVerdict, check};
use sha2::{Digest, Sha256};

use crate::elmbin::{self, Aliases};
use crate::oracle::{
    Oracle, OracleError, OracleVerdict, RunSpec, Variant, elmi_name, module_verdicts,
};
use crate::record::{Record, Region, Verdict};
use nuni_suite::extract::module_types;
use nuni_suite::normtype::{normalize, same};

/// How a run ended.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Gate mismatches and header disagreements, one line each.
    pub mismatches: Vec<String>,
    /// Records that could not be compared (excluded, limit, internal, oracle failure).
    pub not_comparable: Vec<String>,
    /// Modules whose verdict and types matched.
    pub matched: usize,
    /// Rejected modules whose first-error positions differ, one line each (metric only).
    pub first_error_differs: Vec<String>,
    /// Per phase of the agreed rejection: how many have the same first error on both sides.
    pub first_errors: FirstErrors,
    /// Ledger entries that decided a module (a ledgered conformance test), with repeats.
    pub ledger_fired: Vec<String>,
    /// nuni internal errors raised after the compared phase, one line each: always a nuni bug
    /// (exit 1), counted apart from the comparison (the module may still match).
    pub internal: Vec<String>,
    /// Modules the oracle blocked only by imports rejected after the compared phase, one line
    /// each: neither matches nor mismatches (plan M3, "Harness projection through Names").
    pub unjudged: Vec<String>,
    /// The oracle's records.
    pub oracle: Vec<Record>,
    /// nuni's records.
    pub nuni: Vec<Record>,
    /// Facts about nuni's analysis the corpus ledger rules read ([`crate::ledger`]).
    pub facts: Facts,
}

/// Per module, per definition, the root-package values it refers to, as (module, definition).
pub type Refs = BTreeMap<String, BTreeMap<String, Vec<(String, String)>>>;

/// Adds to `set` every definition that refers to one in it, transitively (a fixpoint).
pub fn close_over_refs(refs: &Refs, set: &mut BTreeSet<(String, String)>) {
    loop {
        let before = set.len();
        for (m, defs) in refs {
            for (d, targets) in defs {
                if targets.iter().any(|t| set.contains(t)) {
                    set.insert((m.clone(), d.clone()));
                }
            }
        }
        if set.len() == before {
            break;
        }
    }
}

/// Per root module (by name), what corpus ledger rules need from nuni's analysis.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// The members of its top-level recursive groups of two or more definitions, at least one
    /// of them unannotated, and the top-level definitions holding such a `let` group.
    pub unannotated_recursive: BTreeMap<String, BTreeSet<String>>,
    /// The definitions its Types errors lie in.
    pub type_error_defs: BTreeMap<String, BTreeSet<String>>,
    /// The root modules it imports.
    pub imports: BTreeMap<String, Vec<String>>,
    /// Per definition, the root-package values it refers to, as (module, definition).
    pub refs: Refs,
    /// Its definitions' line ranges (1-based, inclusive), to place an oracle error.
    pub def_lines: BTreeMap<String, Vec<(u32, u32, String)>>,
}

impl Report {
    /// The exit code: 1 on any mismatch, else 2 if anything was not comparable, else 0.
    pub fn exit_code(&self) -> u8 {
        exit_code(
            !self.mismatches.is_empty() || !self.internal.is_empty(),
            !self.not_comparable.is_empty(),
        )
    }
}

/// The harness's exit code: 1 on any mismatch, else 2 if anything was not comparable, else 0.
pub fn exit_code(mismatch: bool, not_comparable: bool) -> u8 {
    if mismatch {
        1
    } else if not_comparable {
        2
    } else {
        0
    }
}

/// The first-error metric by phase (plan M5): of the modules both sides reject at a phase,
/// how many have the same first-error region (indexed as [`Phase::ALL`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FirstErrors([(usize, usize); Phase::ALL.len()]);

impl FirstErrors {
    /// Counts one agreed rejection at `phase`, `exact` when the regions are equal.
    pub fn add(&mut self, phase: Phase, exact: bool) {
        let i = Phase::ALL.iter().position(|&p| p == phase).expect("a phase");
        self.0[i].0 += usize::from(exact);
        self.0[i].1 += 1;
    }

    /// Adds another count.
    pub fn merge(&mut self, other: FirstErrors) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            a.0 += b.0;
            a.1 += b.1;
        }
    }
}

impl std::fmt::Display for FirstErrors {
    /// `first errors as Elm's: syntax 3/4, types 10/12` (phases with a rejection only).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let parts: Vec<String> = Phase::ALL
            .iter()
            .zip(self.0)
            .filter(|(_, (_, n))| *n > 0)
            .map(|(p, (k, n))| format!("{} {k}/{n}", p.as_str()))
            .collect();
        if parts.is_empty() {
            write!(f, "first errors as Elm's: no rejections")
        } else {
            write!(f, "first errors as Elm's: {}", parts.join(", "))
        }
    }
}

/// Many cases' comparisons combined (`corpus check`, `negative check`): each case's lines are
/// prefixed with its ID, and a case that could not be compared at all counts as one
/// not-comparable line.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Cases absorbed.
    pub cases: usize,
    /// Modules that matched.
    pub matched: usize,
    /// Rejections whose first-error positions differ (a metric).
    pub first_error_differs: usize,
    /// The first-error metric by phase.
    pub first_errors: FirstErrors,
    /// Unjudged lines, prefixed.
    pub unjudged: Vec<String>,
    /// Internal-error lines, prefixed.
    pub internal: Vec<String>,
    /// Ledger entries that fired, with repeats.
    pub ledger_fired: Vec<String>,
    /// Mismatch lines, prefixed.
    pub mismatches: Vec<String>,
    /// Not-comparable lines, prefixed.
    pub not_comparable: Vec<String>,
}

impl Tally {
    /// Adds one case.
    pub fn absorb(&mut self, id: &str, report: Result<Report, String>) {
        self.cases += 1;
        match report {
            Ok(r) => {
                self.matched += r.matched;
                self.first_error_differs += r.first_error_differs.len();
                self.first_errors.merge(r.first_errors);
                self.unjudged.extend(r.unjudged.iter().map(|l| format!("{id} {l}")));
                self.internal.extend(r.internal.iter().map(|l| format!("{id} {l}")));
                // `<entry>: <line>` becomes `<entry>: <case> <line>`, naming the member.
                self.ledger_fired.extend(r.ledger_fired.iter().map(|l| match l.split_once(": ") {
                    Some((entry, rest)) => format!("{entry}: {id} {rest}"),
                    None => l.clone(),
                }));
                self.mismatches.extend(r.mismatches.iter().map(|l| format!("{id} {l}")));
                self.not_comparable.extend(r.not_comparable.iter().map(|l| format!("{id} {l}")));
            }
            Err(e) => self.not_comparable.push(format!("{id}: {e}")),
        }
    }

    /// The `MISMATCH …` lines, then the `NOT COMPARED …` lines.
    pub fn listing(&self) -> String {
        let mut out = String::new();
        for l in &self.mismatches {
            out.push_str(&format!("MISMATCH {l}\n"));
        }
        for l in &self.not_comparable {
            out.push_str(&format!("NOT COMPARED {l}\n"));
        }
        for l in &self.unjudged {
            out.push_str(&format!("UNJUDGED {l}\n"));
        }
        for l in &self.internal {
            out.push_str(&format!("INTERNAL {l}\n"));
        }
        out
    }

    /// Adds another tally's lines and its first-error metric (not its counts of cases, matches
    /// and `first_error_differs`).
    pub fn merge(&mut self, other: Tally) {
        self.first_errors.merge(other.first_errors);
        self.mismatches.extend(other.mismatches);
        self.internal.extend(other.internal);
        self.unjudged.extend(other.unjudged);
        self.ledger_fired.extend(other.ledger_fired);
        self.not_comparable.extend(other.not_comparable);
    }

    /// The exit code ([`exit_code`]).
    pub fn exit_code(&self) -> u8 {
        self.exit_code_with(false)
    }

    /// The exit code, with `cannot_judge` counting as not comparable (2).
    pub fn exit_code_with(&self, cannot_judge: bool) -> u8 {
        exit_code(
            !self.mismatches.is_empty() || !self.internal.is_empty(),
            !self.not_comparable.is_empty() || cannot_judge,
        )
    }
}

/// How a run differs from the default: test hooks (all off in normal runs) and the package
/// home.
#[derive(Clone, Debug, Default)]
pub struct Hooks {
    /// The `ELM_HOME` both sides read packages from, instead of the oracle's shared one
    /// (`run --elm-home`: `mega` is compared in the home it was built with).
    pub elm_home: Option<PathBuf>,
    /// Replace every nuni type with a wrong one before comparing.
    pub corrupt_nuni_types: bool,
    /// Corrupt every nuni resolution digest before comparing (Check R must catch it).
    pub corrupt_nuni_resolved: bool,
    /// Drop this module's nuni record before comparing.
    pub drop_nuni_module: Option<String>,
    /// Record a wrong type for the first literal of every typed IR (recheck must catch it).
    pub corrupt_typed_ir: bool,
    /// Add a Names-phase internal error to this module's nuni diagnostics, as a panic in
    /// analysis would (`NUNI_PARITY_INJECT_INTERNAL`, for the CLI tests).
    pub inject_internal: Option<String>,
}

/// Runs and compares one project. `through` is the last phase this milestone checks.
pub fn run_project(
    oracle: &Oracle,
    dir: &Path,
    through: Phase,
    hooks: &Hooks,
) -> Result<Report, OracleError> {
    let home = match &hooks.elm_home {
        Some(h) => h.clone(),
        None => oracle.ensure_elm_home()?,
    };
    let packages = home.join("0.19.1/packages");
    let (project, paths) = nuni_elm_project::load_with(
        dir,
        &nuni_elm_project::Packages { root: &packages, solution: None },
    )
    .map_err(|e| OracleError::Setup(e.to_string()))?;
    let id = project_id(dir, &project.packages[project.root].modules);
    // A home of its own keys the cache by its path: what it holds is not the shared one.
    let extra = hooks.elm_home.as_ref().map(|h| h.display().to_string()).unwrap_or_default();
    let spec =
        RunSpec { elm_home: hooks.elm_home.as_deref(), key_extra: &extra, ..RunSpec::default() };
    let pristine = oracle.run_with(dir, Variant::Pristine, &paths, &spec);
    // Types come from the `exposing (..)` rewrite; a comparison through Syntax needs none, so
    // that build is skipped.
    let typed = if pristine.is_ok() && through >= Phase::Types {
        oracle.run_with(dir, Variant::RewriteExposing, &paths, &spec)
    } else {
        Err(OracleError::Setup("types not needed".into()))
    };
    let targets = home_targets(dir, &packages);
    compare_project(&project, &id, pristine, typed, through, true, hooks, &targets)
}

/// The operator functions of the dependencies of the project at `dir`, from the artifacts its
/// oracle builds left under `packages` (an Elm home's `0.19.1/packages`).
pub fn home_targets(dir: &Path, packages: &Path) -> BTreeSet<String> {
    let pkgs = nuni_elm_project::Packages { root: packages, solution: None };
    let solution = nuni_elm_project::solve(dir, &pkgs).unwrap_or_default();
    let dats: Vec<(String, Vec<u8>)> = solution
        .iter()
        .filter_map(|(n, v)| {
            let dat =
                std::fs::read(packages.join(n).join(v.to_string()).join("artifacts.dat")).ok()?;
            Some((n.clone(), dat))
        })
        .collect();
    dependency_targets(dats.iter().map(|(n, d)| (n.as_str(), d.clone())))
}

/// The [`Facts`] of a project's root modules.
fn facts(result: &nuni_driver::ProjectResult, root: usize) -> Facts {
    let mut f = Facts::default();
    let name_of: BTreeMap<nuni_base::ModuleId, &str> =
        result.modules.iter().map(|m| (m.id, m.name.as_str())).collect();
    for m in result.modules.iter().filter(|m| m.package == root) {
        let imports =
            m.imports.iter().filter_map(|i| name_of.get(i).map(|n| (*n).to_owned())).collect();
        f.imports.insert(m.name.clone(), imports);
        let Some(t) = &m.typed else { continue };
        let hir = &t.hir;
        let name = |d: nuni_ir::DefIndex| match hir.defs[d].name {
            nuni_ir::NO_NAME => "?".to_owned(),
            s => result.interner.resolve(s).to_owned(),
        };
        let mut rec: BTreeSet<String> = hir
            .sccs()
            .filter(|g| g.len() > 1 && g.iter().any(|&d| hir.defs[d].annotation.is_none()))
            .flatten()
            .map(|&d| name(d))
            .collect();
        // Each expression belongs to the definition whose span holds it.
        let mut spans: Vec<(u32, u32, nuni_ir::DefIndex)> = hir
            .defs
            .iter_enumerated()
            // From the annotation, which precedes the definition's name.
            .map(|(i, d)| {
                let start = d.annotation.map_or(d.name_span.0, |a| hir.ann_span[a].0);
                (start.min(d.name_span.0), hir.expr_span[d.body].1, i)
            })
            .collect();
        spans.sort_unstable();
        let holder = |at: u32| {
            let i = spans.partition_point(|&(start, _, _)| start <= at);
            i.checked_sub(1).map(|i| spans[i]).filter(|&(_, end, _)| at <= end).map(|(_, _, d)| d)
        };
        // `let` groups too: a top-level definition holding a recursive `let` group of two or
        // more definitions with an unannotated one is affected the same way.
        for (e, k) in hir.exprs.iter_enumerated() {
            let nuni_ir::ExprKind::Let { defs, .. } = *k else { continue };
            let affected = hir.let_groups(defs).any(|group| {
                group.len() > 1
                    && group
                        .iter()
                        .any(|&d| hir.let_defs[nuni_ir::LetDefId(d)].annotation.is_none())
            });
            if !affected {
                continue;
            }
            if let Some(d) = holder(hir.expr_span[e].0) {
                rec.insert(name(d));
            }
        }
        f.unannotated_recursive.insert(m.name.clone(), rec);
        let mut errs = BTreeSet::new();
        for d in m.diagnostics.iter().filter(|d| d.phase == Phase::Types) {
            errs.insert(holder(d.primary.start).map(name).unwrap_or_default());
        }
        f.type_error_defs.insert(m.name.clone(), errs);
        let mut refs: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for (e, k) in hir.exprs.iter_enumerated() {
            let nuni_ir::ExprKind::Global(g) = *k else { continue };
            if g.item.kind() != nuni_ir::ItemKind::Value {
                continue;
            }
            let Some(d) = holder(hir.expr_span[e].0) else { continue };
            let (Some(target), Some(iface)) =
                (name_of.get(&g.module), result.interfaces.get(g.module.0 as usize))
            else {
                continue;
            };
            let Some(v) = iface.values.get(g.item.index() as usize) else { continue };
            refs.entry(name(d))
                .or_default()
                .push(((*target).to_owned(), result.interner.resolve(v.name).to_owned()));
        }
        f.refs.insert(m.name.clone(), refs);
        let line = |b: u32| m.line_index.elm_position(m.source.bytes(), b).line;
        let lines = spans.iter().map(|&(s, e, d)| (line(s), line(e), name(d))).collect();
        f.def_lines.insert(m.name.clone(), lines);
    }
    f
}

/// Compares nuni on `project` with the oracle's outcomes for it: the pristine build and, when
/// comparing through Types with Gate B (`gate_b`), the `exposing (..)` rewrite. Without Gate B,
/// verdicts through `through` are compared and no types are (the negative suite's mutants have
/// no typed build). `id` names the project in records.
#[allow(clippy::too_many_arguments)]
pub fn compare_project(
    project: &nuni_driver::Project,
    id: &str,
    pristine: Result<crate::oracle::Outcome, OracleError>,
    typed: Result<crate::oracle::Outcome, OracleError>,
    through: Phase,
    gate_b: bool,
    hooks: &Hooks,
    dependency_targets: &BTreeSet<String>,
) -> Result<Report, OracleError> {
    // Types are read only through Types with Gate B on.
    let types_through = if gate_b { through } else { through.min(Phase::Names) };
    let root = &project.packages[project.root];
    let names: Vec<String> = root.modules.iter().map(|m| m.name.clone()).collect();
    // Check R runs through Names and on, given the dependencies' operator functions.
    let check_r = through >= Phase::Names;

    // Oracle side.
    let mut report = Report::default();
    let oracle_records = match pristine {
        Ok(pristine) => {
            let verdicts = module_verdicts(&pristine, &names);
            let typed_error = typed.as_ref().err().map(ToString::to_string);
            let targets =
                check_r.then(|| oracle_targets(dependency_targets, &pristine, &root.name));
            names
                .iter()
                .zip(verdicts)
                .map(|(name, (_, v))| {
                    let mut r = oracle_record(id, name, v, typed.as_ref().ok(), types_through);
                    if let Some(targets) = &targets
                        && r.verdict == Verdict::Accept
                    {
                        // Without a readable `.elmo` Check R cannot run: not comparable.
                        match oracle_digests(&pristine, name, targets) {
                            Ok(d) => r.resolved = d,
                            Err(e) => {
                                r.verdict = Verdict::Excluded;
                                r.reason = Some(format!("oracle-failure: check R: {e}"));
                            }
                        }
                    }
                    // Explain a missing `.elmi` by the failed build; keep any other reason
                    // (such as `unmapped-title`) as it is.
                    if let (Some(e), Verdict::Excluded) = (&typed_error, r.verdict)
                        && r.reason.as_deref().is_some_and(|why| why.contains("no .elmi"))
                    {
                        r.reason =
                            Some(format!("oracle-failure: the rewrite-exposing build failed: {e}"));
                    }
                    r
                })
                .collect::<Vec<_>>()
        }
        Err(OracleError::Failure(why)) => names
            .iter()
            .map(|n| {
                let mut r = Record::new(id, n, Verdict::Excluded);
                r.reason = Some(format!("oracle-failure: {why}"));
                r
            })
            .collect(),
        Err(e) => return Err(e),
    };

    // nuni side.
    let mut result =
        check(project, &Options { retain: Retain::TypedIr, through, ..Options::default() });
    // Each root module's resolved imports of root modules, by name, for the unjudged rule.
    let root_names: BTreeMap<nuni_base::ModuleId, String> = result
        .modules
        .iter()
        .filter(|m| m.package == project.root)
        .map(|m| (m.id, m.name.clone()))
        .collect();
    let imports: BTreeMap<String, Vec<String>> = result
        .modules
        .iter()
        .filter(|m| m.package == project.root)
        .map(|m| {
            (m.name.clone(), m.imports.iter().filter_map(|i| root_names.get(i).cloned()).collect())
        })
        .collect();
    // Elm built every dependency module it read: one nuni does not accept is a mismatch.
    for m in result.modules.iter().filter(|m| m.package != project.root && !m.hidden) {
        if m.verdict != NuniVerdict::Accept {
            let first = m.diagnostics.first().map_or(String::new(), |d| format!(": {}", d.message));
            report.mismatches.push(format!(
                "dependency {} {}: nuni says {:?}, but Elm built it{first}",
                project.packages[m.package].name, m.name, m.verdict
            ));
        }
    }
    // I7: every accepted module's typed IR is internally consistent (dependencies' too). A
    // rejected module's is not: inference poisons only the two roots of a failed unification.
    if hooks.corrupt_typed_ir {
        for t in result.modules.iter_mut().filter_map(|m| m.typed.as_mut()) {
            let lit = t
                .hir
                .exprs
                .iter_enumerated()
                .find(|(_, k)| matches!(k, nuni_ir::ExprKind::Literal(_)));
            if let Some((e, _)) = lit {
                t.expr_type[e] = t.types.intern(nuni_ir::TypeNode::Unit);
            }
        }
    }
    // Accepted modules free of Types errors: a dependency's Types errors do not reject it (Elm
    // built it), and its typed IR is then partly poison.
    let rechecked = result.modules.iter().filter(|m| {
        m.verdict == NuniVerdict::Accept && m.diagnostics.iter().all(|d| d.phase != Phase::Types)
    });
    for m in rechecked {
        let Some(t) = &m.typed else { continue };
        // The root package's modules, through Types: a dependency may import a trusted
        // dependency module with Types errors, whose poison then reaches it.
        let inferred = m.package == project.root && through >= Phase::Types;
        if inferred && let Err(e) = nuni_recheck::poison_free(t) {
            report.mismatches.push(format!(
                "recheck {} {}: accepted, but {}",
                project.packages[m.package].name, m.name, e.message
            ));
        }
        if let Err(errors) = nuni_recheck::recheck(t, &result.interfaces) {
            report.mismatches.push(format!(
                "recheck {} {}: {} inconsistencies, first: {}",
                project.packages[m.package].name,
                m.name,
                errors.len(),
                errors[0].message
            ));
        }
    }
    report.facts = facts(&result, project.root);
    result.modules.retain(|m| m.package == project.root);
    if let Some(name) = &hooks.inject_internal {
        for m in result.modules.iter_mut().filter(|m| &m.name == name) {
            m.diagnostics.push(nuni_base::Diagnostic::internal(
                Phase::Names,
                nuni_base::Span::new(m.file, 0, 0),
                "internal error: injected by NUNI_PARITY_INJECT_INTERNAL".to_owned(),
            ));
            m.verdict = nuni_driver::verdict(&m.diagnostics);
        }
    }
    let mut internal_late = Vec::new();
    let mut nuni_records: Vec<Record> = result
        .modules
        .iter()
        .map(|m| {
            let projected =
                nuni_suite::runner::projected_verdict(m.verdict, &m.diagnostics, through);
            // Every internal error fails the run (M2-D4), even on a module rejected earlier
            // (the driver analyzes syntax-broken modules too); one that still decides the
            // verdict is reported by the comparison instead.
            if m.diagnostics.iter().any(|d| d.kind == DiagKind::Internal)
                && projected != NuniVerdict::Internal
            {
                internal_late.push(format!(
                    "{}: nuni internal error (after {})",
                    m.name,
                    through.as_str()
                ));
            }
            let (verdict, phase) = match projected {
                NuniVerdict::Accept => (Verdict::Accept, None),
                NuniVerdict::Reject(p) => (Verdict::Reject, Some(p)),
                NuniVerdict::Blocked => (Verdict::Blocked, None),
                NuniVerdict::ProjectError => (Verdict::ProjectError, None),
                NuniVerdict::Limit => (Verdict::Limit, None),
                NuniVerdict::Internal => (Verdict::Internal, None),
            };
            let mut r = Record::new(id, &m.name, verdict);
            r.phase = phase;
            r.first_error = nuni_suite::runner::first_error(m, phase).map(Region::from);
            if verdict == Verdict::Accept && types_through >= Phase::Types {
                r.types = module_types(m, &result.interner);
            }
            if verdict == Verdict::Accept && check_r {
                r.resolved = nuni_suite::extract::module_digests(m, &result);
            }
            r
        })
        .collect();
    if hooks.corrupt_nuni_resolved {
        for r in &mut nuni_records {
            for d in r.resolved.values_mut() {
                d.push_str(" corrupted");
            }
        }
    }
    if hooks.corrupt_nuni_types {
        for r in &mut nuni_records {
            for t in r.types.values_mut() {
                *t = "elm/core:Basics.Never".into();
            }
        }
    }
    if let Some(drop) = &hooks.drop_nuni_module {
        nuni_records.retain(|r| &r.module != drop);
    }

    let unjudged = unjudged(&oracle_records, &imports, through);
    compare_judged(&oracle_records, &nuni_records, through, &unjudged, &mut report);
    report.internal.extend(internal_late);

    report.oracle = oracle_records;
    report.nuni = nuni_records;
    Ok(report)
}

fn project_id(dir: &Path, modules: &[nuni_driver::ModuleSource]) -> String {
    let mut h = Sha256::new();
    for m in modules {
        h.update(m.name.as_bytes());
        h.update([0]);
        h.update(&m.bytes);
        h.update([0]);
    }
    let digest: String = h.finalize().iter().take(6).map(|b| format!("{b:02x}")).collect();
    let rel = dir
        .canonicalize()
        .ok()
        .and_then(|d| {
            let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().ok()?;
            d.strip_prefix(repo).ok().map(|p| p.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| dir.to_string_lossy().into_owned());
    format!("test:{rel}@{digest}")
}

fn oracle_record(
    id: &str,
    name: &str,
    v: OracleVerdict,
    typed: Option<&crate::oracle::Outcome>,
    through: Phase,
) -> Record {
    match v {
        OracleVerdict::Accept => {
            let mut r = Record::new(id, name, Verdict::Accept);
            let bytes = typed.and_then(|t| t.elmi.get(&elmi_name(name)));
            match bytes.map(|b| nuni_base::on_big_stack(|| elmbin::read_elmi(b))) {
                Some(Ok(iface)) => {
                    for (n, ann) in &iface.values {
                        r.types.insert(
                            n.clone(),
                            normalize(&elmbin::to_raw(&ann.tipe, Aliases::Expand)).to_string(),
                        );
                        r.types_alias.insert(
                            n.clone(),
                            normalize(&elmbin::to_raw(&ann.tipe, Aliases::Keep)).to_string(),
                        );
                    }
                }
                Some(Err(e)) => {
                    r.verdict = Verdict::Excluded;
                    r.reason = Some(format!("oracle-failure: undecodable .elmi: {e}"));
                }
                None if through < Phase::Types => {}
                None => {
                    r.verdict = Verdict::Excluded;
                    r.reason =
                        Some("oracle-failure: no .elmi from the rewrite-exposing build".into());
                }
            }
            r
        }
        OracleVerdict::Reject(phase, ((sl, sc), (el, ec))) => {
            let mut r = Record::new(id, name, Verdict::Reject);
            r.phase = Some(phase);
            r.first_error = Some(Region { start: [sl, sc], end: [el, ec] });
            r
        }
        OracleVerdict::Blocked => Record::new(id, name, Verdict::Blocked),
        OracleVerdict::ProjectError => Record::new(id, name, Verdict::ProjectError),
        OracleVerdict::Excluded(why) => {
            let mut r = Record::new(id, name, Verdict::Excluded);
            r.reason = Some(why);
            r
        }
    }
}

/// Applies the milestone projection to an oracle record: a rejection in a phase this
/// milestone does not check yet counts as accept (its types are then unknown).
pub fn project(r: &Record, through: Phase) -> (Verdict, Option<Phase>) {
    match (r.verdict, r.phase) {
        (Verdict::Reject, Some(p)) if p > through => (Verdict::Accept, None),
        // Through Syntax, a blocked module and a cycle member parsed: Elm reports every
        // bad-syntax module (plan M2-D4). `excluded` stays excluded: a cycle hides others'
        // syntax (`Build.hs:574-585`).
        (Verdict::Blocked | Verdict::ProjectError, _) if through < Phase::Imports => {
            (Verdict::Accept, None)
        }
        (v, p) => (v, p),
    }
}

/// A verdict as people read it: `accept`, `reject (types)`, `excluded`.
fn show((v, p): (Verdict, Option<Phase>)) -> String {
    let name = match v {
        Verdict::Accept => "accept",
        Verdict::Reject => "reject",
        Verdict::Blocked => "blocked",
        Verdict::ProjectError => "project-error",
        Verdict::Limit => "limit",
        Verdict::Internal => "internal",
        Verdict::Excluded => "excluded",
    };
    match p {
        Some(p) if v == Verdict::Reject => format!("{name} ({})", p.as_str()),
        _ => name.to_owned(),
    }
}

/// The first line of a reason, at most 160 characters: an oracle failure's reason can hold
/// Elm's whole JSON report, which stays in the records.
fn brief(reason: &str) -> String {
    let line = reason.lines().next().unwrap_or("").trim_end();
    match line.char_indices().nth(160) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line.to_owned(),
    }
}

fn not_comparable(v: Verdict) -> bool {
    matches!(v, Verdict::Excluded | Verdict::Limit | Verdict::Internal)
}

/// The oracle's operator functions for a root package: the dependencies' (`deps`, from their
/// `artifacts.dat`), plus those the root's own modules declare (their `.elmi`), plus
/// `Basics.negate`.
fn oracle_targets(
    deps: &BTreeSet<String>,
    pristine: &crate::oracle::Outcome,
    root: &str,
) -> BTreeSet<String> {
    let pkg = if root.contains('/') { root } else { "app" };
    let mut out = deps.clone();
    out.insert("elm/core:Basics.negate".to_owned());
    for (file, bytes) in &pristine.elmi {
        let module = file.trim_end_matches(".elmi").replace('-', ".");
        if let Ok(i) = elmbin::read_elmi(bytes) {
            out.extend(i.binops.into_iter().map(|(_, b)| format!("{pkg}:{module}.{}", b.func)));
        }
    }
    out
}

/// The oracle's digests of a module's definitions, from its `.elmo` (empty if it has none).
fn oracle_digests(
    pristine: &crate::oracle::Outcome,
    module: &str,
    targets: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, String> {
    let file = format!("{}.elmo", module.replace('.', "-"));
    let bytes = pristine.elmo.get(&file).ok_or_else(|| format!("no {file}"))?;
    let defs = nuni_base::on_big_stack(|| crate::elmo::read_elmo(bytes))
        .map_err(|e| format!("{file}: {e}"))?;
    Ok(defs.iter().map(|d| (d.global.name.clone(), crate::elmo::digest(d, targets))).collect())
}

/// The operator functions of packages, from their `artifacts.dat` files (`(package, bytes)`):
/// the dependency side of [`compare_project`]'s Check R.
pub fn dependency_targets<'a>(
    dats: impl IntoIterator<Item = (&'a str, Vec<u8>)>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (pkg, dat) in dats {
        if let Ok(t) = crate::elmo::artifacts_targets(&dat, pkg) {
            out.extend(t);
        }
    }
    out
}

/// Joins and compares records, appending to `report`.
pub fn compare(oracle: &[Record], nuni: &[Record], through: Phase, report: &mut Report) {
    compare_judged(oracle, nuni, through, &BTreeSet::new(), report);
}

/// The unjudged modules (plan M3, "Harness projection through Names"): from Imports on, an
/// oracle-`blocked` module whose blocking imports (by nuni's resolution) were each rejected
/// in a phase after `through`, or are unjudged themselves, in topological order. Nothing can
/// be said of such a module until the phases after `through` are checked.
pub fn unjudged(
    oracle: &[Record],
    imports: &BTreeMap<String, Vec<String>>,
    through: Phase,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if through < Phase::Imports {
        return out;
    }
    let by: BTreeMap<&str, &Record> = oracle.iter().map(|r| (r.module.as_str(), r)).collect();
    // A fixed point is the topological order's result, without sorting.
    loop {
        let before = out.len();
        for r in oracle.iter().filter(|r| r.verdict == Verdict::Blocked) {
            if out.contains(&r.module) {
                continue;
            }
            let blocking: Vec<&String> = imports
                .get(&r.module)
                .into_iter()
                .flatten()
                .filter(|i| by.get(i.as_str()).is_some_and(|o| o.verdict != Verdict::Accept))
                .collect();
            let late = |i: &String| {
                out.contains(i)
                    || by.get(i.as_str()).is_some_and(|o| {
                        o.verdict == Verdict::Reject && o.phase.is_some_and(|p| p > through)
                    })
            };
            if !blocking.is_empty() && blocking.iter().all(|i| late(i)) {
                out.insert(r.module.clone());
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

/// [`compare`], with the [`unjudged`] modules set aside (a nuni `blocked` still matches).
pub fn compare_judged(
    oracle: &[Record],
    nuni: &[Record],
    through: Phase,
    unjudged: &BTreeSet<String>,
    report: &mut Report,
) {
    let by = |rs: &[Record]| -> BTreeMap<String, Record> {
        rs.iter().map(|r| (r.module.clone(), r.clone())).collect()
    };
    let (o, n) = (by(oracle), by(nuni));
    let modules: BTreeSet<&String> = o.keys().chain(n.keys()).collect();
    for m in modules {
        let (Some(or), Some(nr)) = (o.get(m), n.get(m)) else {
            let side = if o.contains_key(m) { "nuni" } else { "the oracle" };
            report.mismatches.push(format!("{m}: no record from {side}"));
            continue;
        };
        if unjudged.contains(m) && nr.verdict != Verdict::Blocked {
            report.unjudged.push(format!(
                "{m}: oracle blocked by imports rejected after {}",
                through.as_str()
            ));
            continue;
        }
        if not_comparable(or.verdict) || not_comparable(nr.verdict) {
            let side = |r: &Record| match &r.reason {
                Some(why) => format!("{} ({})", show((r.verdict, r.phase)), brief(why)),
                None => show((r.verdict, r.phase)),
            };
            report.not_comparable.push(format!("{m}: oracle {}, nuni {}", side(or), side(nr)));
            continue;
        }
        // Both sides are projected: a rejection in a phase after `through` counts as accept.
        let ov = project(or, through);
        let nv = project(nr, through);
        let projected = ov != (or.verdict, or.phase) || nv != (nr.verdict, nr.phase);
        if ov != nv {
            report.mismatches.push(format!("{m}: oracle {}, nuni {}", show(ov), show(nv)));
            continue;
        }
        if ov.0 == Verdict::Reject
            && let Some(p) = ov.1
        {
            report.first_errors.add(p, or.first_error == nr.first_error);
        }
        if or.first_error != nr.first_error && ov.0 == Verdict::Reject {
            // The whole region: two errors can start at the same place and end apart.
            let at = |r: &Record| {
                r.first_error
                    .map_or("none".to_owned(), |g| nuni_suite::header::Region::from(g).to_string())
            };
            report.first_error_differs.push(format!("{m}: oracle {}, nuni {}", at(or), at(nr)));
        }
        // Check R: the definitions of a module both sides accept (not projected), through
        // Names and on, when the oracle's `.elmo` was read.
        if ov.0 == Verdict::Accept
            && !projected
            && through >= Phase::Names
            && !or.resolved.is_empty()
        {
            let mut ok = true;
            for (d, nd) in &nr.resolved {
                match or.resolved.get(d) {
                    Some(od) if od == nd => {}
                    od => {
                        ok = false;
                        report
                            .mismatches
                            .push(format!("{m}.{d}: oracle resolves {od:?}, nuni {nd:?}"));
                    }
                }
            }
            if !ok {
                continue;
            }
        }
        // Gate B: accepted modules whose types are known on both sides (not projected), when
        // the comparison goes through Types.
        if ov.0 == Verdict::Accept && !projected && through >= Phase::Types {
            let defs: BTreeSet<&String> = or.types.keys().chain(nr.types.keys()).collect();
            let mut ok = true;
            for d in defs {
                match (or.types.get(d), nr.types.get(d)) {
                    (Some(a), Some(b)) if same(a, b).unwrap_or(false) => {}
                    (a, b) => {
                        ok = false;
                        report.mismatches.push(format!("{m}.{d}: oracle {a:?}, nuni {b:?}"));
                    }
                }
            }
            if !ok {
                continue;
            }
        }
        report.matched += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(module: &str, v: Verdict, phase: Option<Phase>, types: &[(&str, &str)]) -> Record {
        let mut r = Record::new("p", module, v);
        r.phase = phase;
        r.types = types.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect();
        r
    }

    #[test]
    fn agreed_rejections_count_their_first_errors_by_phase() {
        let region = |l| Some(Region { start: [l, 1], end: [l, 2] });
        let mut o = [
            rec("A", Verdict::Reject, Some(Phase::Types), &[]),
            rec("B", Verdict::Reject, Some(Phase::Types), &[]),
            rec("C", Verdict::Accept, None, &[]),
        ];
        let mut n = o.clone();
        o[0].first_error = region(3);
        n[0].first_error = region(3);
        o[1].first_error = region(4);
        n[1].first_error = region(5);
        let mut r = Report::default();
        compare(&o, &n, Phase::Types, &mut r);
        assert_eq!(r.first_errors.to_string(), "first errors as Elm's: types 1/2");
    }

    #[test]
    fn first_errors_count_by_phase() {
        let mut f = FirstErrors::default();
        assert_eq!(f.to_string(), "first errors as Elm's: no rejections");
        f.add(Phase::Types, true);
        f.add(Phase::Types, false);
        f.add(Phase::Syntax, true);
        let mut g = FirstErrors::default();
        g.add(Phase::Types, true);
        f.merge(g);
        assert_eq!(f.to_string(), "first errors as Elm's: syntax 1/1, types 2/3");
    }

    #[test]
    fn modules_blocked_only_by_later_rejections_are_unjudged_down_a_chain() {
        // A is rejected at Types; B imports A and C imports B: both blocked by the oracle,
        // and through Names nothing can be said of them. E is rejected at Names, so D (which
        // imports it) is judged; F imports A and E, so one blocking import is judged.
        let o = [
            rec("A", Verdict::Reject, Some(Phase::Types), &[]),
            rec("B", Verdict::Blocked, None, &[]),
            rec("C", Verdict::Blocked, None, &[]),
            rec("D", Verdict::Blocked, None, &[]),
            rec("E", Verdict::Reject, Some(Phase::Names), &[]),
            rec("F", Verdict::Blocked, None, &[]),
        ];
        let imports: BTreeMap<String, Vec<String>> =
            [("B", vec!["A"]), ("C", vec!["B"]), ("D", vec!["E"]), ("F", vec!["A", "E"])]
                .into_iter()
                .map(|(m, is)| (m.to_owned(), is.into_iter().map(str::to_owned).collect()))
                .collect();
        let u = unjudged(&o, &imports, Phase::Names);
        assert_eq!(u.into_iter().collect::<Vec<_>>(), ["B", "C"]);
        // Through Types, A's rejection is judged: nothing is unjudged.
        assert!(unjudged(&o, &imports, Phase::Types).is_empty());
        // nuni accepts B and C (it does not check Types): unjudged, not mismatches; nuni
        // blocking D and F matches.
        let mut n = o.clone();
        n[0] = rec("A", Verdict::Accept, None, &[]);
        n[1] = rec("B", Verdict::Accept, None, &[]);
        n[2] = rec("C", Verdict::Accept, None, &[]);
        let mut r = Report::default();
        compare_judged(&o, &n, Phase::Names, &unjudged(&o, &imports, Phase::Names), &mut r);
        assert_eq!(
            (r.mismatches.len(), r.unjudged.len(), r.matched),
            (0, 2, 4),
            "{:?}",
            r.mismatches
        );
    }

    #[test]
    fn check_r_names_a_differing_or_missing_definition() {
        let mut o = rec("M", Verdict::Accept, None, &[]);
        o.resolved =
            [("d", "a ; "), ("e", "b ; ")].map(|(k, v)| (k.to_owned(), v.to_owned())).into();
        // The same digests match.
        let mut r = Report::default();
        compare(std::slice::from_ref(&o), std::slice::from_ref(&o), Phase::Names, &mut r);
        assert_eq!((r.matched, r.mismatches.len()), (1, 0));
        // A differing digest, and a definition the oracle lacks, are each named.
        let mut n = o.clone();
        n.resolved.insert("d".into(), "other ; ".into());
        n.resolved.insert("f".into(), "c ; ".into());
        let mut r = Report::default();
        compare(std::slice::from_ref(&o), std::slice::from_ref(&n), Phase::Names, &mut r);
        assert_eq!(r.matched, 0);
        assert!(r.mismatches.iter().any(|m| m.starts_with("M.d:")), "{:?}", r.mismatches);
        assert!(r.mismatches.iter().any(|m| m.starts_with("M.f:")), "{:?}", r.mismatches);
        // A module nuni gives no digests (it defines no values; the oracle's `.elmo` has its
        // constructors) matches: Check R compares nuni's definitions.
        let mut n = o.clone();
        n.resolved.clear();
        let mut r = Report::default();
        compare(std::slice::from_ref(&o), std::slice::from_ref(&n), Phase::Names, &mut r);
        assert_eq!((r.matched, r.mismatches.len()), (1, 0), "{:?}", r.mismatches);
        // Through Imports, Check R does not run.
        let mut r = Report::default();
        compare(std::slice::from_ref(&o), std::slice::from_ref(&n), Phase::Imports, &mut r);
        assert_eq!(r.matched, 1);
    }

    #[test]
    fn matching_records_match_and_mismatches_are_named() {
        let o = [
            rec("A", Verdict::Accept, None, &[("x", "number0")]),
            rec("B", Verdict::Reject, Some(Phase::Names), &[]),
        ];
        let mut r = Report::default();
        compare(&o, &o, Phase::Types, &mut r);
        assert_eq!((r.matched, r.mismatches.len(), r.exit_code()), (2, 0, 0));
        let n = [
            rec("A", Verdict::Accept, None, &[("x", "t0")]),
            rec("B", Verdict::Reject, Some(Phase::Types), &[]),
        ];
        let mut r = Report::default();
        compare(&o, &n, Phase::Types, &mut r);
        assert_eq!(r.mismatches.len(), 2, "{:?}", r.mismatches);
        assert_eq!(r.exit_code(), 1);
    }

    #[test]
    fn both_sides_are_projected_and_projected_types_are_not_compared() {
        // Checking only syntax: a names rejection on either side counts as accept.
        let o = [rec("A", Verdict::Reject, Some(Phase::Names), &[])];
        let n = [rec("A", Verdict::Accept, None, &[("x", "t0")])];
        let mut r = Report::default();
        compare(&o, &n, Phase::Syntax, &mut r);
        assert!(r.mismatches.is_empty(), "{:?}", r.mismatches);
        let n = [rec("A", Verdict::Reject, Some(Phase::Names), &[])];
        let o = [rec("A", Verdict::Accept, None, &[("x", "t0")])];
        let mut r = Report::default();
        compare(&o, &n, Phase::Syntax, &mut r);
        assert!(r.mismatches.is_empty(), "{:?}", r.mismatches);
        // A syntax rejection is still compared.
        let n = [rec("A", Verdict::Reject, Some(Phase::Syntax), &[])];
        let mut r = Report::default();
        compare(&o, &n, Phase::Syntax, &mut r);
        assert_eq!(r.mismatches.len(), 1);
    }

    #[test]
    fn a_module_on_one_side_only_is_a_mismatch() {
        let o = [rec("A", Verdict::Accept, None, &[]), rec("B", Verdict::Accept, None, &[])];
        let n = [rec("A", Verdict::Accept, None, &[])];
        let mut r = Report::default();
        compare(&o, &n, Phase::Types, &mut r);
        assert!(r.mismatches.iter().any(|m| m.starts_with("B:")), "{:?}", r.mismatches);
    }

    #[test]
    fn later_phases_are_projected_and_excluded_records_exit_2() {
        let o = [
            rec("A", Verdict::Reject, Some(Phase::Patterns), &[]),
            rec("B", Verdict::Excluded, None, &[]),
        ];
        let n = [rec("A", Verdict::Accept, None, &[]), rec("B", Verdict::Accept, None, &[])];
        let mut r = Report::default();
        compare(&o, &n, Phase::Types, &mut r);
        assert!(r.mismatches.is_empty(), "{:?}", r.mismatches);
        assert_eq!(r.not_comparable.len(), 1);
        assert_eq!(r.exit_code(), 2);
    }

    #[test]
    fn late_limits_and_internals_do_not_decide_the_nuni_verdict() {
        use nuni_base::{Diagnostic, FileId, Span, codes};
        let at = Span::new(FileId(0), 0, 0);
        let limit = Diagnostic::limit(Phase::Types, codes::NESTING_LIMIT, at, "x");
        let internal = Diagnostic::internal(Phase::Names, at, "x");
        let syntax = Diagnostic::error(Phase::Syntax, codes::PARSE_ERROR, at, "x");
        assert_eq!(
            nuni_suite::runner::projected_verdict(
                NuniVerdict::Limit,
                std::slice::from_ref(&limit),
                Phase::Syntax
            ),
            NuniVerdict::Accept
        );
        assert_eq!(
            nuni_suite::runner::projected_verdict(
                NuniVerdict::Limit,
                std::slice::from_ref(&limit),
                Phase::Types
            ),
            NuniVerdict::Limit
        );
        assert_eq!(
            nuni_suite::runner::projected_verdict(
                NuniVerdict::Internal,
                std::slice::from_ref(&internal),
                Phase::Syntax
            ),
            NuniVerdict::Accept
        );
        assert_eq!(
            nuni_suite::runner::projected_verdict(
                NuniVerdict::Reject(Phase::Syntax),
                &[internal, syntax],
                Phase::Syntax
            ),
            NuniVerdict::Reject(Phase::Syntax)
        );
    }

    /// Plan M2-D4: through Syntax an oracle `blocked` or `project-error` counts as accept, and
    /// types are not compared below Types.
    #[test]
    fn through_syntax_blocked_and_cycles_accept_and_types_are_skipped() {
        let o = [
            rec("A", Verdict::Blocked, None, &[]),
            rec("B", Verdict::ProjectError, None, &[]),
            rec("C", Verdict::Accept, None, &[("x", "number0")]),
        ];
        let n = [
            rec("A", Verdict::Accept, None, &[]),
            rec("B", Verdict::Accept, None, &[]),
            rec("C", Verdict::Accept, None, &[("x", "elm/core:Basics.Never")]),
        ];
        let mut r = Report::default();
        compare(&o, &n, Phase::Syntax, &mut r);
        assert!(r.mismatches.is_empty(), "{:?}", r.mismatches);
        assert_eq!(r.matched, 3);
        // Through Imports, a blocked module is compared as blocked again.
        let mut r = Report::default();
        compare(&o[..1], &n[..1], Phase::Imports, &mut r);
        assert_eq!(r.mismatches.len(), 1, "{:?}", r.mismatches);
        // Through Types, the wrong type is a mismatch.
        let mut r = Report::default();
        compare(&o[2..], &n[2..], Phase::Types, &mut r);
        assert_eq!(r.mismatches.len(), 1, "{:?}", r.mismatches);
    }
}
