//! The adversarial workloads of the self-snapshot (plan E1): one program just past each of
//! elmx's resource limits, so a change to where a limit fires, or what it reports, shows. Each
//! states what its recording must hold, and a test holds the generator to it: a workload one
//! step short of its limit would record as clean and catch nothing.

use elmx_base::{DiagCode, Phase, codes};

/// What a workload's recording must hold: a `Limit` of this phase and code in `module`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expect {
    /// The module the `Limit` is in.
    pub module: &'static str,
    /// Its phase.
    pub phase: Phase,
    /// Its code.
    pub code: DiagCode,
}

impl Expect {
    /// A `Limit` in `Main`.
    const fn main(phase: Phase, code: DiagCode) -> Expect {
        Expect { module: "Main", phase, code }
    }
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

/// The parser's nesting limit (`elmx_syntax::MAX_DEPTH`), the type depth (I5's, which
/// inference and the type builder share: an annotation's arrows, an alias's), inference's work
/// budget, and the pattern checker's.
pub fn workloads() -> Vec<Workload> {
    let nesting = elmx_syntax::MAX_DEPTH as usize + 1;
    let type_depth = elmx_base::MAX_TYPE_DEPTH as usize + 1;
    vec![
        Workload {
            name: "nesting",
            source: format!(
                "module Main exposing (..)\n\n\nx =\n    {}1{}\n",
                "(".repeat(nesting),
                ")".repeat(nesting)
            ),
            others: Vec::new(),
            expect: Expect::main(Phase::Syntax, codes::NESTING_LIMIT),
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
            expect: Expect::main(Phase::Types, codes::TYPE_DEPTH_LIMIT),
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
            expect: Expect::main(Phase::Types, codes::WORK_LIMIT),
        },
        Workload {
            // The type builder makes interfaces: an alias 10,001 arrows deep is cut in `Lib`'s
            // (a `Limit`), and `Main`, which imports it, is blocked.
            name: "alias-arrows",
            source: "module Main exposing (..)\n\nimport Lib exposing (A)\n\n\nf : A -> ()\nf _ =\n    ()\n"
                .into(),
            others: vec![("Lib", {
                let mut s = String::from(
                    "module Lib exposing (A, U(..))\n\n\ntype U\n    = U\n\n\ntype alias A =\n    U",
                );
                for _ in 0..type_depth {
                    s.push_str("\n    -> U");
                }
                s.push('\n');
                s
            })],
            expect: Expect { module: "Lib", phase: Phase::Types, code: codes::TYPE_DEPTH_LIMIT },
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
            expect: Expect::main(Phase::Patterns, codes::WORK_LIMIT),
        },
    ]
}

impl Workload {
    /// The workload as a project over `prelude`.
    pub fn project(&self, prelude: &std::path::Path) -> elmx_driver::Project {
        let mut p = crate::load::load_file(self.source.clone().into_bytes(), prelude)
            .expect("the prelude loads");
        let root = p.root;
        for (name, text) in &self.others {
            p.packages[root].modules.push(elmx_driver::ModuleSource {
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
    use elmx_driver::Options;

    /// Whether `w`'s recording holds what it expects.
    fn holds(w: Workload) -> Result<(), String> {
        let prelude = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/prelude");
        let project = w.project(&prelude);
        let entries = crate::snapshot::record(&project, &Options::default())?;
        let module = format!("app/{}", w.expect.module);
        let of_module = || entries.iter().filter(|e| e.module == module);
        let key = format!("diag limit {} {} ", w.expect.phase.as_str(), w.expect.code.0);
        if of_module().any(|e| e.key.starts_with(&key)) {
            return Ok(());
        }
        let got: Vec<_> =
            of_module().filter(|e| e.key == "verdict" || e.key.starts_with("diag ")).collect();
        Err(format!("{}: expected {:?}, recorded {got:?}", w.name, w.expect))
    }

    #[test]
    fn every_workload_reaches_its_limit() {
        let failed: Vec<String> = workloads().into_iter().filter_map(|w| holds(w).err()).collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
