//! The import graph: each import resolved against its package's scope, and import cycles.
//!
//! Resolution, for a name imported by a module of package `P`:
//! 1. one module of `P` has the name: it, unless a direct dependency of `P` also exposes the
//!    name (ambiguous). nuni/core exposes to `P` only what `P` has not itself, but for the modules
//!    every file imports;
//! 2. several modules of `P` have it (from different source directories): ambiguous-local;
//! 3. otherwise the direct dependencies that expose it: one is the module, several are
//!    ambiguous-foreign;
//! 4. otherwise `Nuni.Kernel.X` in a kernel package, if the package is a dependency or has
//!    `src/Nuni/Kernel/X.js`: a kernel module, which is not a node of the graph;
//! 5. otherwise not found.
//!
//! A module of `P` whose name a direct dependency exposes is *shadowed*: it is never read, so it
//! has no edges and is never analyzed.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::similar::{did_you_mean, similar};
use nuni_base::{Diagnostic, Phase, Span, codes};
use crate::is_default_import;

use crate::Project;

/// One `import` of a module, as written (or implied by the default imports).
pub(crate) struct Import {
    pub name: String,
    /// The module name in the import; empty for a default import.
    pub span: Span,
}

/// What an import resolves to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Target {
    /// A module, by slot.
    Module(usize),
    /// A kernel module (`Nuni.Kernel.X` backed by `X.js`).
    Kernel,
    /// An import error, reported on the importer.
    Problem,
}

impl Target {
    /// The module, by slot, if it is one.
    pub(crate) fn module(self) -> Option<usize> {
        match self {
            Target::Module(m) => Some(m),
            Target::Kernel | Target::Problem => None,
        }
    }
}

/// Every package's import scope: its own modules by name, and its direct dependencies'
/// exposed modules.
pub(crate) struct Scope<'a> {
    project: &'a Project,
    /// Per slot: its package.
    package: Vec<usize>,
    /// Per slot: whether it is one of its package's tests.
    test: Vec<bool>,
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
        // What a module for tests sees, and what any other does.
        let views = (0..project.packages.len()).flat_map(|p| [(p, false), (p, true)]);
        let foreign = views
            .map(|(p, test)| {
                let pkg = &project.packages[p];
                // A package's own module hides one of its dependencies, and one of those hides the library's: what
                // these gain takes no name away. But for those that every module imports.
                let library = |d: usize| crate::LIBRARIES.contains(&project.packages[d].name.as_str());
                let sees = |d: usize| test || !pkg.test_deps.contains(&d);
                let has = |d: usize, name: &str| {
                    project.packages[d].exposed.iter().any(|e| pkg.name_of(d, e) == name)
                };
                let own = |name: &str| {
                    by_name.contains_key(&(p, name))
                        && (test || !pkg.test_modules.iter().any(|m| m == name))
                };
                let hidden = |d: usize, e: &str| {
                    let name = pkg.name_of(d, e);
                    let mut others = pkg.direct_deps.iter().filter(|&&o| o != d && sees(o) && has(o, name));
                    if sees(d) {
                        !is_default_import(&pkg.name, name)
                            && (own(name) || library(d) && others.any(|&o| !library(o)))
                    } else {
                        // It is there only to say that it is for tests, if nothing else is meant.
                        own(name) || others.next().is_some()
                    }
                };
                let mut f: HashMap<&str, Vec<usize>> = HashMap::default();
                for &d in &pkg.direct_deps {
                    for e in project.packages[d].exposed.iter().filter(|e| !hidden(d, e)) {
                        // One may be listed twice.
                        if let Some(slots) = by_name.get(&(d, e.as_str())) {
                            let entry = f.entry(pkg.name_of(d, e)).or_default();
                            if !entry.contains(&slots[0]) {
                                entry.push(slots[0]);
                            }
                        }
                    }
                }
                f
            })
            .collect();
        let tests = |(&p, n): (&usize, &String)| project.packages[p].test_modules.contains(n);
        let test = package.iter().zip(names).map(tests).collect();
        Scope { project, package, test, by_name, foreign }
    }

    /// The direct dependency of slot `i`'s package that exposes a module of its name, if one
    /// does (the first, by package order).
    pub(crate) fn shadowed(&self, i: usize, name: &str) -> Option<usize> {
        self.foreign[2 * self.package[i] + usize::from(self.test[i])].get(name).map(|slots| self.package[slots[0]])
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
            let mut local = self.by_name.get(&(p, name)).map_or(&[][..], |v| &v[..]);
            let dep = self.foreign[2 * p + usize::from(self.test[i])].get(name).map_or(&[][..], |v| &v[..]);
            if !self.test[i] && !dep.is_empty() && local.iter().all(|&m| self.test[m]) {
                local = &[];
            }
            let mut problem = |code, msg: String| {
                diagnostics.push(Diagnostic::error(Phase::Imports, code, imp.span, msg));
                Target::Problem
            };
            let for_tests = |&m: &usize| {
                if self.package[m] == p {
                    self.test[m]
                } else {
                    pkg.test_deps.contains(&self.package[m])
                }
            };
            let t = match (local, dep) {
                ([m], []) | ([], [m]) if !self.test[i] && for_tests(m) => problem(
                    codes::IMPORT_NOT_FOUND,
                    format!("`{name}` is there for tests and benchmarks only"),
                ),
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
                    // A dependency's kernel import always resolves. The root's must be one of its
                    // `kernel_modules`.
                    let kernel = name.starts_with("Nuni.Kernel.")
                        && crate::parse_options(&pkg.name).kernel
                        && (p != self.project.root || pkg.kernel_modules.iter().any(|k| k == name));
                    if kernel {
                        Target::Kernel
                    } else {
                        let own = self.by_name.keys().filter(|k| k.0 == p).map(|k| k.1);
                        let known = own.chain(self.foreign[p].keys().copied());
                        let near = similar(name, known);
                        let msg = format!("I cannot find a `{name}` module to import");
                        let hint = did_you_mean(&near).map(|h| format!("Hint: {h}"));
                        let d = Diagnostic::error(
                            Phase::Imports,
                            codes::IMPORT_NOT_FOUND,
                            imp.span,
                            msg.clone(),
                        );
                        diagnostics.push(d.explain(format!("{msg}:"), hint.unwrap_or_default()));
                        Target::Problem
                    }
                }
            };
            targets.push(t);
        }
        targets
    }
}

