//! Elm 0.19.1's dependency solver, read as a spec (`builder/src/Deps/Solver.hs`,
//! `compiler/src/Elm/Constraint.hs`).
//!
//! The search is Elm's: take the pending package with the smallest name, try its versions that
//! satisfy the pending constraint newest first, and for each one merge its dependencies'
//! constraints into the pending set (backtracking on a conflict, or when the version's
//! `elm-version` excludes 0.19.1), then continue with the rest. The first complete assignment
//! wins. A package root solves over `dependencies` plus `test-dependencies`
//! (`Elm/Details.hs` `verifyPkg`).

use std::collections::BTreeMap;

use super::registry::{Registry, Version};
use crate::elmbin::PkgName;

/// The compiler version constraints are checked against.
pub const COMPILER: Version = Version(0, 19, 1);

/// `Elm.Constraint.Range`: `lower (<|<=) v (<|<=) upper`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Constraint {
    lower: Version,
    lower_inclusive: bool,
    upper_inclusive: bool,
    upper: Version,
}

impl Constraint {
    /// Parses `1.0.0 <= v < 2.0.0`.
    pub fn parse(s: &str) -> Option<Constraint> {
        let words: Vec<&str> = s.split_whitespace().collect();
        let [lo, lop, "v", hop, hi] = words[..] else { return None };
        let op = |o: &str| match o {
            "<" => Some(false),
            "<=" => Some(true),
            _ => None,
        };
        Some(Constraint {
            lower: Version::parse(lo)?,
            lower_inclusive: op(lop)?,
            upper_inclusive: op(hop)?,
            upper: Version::parse(hi)?,
        })
    }

    /// Exactly `v`.
    pub fn exactly(v: Version) -> Constraint {
        Constraint { lower: v, lower_inclusive: true, upper_inclusive: true, upper: v }
    }

    /// Whether `v` satisfies the constraint.
    pub fn satisfies(&self, v: Version) -> bool {
        let lo = if self.lower_inclusive { self.lower <= v } else { self.lower < v };
        let hi = if self.upper_inclusive { v <= self.upper } else { v < self.upper };
        lo && hi
    }

    /// `Elm.Constraint.intersect`.
    pub fn intersect(&self, other: &Constraint) -> Option<Constraint> {
        use std::cmp::Ordering::*;
        let (lower, lower_inclusive) = match self.lower.cmp(&other.lower) {
            Less => (other.lower, other.lower_inclusive),
            Equal => (self.lower, self.lower_inclusive && other.lower_inclusive),
            Greater => (self.lower, self.lower_inclusive),
        };
        let (upper, upper_inclusive) = match self.upper.cmp(&other.upper) {
            Less => (self.upper, self.upper_inclusive),
            Equal => (self.upper, self.upper_inclusive && other.upper_inclusive),
            Greater => (other.upper, other.upper_inclusive),
        };
        (lower <= upper).then_some(Constraint { lower, lower_inclusive, upper_inclusive, upper })
    }
}

/// What a package version's `elm.json` contributes to solving (`Solver.Constraints`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outline {
    /// `elm-version`.
    pub elm: Constraint,
    /// `dependencies` (a dependency's test-dependencies are never solved).
    pub deps: BTreeMap<PkgName, Constraint>,
}

/// Where outlines come from. `Ok(None)` means the version cannot be used (Elm backtracks).
pub trait Outlines {
    /// The outline of `pkg` at `version`.
    fn outline(&mut self, pkg: &PkgName, version: Version) -> Result<Option<Outline>, String>;
}

/// The solver ran out of steps; Elm has no such limit, but no corpus package needs one.
pub const STEP_LIMIT: usize = 1_000_000;

/// Why solving produced no assignment.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Unsolved {
    /// No assignment satisfies the constraints (Elm's `NoSolution`).
    NoSolution,
    /// More than [`STEP_LIMIT`] versions were tried.
    TooManySteps,
    /// An outline could not be read.
    Error(String),
}

