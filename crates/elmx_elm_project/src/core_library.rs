//! elmx's own elm/core (`library/core`), built into the compiler: the modules of elm/core that
//! do not need Elm's JavaScript runtime, their kernel functions the backend's primitives.

use elmx_driver::{ModuleSource, Package};

/// The sources of `library/core/src`, by module name.
macro_rules! modules {
    ($($name:literal),+ $(,)?; $($nested:literal: $file:literal),+ $(,)?) => {
        &[
            $(($name, include_str!(concat!("../../../library/core/src/", $name, ".elm"))),)+
            $(($nested, include_str!(concat!("../../../library/core/src/", $file))),)+
        ]
    };
}

/// Its package's name.
pub const NAME: &str = "elm/core";

/// What the others are built on, which a program cannot import: how a `Task` is made.
const HOST: &str = "Host";

const MODULES: &[(&str, &str)] = modules![
    "Basics", "Bitwise", "Bytes", "Cell", "Char", "Console", "Debug", "Dict", "Env", "File", "Host", "Http", "List", "Maybe",
    "Process", "Random", "Result", "Set", "Sqlite", "Stream", "String", "Task", "Tcp", "Time", "Tuple";
    "Json.Decode": "Json/Decode.elm", "Json.Encode": "Json/Encode.elm",
    "Sqlite.Decode": "Sqlite/Decode.elm", "Sqlite.Encode": "Sqlite/Encode.elm",
];

/// Whether elmx has a module of this name itself. It then stands for that of any package, such as elm/json's.
pub fn has(module: &str) -> bool {
    module != HOST && MODULES.iter().any(|&(name, _)| name == module)
}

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
        exposed: MODULES.iter().map(|&(name, _)| name.to_owned()).filter(|name| name != HOST).collect(),
        kernel_modules,
        modules,
    }
}