/// An import cycle a slot is a member of: its strongly connected component and how many
/// modules it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Component {
    pub id: u32,
    pub size: u32,
}

/// The import graph's edges out of a module that imports `targets`: its imported modules.
pub(crate) fn edges_of(targets: &[Target]) -> Vec<u32> {
    targets.iter().filter_map(|t| t.module()).map(|m| m as u32).collect()
}

/// Per vertex of the import graph `edges`, the import cycle it is a member of, if any
/// ([`nuni_base::graph::sccs`]): every strongly connected component with more than one member, or a
/// module importing itself.
pub(crate) fn components<E: AsRef<[u32]>>(edges: &[E]) -> Vec<Option<Component>> {
    let sccs = nuni_base::graph::sccs(edges);
    let mut of = vec![None; edges.len()];
    for (id, scc) in sccs.cycles().enumerate() {
        let c = Component { id: id as u32, size: scc.len() as u32 };
        for &m in scc {
            of[m as usize] = Some(c);
        }
    }
    of
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_are_found_with_self_imports() {
        // 0 -> 1 -> 2 -> 0 is a cycle; 3 -> 3 imports itself; 4 -> 0 depends on the cycle;
        // 5 -> 6 is acyclic.
        let g: [&[u32]; 7] = [&[1], &[2], &[0], &[3], &[0], &[6], &[]];
        let three = Some(Component { id: 0, size: 3 });
        let one = Some(Component { id: 1, size: 1 });
        assert_eq!(components(&g), [three, three, three, one, None, None, None]);
    }

    #[test]
    fn cycles_need_no_recursion() {
        // A 200,000-long chain closed into a cycle, and a chain with no cycle.
        let n = 200_000;
        let mut g: Vec<Vec<u32>> = (0..n).map(|i| vec![(i + 1) % n]).collect();
        let whole = Some(Component { id: 0, size: n });
        assert!(components(&g).iter().all(|&c| c == whole));
        g[n as usize - 1].clear();
        assert!(components(&g).iter().all(Option::is_none));
    }
}
