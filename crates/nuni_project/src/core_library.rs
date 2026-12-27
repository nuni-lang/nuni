//! nuni's library (`library/core`), built into the compiler, its kernel functions the backend's primitives.

use nuni_driver::{ModuleSource, Package};

/// The sources of `library/core/src`, by module name.
macro_rules! modules {
    ($($name:literal),+ $(,)?; $($nested:literal: $file:literal),+ $(,)?) => {
        &[
            $(($name, include_str!(concat!("../../../library/core/src/", $name, ".nuni"))),)+
            $(($nested, include_str!(concat!("../../../library/core/src/", $file))),)+
        ]
    };
}

/// Its package's name.
pub const NAME: &str = "nuni/core";

/// What the others are built on, which a program cannot import: how a `Task` is made, and more.
const INTERNAL: [&str; 4] = ["Descriptor", "Host", "Iso", "Percent"];

const MODULES: &[(&str, &str)] = modules![
    "Archive", "Basics", "Bitwise", "Bytes", "Cell", "Char", "Codec", "Compress", "Console", "Crypto", "Date", "Debug", "Descriptor", "Dict", "Duration", "Env", "File", "Host", "Http", "Instant", "Iso", "Json", "List", "Maybe",
    "Path", "Percent", "Process", "Queue", "Random", "Result", "Set", "Sink", "Size", "Sqlite", "Stream", "String", "Task", "Tcp", "Tls", "Time", "Tuple", "Udp", "Url", "Zone";
    "Json.Decode": "Json/Decode.nuni", "Json.Encode": "Json/Encode.nuni",
    "Sqlite.Decode": "Sqlite/Decode.nuni", "Sqlite.Encode": "Sqlite/Encode.nuni",
];

/// The kernel modules that `modules` import: the backend's primitives, under the names the library
/// knows them by.
pub fn kernel_modules(modules: &[ModuleSource]) -> Vec<String> {
    let mut names: Vec<String> = modules
        .iter()
        .filter_map(|m| std::str::from_utf8(&m.bytes).ok())
        .flat_map(str::lines)
        .filter_map(|line| line.strip_prefix("import ")?.split_whitespace().next())
        .filter(|name| name.starts_with("Nuni.Kernel."))
        .map(str::to_owned)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The package `nuni/core`.
pub fn package() -> Package {
    let modules = MODULES
        .iter()
        .map(|&(name, source)| ModuleSource {
            name: name.to_owned(),
            bytes: source.as_bytes().to_vec(),
            in_source_dir: true,
        })
        .collect::<Vec<_>>();
    Package {
        name: NAME.to_owned(),
        exposed: MODULES
            .iter()
            .map(|&(name, _)| name.to_owned())
            .filter(|name| !INTERNAL.contains(&name.as_str()))
            .collect(),
        kernel_modules: kernel_modules(&modules),
        modules,
        ..Package::default()
    }
}
