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
const INTERNAL: [&str; 8] = ["Descriptor", "Host", "Http.Wire", "Iso", "Json.Text", "Percent", "Sqlite.Rows", "Sqlite.Values"];

const MODULES: &[(&str, &str)] = modules![
    "Archive", "Basics", "Bitwise", "Bytes", "Cell", "Channel", "Char", "Codec", "Compress", "Console", "Crypto", "Date", "Debug", "Descriptor", "Dict", "Duration", "Env", "File", "Host", "Http", "Instant", "Iso", "Json", "List", "Maybe",
    "Net", "Path", "Percent", "Process", "Random", "Result", "Set", "Sink", "Size", "Sqlite", "Stream", "String", "Task", "Tcp", "Tls", "Time", "Tuple", "Udp", "Url", "Zone";
    "Http.Wire": "Http/Wire.nuni", "Http.Client": "Http/Client.nuni",
    "Json.Decode": "Json/Decode.nuni", "Json.Encode": "Json/Encode.nuni", "Json.Text": "Json/Text.nuni", "Json.Value": "Json/Value.nuni",
    "Sqlite.Rows": "Sqlite/Rows.nuni", "Sqlite.Values": "Sqlite/Values.nuni",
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// What the library asks another thread for is what the runtime does.
    #[test]
    fn jobs_have_the_runtimes_numbers() {
        let host = MODULES.iter().find(|m| m.0 == "Host").expect("it is there").1;
        let runtime = include_str!("../../../runtime/src/host.c");
        let cases = host.split_once("numberOf what =").expect("the numbers").1.split("\n\n\n").next().unwrap();
        let mut words = cases.split_whitespace().skip(3);
        let mut count = 0;
        while let (Some(name), Some("->"), Some(number)) = (words.next(), words.next(), words.next()) {
            let mut there = String::from("NUNI");
            for c in name.chars() {
                if c.is_uppercase() {
                    there.push('_');
                }
                there.push(c.to_ascii_uppercase());
            }
            let there = format!("{there} = {number}");
            assert!(runtime.contains(&format!("{there},")) || runtime.contains(&format!("{there} }}")), "{there}");
            count += 1;
        }
        assert!(count > 10, "{count} jobs");
    }

    /// The library's own nuni.toml and its files say the same as the list here.
    #[test]
    fn its_manifest_has_every_module() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library/core");
        let mut exposed = crate::manifest::Manifest::read(&dir).expect("its nuni.toml").exposed;
        let mut here = package().exposed;
        exposed.sort();
        here.sort();
        assert_eq!(exposed, here);
        let mut files = Vec::new();
        for (within, dir) in [("", dir.join("src")), ("Http.", dir.join("src/Http")), ("Json.", dir.join("src/Json")), ("Sqlite.", dir.join("src/Sqlite"))] {
            for file in std::fs::read_dir(dir).expect("its sources") {
                let path = file.expect("a file").path();
                if path.is_file() {
                    files.push(format!("{within}{}", path.file_stem().expect("a name").to_string_lossy()));
                }
            }
        }
        let mut all: Vec<&str> = MODULES.iter().map(|m| m.0).collect();
        files.sort();
        all.sort_unstable();
        assert_eq!(files, all);
    }
}
