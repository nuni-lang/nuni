//! What tests and benchmarks are written with (`library/test`), built into the compiler. Only the
//! modules in a project's `tests/` and `benchmarks/` see it, whatever `test-dependencies` says.

use std::path::Path;

use elmx_driver::{ModuleSource, Package, Project};

use crate::{LoadError, core_library, read_modules};

/// Its package's name.
pub const NAME: &str = "elm-explorations/test";

const MODULES: [(&str, &str); 8] = [
    ("Benchmark", include_str!("../../../library/test/src/Benchmark.elm")),
    ("Benchmark.Case", include_str!("../../../library/test/src/Benchmark/Case.elm")),
    ("Benchmark.Runner", include_str!("../../../library/test/src/Benchmark/Runner.elm")),
    ("Expect", include_str!("../../../library/test/src/Expect.elm")),
    ("Test", include_str!("../../../library/test/src/Test.elm")),
    ("Test.Case", include_str!("../../../library/test/src/Test/Case.elm")),
    ("Test.Expectation", include_str!("../../../library/test/src/Test/Expectation.elm")),
    ("Test.Runner", include_str!("../../../library/test/src/Test/Runner.elm")),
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
    }
}

/// Adds the modules of [`DIRS`] in `dir`, where there are any, to its project, with what they are
/// written with, and their paths to `paths`. One that is in a source directory too is the
/// project's already.
pub fn add_tests(
    dir: &Path,
    project: &mut Project,
    paths: &mut Vec<String>,
) -> Result<(), LoadError> {
    let dirs = DIRS.map(str::to_owned);
    let dirs: Vec<String> = dirs.into_iter().filter(|d| dir.join(d).is_dir()).collect();
    let found = read_modules(dir, &dirs)?;
    let core = project.packages.iter().position(|p| p.name == core_library::NAME);
    let library = project.packages.len();
    let root = &mut project.packages[project.root];
    for ((mut module, path), file) in found.modules.into_iter().zip(found.paths).zip(found.files) {
        if paths.contains(&path) {
            continue;
        }
        module.bytes =
            std::fs::read(&file).map_err(|e| LoadError(format!("{}: {e}", file.display())))?;
        root.modules.push(module);
        paths.push(path);
    }
    root.direct_deps.push(library);
    project.packages.push(package(core));
    Ok(())
}