/// Solves `roots` against `registry`, as Elm does.
pub fn solve(
    registry: &Registry,
    outlines: &mut dyn Outlines,
    roots: &BTreeMap<PkgName, Constraint>,
) -> Result<BTreeMap<PkgName, Version>, Unsolved> {
    let mut s = Search { registry, outlines, steps: 0 };
    s.explore(roots.clone(), BTreeMap::new())?.ok_or(Unsolved::NoSolution)
}

struct Search<'a> {
    registry: &'a Registry,
    outlines: &'a mut dyn Outlines,
    steps: usize,
}

type Solved = BTreeMap<PkgName, Version>;

impl Search<'_> {
    /// `exploreGoals`: `Ok(None)` is a backtrack.
    fn explore(
        &mut self,
        mut pending: BTreeMap<PkgName, Constraint>,
        solved: Solved,
    ) -> Result<Option<Solved>, Unsolved> {
        let Some((name, constraint)) = pending.pop_first() else { return Ok(Some(solved)) };
        // `getRelevantVersions`: newest first; an unknown package backtracks.
        let candidates: Vec<Version> =
            self.registry.get(&name).iter().copied().filter(|&v| constraint.satisfies(v)).collect();
        for v in candidates {
            self.steps += 1;
            if self.steps > STEP_LIMIT {
                return Err(Unsolved::TooManySteps);
            }
            let Some(next) = self.add_version(&pending, &solved, &name, v)? else { continue };
            let mut solved = solved.clone();
            solved.insert(name.clone(), v);
            if let Some(done) = self.explore(next, solved)? {
                return Ok(Some(done));
            }
        }
        Ok(None)
    }

    /// `addVersion`: the pending set after choosing `name@version`, or `None` to backtrack.
    fn add_version(
        &mut self,
        pending: &BTreeMap<PkgName, Constraint>,
        solved: &Solved,
        name: &PkgName,
        version: Version,
    ) -> Result<Option<BTreeMap<PkgName, Constraint>>, Unsolved> {
        let Some(outline) = self.outlines.outline(name, version).map_err(Unsolved::Error)? else {
            return Ok(None);
        };
        if !outline.elm.satisfies(COMPILER) {
            return Ok(None);
        }
        let mut pending = pending.clone();
        // `addConstraint`, folded over the dependencies in name order.
        for (dep, c) in &outline.deps {
            if let Some(&v) = solved.get(dep) {
                if !c.satisfies(v) {
                    return Ok(None);
                }
                continue;
            }
            match pending.get(dep) {
                None => {
                    pending.insert(dep.clone(), *c);
                }
                Some(old) => match old.intersect(c) {
                    None => return Ok(None),
                    Some(merged) => {
                        pending.insert(dep.clone(), merged);
                    }
                },
            }
        }
        Ok(Some(pending))
    }
}

/// Parses an `elm.json` `{ "pkg": "constraint" }` object.
pub fn parse_constraints(v: &serde_json::Value) -> Result<BTreeMap<PkgName, Constraint>, String> {
    let Some(obj) = v.as_object() else { return Ok(BTreeMap::new()) };
    obj.iter()
        .map(|(k, c)| {
            let pkg = super::registry::parse_pkg(k).ok_or_else(|| format!("bad package {k:?}"))?;
            let c = c
                .as_str()
                .and_then(Constraint::parse)
                .ok_or_else(|| format!("bad constraint for {k}: {c}"))?;
            Ok((pkg, c))
        })
        .collect()
}

