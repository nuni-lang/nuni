//! The adversarial workloads of the self-snapshot (plan E1): one program just past each of
//! nuni's resource limits, so a change to where a limit fires, or what it reports, shows. Each
//! states what its recording must hold, and a test holds the generator to it: a workload one
//! step short of its limit would record as clean and catch nothing.

use nuni_base::{DiagCode, Phase, codes};

/// What a workload's recording must hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// A `Limit` diagnostic of this phase and code.
    Limit(Phase, DiagCode),
    /// A top-level value whose type is the poison type: the type builder's depth cut, which
    /// reports nothing yet (architecture E3 makes it a `Limit`).
    ErrorType(&'static str),
}

/// One workload: an application's modules.
pub struct Workload {
    /// A stable name (the snapshot's project name).
    pub name: &'static str,
    /// `Main`'s source.
    pub source: String,
    /// Other modules, by name.
    pub others: Vec<(&'static str, String)>,
    /// What its recording must hold.
    pub expect: Expect,
}

/// Definitions `xN = \\_ -> x(N-1)` in the chain that spends inference's work budget: the
/// budget runs out near `x250` (200 definitions stay within it).
const DEFINITION_CHAIN: usize = 300;

/// The parser's nesting limit (`nuni_syntax::MAX_DEPTH`), the type depth (inference's and the
/// type table's), the type builder's alias expansion depth, and the pattern checker's work
/// budget.
pub fn workloads() -> Vec<Workload> {
    let nesting = nuni_syntax::MAX_DEPTH as usize + 1;
    let type_depth = 10_001;
    vec![
        Workload {
            name: "nesting",
            source: format!(
                "module Main exposing (..)\n\n\nx =\n    {}1{}\n",
                "(".repeat(nesting),
                ")".repeat(nesting)
            ),
            others: Vec::new(),
            expect: Expect::Limit(Phase::Syntax, codes::NESTING_LIMIT),
        },
        Workload {
            name: "arrow-chain",
            source: {
                let mut s =
                    String::from("module Main exposing (..)\n\n\ntype U\n    = U\n\n\nf :\n    U");
                for _ in 0..type_depth {
                    s.push_str("\n    -> U");
                }
                s.push_str("\nf x =\n    f x\n");
                s
            },
            others: Vec::new(),
            expect: Expect::Limit(Phase::Types, codes::TYPE_DEPTH_LIMIT),
        },
        Workload {
            name: "definition-chain",
            source: {
                let mut s = String::from("module Main exposing (..)\n\n\nx0 =\n    1\n");
                for n in 1..=DEFINITION_CHAIN {
                    s.push_str(&format!("\n\nx{n} =\n    \\_ -> x{}\n", n - 1));
                }
                s
            },
            others: Vec::new(),
            expect: Expect::Limit(Phase::Types, codes::WORK_LIMIT),
        },
        Workload {
            // The builder makes interfaces: an alias 1,001 arrows deep is cut in `Lib`'s
            // interface, and `Main` sees it there.
            name: "alias-arrows",
            source: "module Main exposing (..)\n\nimport Lib exposing (A)\n\n\nf : A -> ()\nf _ =\n    ()\n"
                .into(),
            others: vec![("Lib", {
                let mut s = String::from(
                    "module Lib exposing (A, U(..))\n\n\ntype U\n    = U\n\n\ntype alias A =\n    U",
                );
                for _ in 0..1_001 {
                    s.push_str("\n    -> U");
                }
                s.push('\n');
                s
            })],
            expect: Expect::ErrorType("f"),
        },
        Workload {
            name: "pattern-budget",
            source: {
                let n = 1_000;
                let union = |t: &str, c: &str| {
                    let ctors: Vec<String> = (0..n).map(|i| format!("{c}{i}")).collect();
                    format!("type {t}\n    = {}\n\n\n", ctors.join("\n    | "))
                };
                let rows: String = (0..n)
                    .map(|i| format!("        ( C{i}, D0 ) ->\n            ()\n\n"))
                    .chain((0..n).map(|j| format!("        ( _, D{j} ) ->\n            ()\n\n")))
                    .collect();
                format!(
                    "module Main exposing (..)\n\n\n{}{}f u v =\n    case ( u, v ) of\n{rows}",
                    union("U", "C"),
                    union("V", "D")
                )
            },
            others: Vec::new(),
            expect: Expect::Limit(Phase::Patterns, codes::WORK_LIMIT),
        },
    ]
}

impl Workload {
    /// The workload as a project over `prelude`.
    pub fn project(&self, prelude: &std::path::Path) -> nuni_driver::Project {
        let mut p = crate::load::load_file(self.source.clone().into_bytes(), prelude)
            .expect("the prelude loads");
        let root = p.root;
        for (name, text) in &self.others {
            p.packages[root].modules.push(nuni_driver::ModuleSource {
                name: (*name).into(),
                bytes: text.clone().into_bytes(),
                in_source_dir: true,
            });
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nuni_driver::Options;

    /// Whether `w`'s recording holds what it expects.
    fn holds(w: Workload) -> Result<(), String> {
        let prelude = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
        let project = w.project(&prelude);
        let entries = crate::snapshot::record(&project, &Options::default())?;
        let main = || entries.iter().filter(|e| e.module == "app/Main");
        let held = match w.expect {
            Expect::Limit(phase, code) => {
                let key = format!("diag limit {} {} ", phase.as_str(), code.0);
                main().any(|e| e.key.starts_with(&key))
            }
            Expect::ErrorType(name) => has_error_type(&project, name),
        };
        let got: Vec<_> =
            main().filter(|e| e.key == "verdict" || e.key.starts_with("diag ")).collect();
        if held {
            Ok(())
        } else {
            Err(format!("{}: expected {:?}, recorded {got:?}", w.name, w.expect))
        }
    }

    #[test]
    fn every_workload_reaches_its_limit() {
        let failed: Vec<String> = workloads().into_iter().filter_map(|w| holds(w).err()).collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// Whether `Main`'s value `name` has the poison type somewhere in its type (past the
    /// rendering's bound, so the walk is over the table).
    fn has_error_type(project: &nuni_driver::Project, name: &str) -> bool {
        let options = Options { retain: nuni_driver::Retain::TypedIr, ..Options::default() };
        let result = nuni_driver::check(project, &options);
        let main = result.modules.iter().find(|m| m.name == "Main").expect("Main");
        let typed = main.typed.as_ref().expect("typed");
        let def =
            typed.hir.defs.iter_enumerated().find(|(_, d)| result.interner.resolve(d.name) == name);
        let Some((i, _)) = def else { return false };
        let table = &typed.types;
        let mut stack = vec![typed.def_scheme[i].ty];
        let mut seen = std::collections::HashSet::new();
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            match table.view(t) {
                nuni_ir::TypeView::Error => return true,
                nuni_ir::TypeView::Fn(a, b) => stack.extend([a, b]),
                nuni_ir::TypeView::App(_, xs) | nuni_ir::TypeView::Tuple(xs) => stack.extend(xs),
                nuni_ir::TypeView::Alias { args, actual, .. } => {
                    stack.extend(args);
                    stack.push(actual);
                }
                nuni_ir::TypeView::Record { fields, ext, .. } => {
                    stack.extend(fields.iter().map(|f| f.1));
                    stack.extend(ext);
                }
                nuni_ir::TypeView::Var { .. } | nuni_ir::TypeView::Unit => {}
            }
        }
        false
    }
}
