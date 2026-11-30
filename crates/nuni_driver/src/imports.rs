//! The import graph: each import resolved against its package's scope as elm 0.19.1's
//! builder resolves it, and import cycles.
//!
//! Resolution (`builder/src/Build.hs:268-309`, `crawlModule`), for a name imported by a module
//! of package `P`:
//! 1. one module of `P` has the name: it, unless a direct dependency of `P` also exposes the
//!    name (ambiguous);
//! 2. several modules of `P` have it (from different source directories): ambiguous-local;
//! 3. otherwise the direct dependencies that expose it: one is the module, several are
//!    ambiguous-foreign;
//! 4. otherwise `Elm.Kernel.X` in a kernel package, if the package is a dependency or has
//!    `src/Elm/Kernel/X.js`: a kernel module, which is not a node of the graph;
//! 5. otherwise not found.
//!
//! A module of `P` whose name a direct dependency exposes is *shadowed*: Elm never reads it
//! (its crawl stops at the ambiguity), so it has no edges and is never analyzed.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Diagnostic, Phase, Span, codes};

use crate::Project;

/// One `import` of a module, as written (or implied by the default imports).
pub(crate) struct Import {
    pub name: String,
    /// The module name in the import; empty for a default import (Elm's `A.zero`).
    pub span: Span,
}

/// What an import resolves to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Target {
    /// A module, by slot.
    Module(usize),
    /// A kernel module (`Elm.Kernel.X` backed by `X.js`).
    Kernel,
    /// An import error, reported on the importer.
    Problem,
}

/// Every package's import scope: its own modules by name, and its direct dependencies'
/// exposed modules.
pub(crate) struct Scope<'a> {
    project: &'a Project,
    /// Per slot: its package.
    package: Vec<usize>,
    /// Slots by (package, module name); several for a name in two source directories.
    by_name: HashMap<(usize, &'a str), Vec<usize>>,
    /// Per package: its direct dependencies' exposed modules, each with the slots exposing it.
    foreign: Vec<HashMap<&'a str, Vec<usize>>>,
}

/// What [`Scope::new`] reads of the modules of `order`: each one's package and name.
pub(crate) fn scope_inputs(
    project: &Project,
    order: &[(usize, usize)],
) -> (Vec<usize>, Vec<String>) {
    order.iter().map(|&(p, m)| (p, project.packages[p].modules[m].name.clone())).unzip()
}

impl<'a> Scope<'a> {
    /// The scope of every slot `i`, named `names[i]`, of package `package[i]`.
    pub(crate) fn new(project: &'a Project, package: Vec<usize>, names: &'a [String]) -> Scope<'a> {
        let mut by_name: HashMap<(usize, &str), Vec<usize>> = HashMap::default();
        for (i, n) in names.iter().enumerate() {
            by_name.entry((package[i], n.as_str())).or_default().push(i);
        }
        let foreign = project
            .packages
            .iter()
            .map(|pkg| {
                let mut f: HashMap<&str, Vec<usize>> = HashMap::default();
                for &d in &pkg.direct_deps {
                    for e in &project.packages[d].exposed {
                        // An `elm.json` may list a module twice; Elm reads the list into a set
                        // (`Outline.flattenExposed` into `Map.fromKeys`).
                        if let Some(slots) = by_name.get(&(d, e.as_str())) {
                            let entry = f.entry(e.as_str()).or_default();
                            if !entry.contains(&slots[0]) {
                                entry.push(slots[0]);
                            }
                        }
                    }
                }
                f
            })
            .collect();
        Scope { project, package, by_name, foreign }
    }

    /// The direct dependency of slot `i`'s package that exposes a module of its name, if one
    /// does (the first, by package order).
    pub(crate) fn shadowed(&self, i: usize, name: &str) -> Option<usize> {
        self.foreign[self.package[i]].get(name).map(|slots| self.package[slots[0]])
    }

    /// Resolves slot `i`'s imports; import errors go to `diagnostics`.
    pub(crate) fn resolve(
        &self,
        i: usize,
        imports: &[Import],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<Target> {
        let p = self.package[i];
        let pkg = &self.project.packages[p];
        let pkg_of = |slot: usize| self.project.packages[self.package[slot]].name.as_str();
        let mut targets = Vec::with_capacity(imports.len());
        for imp in imports {
            let name = imp.name.as_str();
            let local = self.by_name.get(&(p, name)).map_or(&[][..], |v| &v[..]);
            let dep = self.foreign[p].get(name).map_or(&[][..], |v| &v[..]);
            let mut problem = |code, msg: String| {
                diagnostics.push(Diagnostic::error(Phase::Imports, code, imp.span, msg));
                Target::Problem
            };
            let t = match (local, dep) {
                ([m], []) => Target::Module(*m),
                ([_], [d, ..]) => problem(
                    codes::IMPORT_AMBIGUOUS,
                    format!(
                        "`{name}` is a module of this project and also a module of {}",
                        pkg_of(*d)
                    ),
                ),
                ([_, _, ..], _) => problem(
                    codes::IMPORT_AMBIGUOUS_LOCAL,
                    format!("several source directories define a `{name}` module"),
                ),
                ([], [d]) => Target::Module(*d),
                ([], [_, _, ..]) => {
                    let pkgs: Vec<&str> = dep.iter().map(|&d| pkg_of(d)).collect();
                    problem(
                        codes::IMPORT_AMBIGUOUS_FOREIGN,
                        format!(
                            "several dependencies expose a `{name}` module: {}",
                            pkgs.join(", ")
                        ),
                    )
                }
                ([], []) => {
                    // A dependency's kernel import always resolves: its `.js` may be another
                    // kernel package's (elm/html imports `Elm.Kernel.VirtualDom`;
                    // `Elm/Details.hs:588-633`, `SKernelForeign`). The root needs its own
                    // `src/Elm/Kernel/X.js` (`Build.hs:302-305`).
                    let kernel = name.starts_with("Elm.Kernel.")
                        && crate::parse_options(&pkg.name).kernel
                        && (p != self.project.root || pkg.kernel_modules.iter().any(|k| k == name));
                    if kernel {
                        Target::Kernel
                    } else {
                        problem(
                            codes::IMPORT_NOT_FOUND,
                            format!("I cannot find a `{name}` module to import"),
                        )
                    }
                }
            };
            targets.push(t);
        }
        targets
    }
}

