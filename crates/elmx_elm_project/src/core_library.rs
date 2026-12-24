//! elmx's own elm/core (`library/core`), built into the compiler: the modules of elm/core that
//! do not need Elm's JavaScript runtime, their kernel functions the backend's primitives.

use elmx_driver::{ModuleSource, Package};

/// The sources of `library/core/src`, by module name.
macro_rules! modules {
    ($($name:literal),+ $(,)?) => {
        &[$(($name, include_str!(concat!("../../../library/core/src/", $name, ".elm")))),+]
    };
}

/// Its package's name.
pub const NAME: &str = "elm/core";

const MODULES: &[(&str, &str)] = modules![
    "Array", "Basics", "Bitwise", "Char", "Debug", "Dict", "List", "Maybe", "Result", "Set",
    "String", "Tuple",
];

/// The package `elm/core`.
pub fn package() -> Package {
    let mut kernel_modules: Vec<String> = MODULES
        .iter()
        .flat_map(|(_, source)| source.lines())
        .filter_map(|line| line.strip_prefix("import "))
        .filter_map(|rest| rest.split_whitespace().next())
        .filter(|name| name.starts_with("Elm.Kernel."))
        .map(str::to_owned)
        .collect();
    kernel_modules.sort();
    kernel_modules.dedup();
    let modules = MODULES
        .iter()
        .map(|&(name, source)| ModuleSource {
            name: name.to_owned(),
            bytes: source.as_bytes().to_vec(),
            in_source_dir: true,
        })
        .collect();
    Package {
        name: NAME.to_owned(),
        direct_deps: Vec::new(),
        exposed: MODULES.iter().map(|&(name, _)| name.to_owned()).collect(),
        kernel_modules,
        modules,
    }
}
