//! What tests and benchmarks are written with (`library/test`), built into the compiler. Only the
//! modules in a project's `tests/` and `benchmarks/` see it.

use nuni_driver::{ModuleSource, Package};

/// Its package's name.
pub const NAME: &str = "elm-explorations/test";

const MODULES: [(&str, &str); 8] = [
    ("Benchmark", include_str!("../../../library/test/src/Benchmark.nuni")),
    ("Benchmark.Case", include_str!("../../../library/test/src/Benchmark/Case.nuni")),
    ("Benchmark.Runner", include_str!("../../../library/test/src/Benchmark/Runner.nuni")),
    ("Expect", include_str!("../../../library/test/src/Expect.nuni")),
    ("Test", include_str!("../../../library/test/src/Test.nuni")),
    ("Test.Case", include_str!("../../../library/test/src/Test/Case.nuni")),
    ("Test.Expectation", include_str!("../../../library/test/src/Test/Expectation.nuni")),
    ("Test.Runner", include_str!("../../../library/test/src/Test/Runner.nuni")),
];

/// The directories in a project whose modules see it.
pub const DIRS: [&str; 2] = ["tests", "benchmarks"];

/// The package, which depends on elm/core, the package `core` of the project.
pub fn package(core: Option<usize>) -> Package {
    let modules = MODULES.map(|(name, source)| ModuleSource {
        name: name.to_owned(),
        bytes: source.as_bytes().to_vec(),
        in_source_dir: true,
    });
    let exposed = ["Benchmark", "Benchmark.Runner", "Expect", "Test", "Test.Runner"];
    Package {
        name: NAME.to_owned(),
        direct_deps: core.into_iter().collect(),
        exposed: exposed.map(str::to_owned).to_vec(),
        kernel_modules: vec!["Elm.Kernel.Host".to_owned()],
        modules: modules.to_vec(),
        ..Package::default()
    }
}