/// Members of import cycles among reachable slots (Tarjan's algorithm, iterative): every
/// strongly connected component with more than one member, or a module importing itself
/// (`Build.hs:612-631` reports a `CyclicSCC`, which includes a self-loop).
pub(crate) fn cycles(targets: &[Vec<Target>], reachable: &[bool]) -> Vec<bool> {
    const UNSEEN: u32 = u32::MAX;
    let n = targets.len();
    let edges = |v: usize| {
        targets[v].iter().filter_map(|t| match *t {
            Target::Module(m) => Some(m),
            _ => None,
        })
    };
    let mut index = vec![UNSEEN; n];
    let mut low = vec![0u32; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    let mut in_cycle = vec![false; n];
    let mut next = 0u32;
    // (vertex, position in its edge list)
    let mut call: Vec<(usize, usize)> = Vec::new();
    for root in (0..n).filter(|&v| reachable[v]) {
        if index[root] != UNSEEN {
            continue;
        }
        call.push((root, 0));
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&mut (v, ref mut pos)) = call.last_mut() {
            // The next module edge of `v`, from `pos` on (linear in its imports overall).
            let next_edge = targets[v][*pos..].iter().position(|t| matches!(t, Target::Module(_)));
            if let Some(k) = next_edge {
                let Target::Module(w) = targets[v][*pos + k] else { unreachable!() };
                *pos += k + 1;
                if index[w] == UNSEEN {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    call.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            call.pop();
            if let Some(&(parent, _)) = call.last() {
                low[parent] = low[parent].min(low[v]);
            }
            if low[v] == index[v] {
                let mut members = Vec::new();
                loop {
                    let w = stack.pop().expect("v is on the stack");
                    on_stack[w] = false;
                    members.push(w);
                    if w == v {
                        break;
                    }
                }
                let self_loop = edges(v).any(|w| w == v);
                if members.len() > 1 || self_loop {
                    for w in members {
                        in_cycle[w] = true;
                    }
                }
            }
        }
    }
    in_cycle
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[&[usize]]) -> Vec<Vec<Target>> {
        edges.iter().map(|es| es.iter().map(|&e| Target::Module(e)).collect()).collect()
    }

    #[test]
    fn tarjan_finds_every_cycle_and_self_import() {
        // 0 -> 1 -> 2 -> 0 is a cycle; 3 -> 3 imports itself; 4 -> 0 depends on the cycle;
        // 5 -> 6 is acyclic.
        let g = graph(&[&[1], &[2], &[0], &[3], &[0], &[6], &[]]);
        let c = cycles(&g, &[true; 7]);
        assert_eq!(c, [true, true, true, true, false, false, false]);
        // Unreachable modules are not part of the graph.
        let c = cycles(&g, &[false, false, false, true, false, true, true]);
        assert_eq!(c, [false, false, false, true, false, false, false]);
    }

    #[test]
    fn tarjan_is_iterative() {
        // A 200,000-long chain closed into a cycle, and a chain with no cycle.
        let n = 200_000;
        let mut g: Vec<Vec<Target>> = (0..n).map(|i| vec![Target::Module((i + 1) % n)]).collect();
        assert!(cycles(&g, &vec![true; n]).iter().all(|&c| c));
        g[n - 1].clear();
        assert!(cycles(&g, &vec![true; n]).iter().all(|&c| !c));
    }
}