/// The solving outline of a package `elm.json` (`Solver.constraintsDecoder`).
pub fn outline_of(elm_json: &serde_json::Value) -> Result<Outline, String> {
    let elm = elm_json
        .get("elm-version")
        .and_then(|v| v.as_str())
        .and_then(Constraint::parse)
        .ok_or("missing or bad elm-version")?;
    let deps = parse_constraints(elm_json.get("dependencies").unwrap_or(&serde_json::Value::Null))?;
    Ok(Outline { elm, deps })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::registry::parse_pkg;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }
    fn c(s: &str) -> Constraint {
        Constraint::parse(s).unwrap()
    }

    #[test]
    fn constraints_follow_elm() {
        let r = c("1.0.0 <= v < 2.0.0");
        assert!(r.satisfies(v("1.0.0")) && r.satisfies(v("1.9.9")) && !r.satisfies(v("2.0.0")));
        assert!(!c("1.0.0 < v <= 2.0.0").satisfies(v("1.0.0")));
        assert!(c("1.0.0 < v <= 2.0.0").satisfies(v("2.0.0")));
        // intersect keeps the tighter bound, and `<` wins over `<=` at equal bounds.
        assert_eq!(
            c("1.0.0 <= v < 3.0.0").intersect(&c("1.0.0 < v <= 2.0.0")),
            Some(c("1.0.0 < v <= 2.0.0"))
        );
        assert_eq!(c("1.0.0 <= v < 2.0.0").intersect(&c("3.0.0 <= v < 4.0.0")), None);
        // Elm keeps an empty but ordered range (`newLo <= newHi`): `2.0.0 <= v < 2.0.0`
        // satisfies nothing, so the conflict shows later, as no candidate version.
        let empty = c("1.0.0 <= v < 2.0.0").intersect(&c("2.0.0 <= v < 3.0.0")).unwrap();
        assert!(!empty.satisfies(v("2.0.0")));
        assert_eq!(Constraint::parse("1.0.0 <= x < 2.0.0"), None);
    }

    /// `(name, version, elm-version, [(dep, constraint)])`.
    type Row = (&'static str, &'static str, &'static str, Vec<(&'static str, &'static str)>);

    /// A hand-built registry: `(name, version, elm-version, [(dep, constraint)])`.
    struct Table(Vec<Row>);

    impl Table {
        fn registry(&self) -> Registry {
            let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (n, ver, _, _) in &self.0 {
                all.entry(n.to_string()).or_default().push(ver.to_string());
            }
            Registry::from_all_packages(serde_json::to_string(&all).unwrap().as_bytes()).unwrap()
        }
    }

    impl Outlines for Table {
        fn outline(&mut self, pkg: &PkgName, version: Version) -> Result<Option<Outline>, String> {
            let name = format!("{}/{}", pkg.author, pkg.project);
            Ok(self.0.iter().find(|(n, ver, _, _)| *n == name && v(ver) == version).map(
                |(_, _, elm, deps)| Outline {
                    elm: c(elm),
                    deps: deps.iter().map(|(d, k)| (parse_pkg(d).unwrap(), c(k))).collect(),
                },
            ))
        }
    }

    const ELM: &str = "0.19.0 <= v < 0.20.0";

    fn run(t: &mut Table, roots: &[(&str, &str)]) -> Result<Vec<String>, Unsolved> {
        let reg = t.registry();
        let roots = roots.iter().map(|(n, k)| (parse_pkg(n).unwrap(), c(k))).collect();
        solve(&reg, t, &roots)
            .map(|s| s.iter().map(|(p, v)| format!("{}/{}@{v}", p.author, p.project)).collect())
    }

    // Expectations below are worked by hand from `exploreGoals`/`addVersion`/`addConstraint`.

    #[test]
    fn picks_the_newest_satisfying_versions() {
        let mut t = Table(vec![
            ("a/x", "1.0.0", ELM, vec![]),
            ("a/x", "1.2.0", ELM, vec![]),
            ("a/x", "2.0.0", ELM, vec![]),
        ]);
        assert_eq!(run(&mut t, &[("a/x", "1.0.0 <= v < 2.0.0")]).unwrap(), ["a/x@1.2.0"]);
    }

    #[test]
    fn backtracks_over_a_conflicting_newest_version() {
        // b/y@2 needs c/z 2.x but a/x (solved first, by name) pinned c/z below 2; Elm tries
        // a/x@1 → pending {b/y, c/z<2}; b/y@2 adds c/z 2.x: intersect is empty → backtrack to
        // b/y@1, which needs c/z 1.x → c/z@1.1.0.
        let mut t = Table(vec![
            ("a/x", "1.0.0", ELM, vec![("c/z", "1.0.0 <= v < 2.0.0")]),
            ("b/y", "1.0.0", ELM, vec![("c/z", "1.0.0 <= v < 2.0.0")]),
            ("b/y", "2.0.0", ELM, vec![("c/z", "2.0.0 <= v < 3.0.0")]),
            ("c/z", "1.0.0", ELM, vec![]),
            ("c/z", "1.1.0", ELM, vec![]),
            ("c/z", "2.0.0", ELM, vec![]),
        ]);
        let got = run(&mut t, &[("a/x", "1.0.0 <= v < 2.0.0"), ("b/y", "1.0.0 <= v < 3.0.0")]);
        assert_eq!(got.unwrap(), ["a/x@1.0.0", "b/y@1.0.0", "c/z@1.1.0"]);
    }

    #[test]
    fn disjoint_pending_constraints_backtrack() {
        // a/x pins c/z 1.x; b/y@2 asks c/z 3.x: the intersection is empty (3.0.0 > 2.0.0), so
        // Elm backtracks to b/y@1.
        let mut t = Table(vec![
            ("a/x", "1.0.0", ELM, vec![("c/z", "1.0.0 <= v < 2.0.0")]),
            ("b/y", "1.0.0", ELM, vec![("c/z", "1.0.0 <= v < 2.0.0")]),
            ("b/y", "2.0.0", ELM, vec![("c/z", "3.0.0 <= v < 4.0.0")]),
            ("c/z", "1.0.0", ELM, vec![]),
            ("c/z", "3.0.0", ELM, vec![]),
        ]);
        let got = run(&mut t, &[("a/x", "1.0.0 <= v < 2.0.0"), ("b/y", "1.0.0 <= v < 3.0.0")]);
        assert_eq!(got.unwrap(), ["a/x@1.0.0", "b/y@1.0.0", "c/z@1.0.0"]);
    }

    #[test]
    fn skips_versions_for_another_elm_and_missing_outlines() {
        let mut t = Table(vec![
            ("a/x", "1.0.0", ELM, vec![]),
            ("a/x", "1.1.0", "0.18.0 <= v < 0.19.0", vec![]),
        ]);
        assert_eq!(run(&mut t, &[("a/x", "1.0.0 <= v < 2.0.0")]).unwrap(), ["a/x@1.0.0"]);
    }

    #[test]
    fn a_registry_version_without_an_outline_backtracks() {
        // The registry lists 1.1.0 and 1.0.0, but only 1.0.0 has an outline (an offline Elm
        // whose cache lacks 1.1.0): 1.0.0 is chosen.
        let reg =
            Table(vec![("a/x", "1.0.0", ELM, vec![]), ("a/x", "1.1.0", ELM, vec![])]).registry();
        let mut only_old = Table(vec![("a/x", "1.0.0", ELM, vec![])]);
        let roots = [(parse_pkg("a/x").unwrap(), c("1.0.0 <= v < 2.0.0"))].into();
        let got = solve(&reg, &mut only_old, &roots).unwrap();
        assert_eq!(got.values().copied().collect::<Vec<_>>(), [v("1.0.0")]);
    }

    #[test]
    fn a_solved_version_violating_a_later_constraint_backtracks() {
        // a/x is solved before c/z's dependant z/w adds a/x < 1.1: Elm backtracks to a/x@1.0.0.
        let mut t = Table(vec![
            ("a/x", "1.0.0", ELM, vec![]),
            ("a/x", "1.1.0", ELM, vec![]),
            ("b/w", "1.0.0", ELM, vec![("a/x", "1.0.0 <= v < 1.1.0")]),
        ]);
        let got = run(&mut t, &[("a/x", "1.0.0 <= v < 2.0.0"), ("b/w", "1.0.0 <= v < 2.0.0")]);
        assert_eq!(got.unwrap(), ["a/x@1.0.0", "b/w@1.0.0"]);
        assert_eq!(run(&mut t, &[("q/q", "1.0.0 <= v < 2.0.0")]), Err(Unsolved::NoSolution));
    }
}
