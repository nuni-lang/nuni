//! `nuni_parity`: the parity harness command line.
//!
//! Commands:
//! - `decode <file>`: decode an `.elmi` or `artifacts.dat` and print every value's
//!   normalized type, one `Module.name : type` per line (aliases expanded).

use std::process::ExitCode;

use nuni_parity::elmbin::{self, Aliases, DependencyInterface, Interface};
use nuni_parity::normtype::normalize;

fn print_values(module: &str, iface: &Interface) {
    for (name, ann) in &iface.values {
        println!("{module}.{name} : {}", normalize(&elmbin::to_raw(&ann.tipe, Aliases::Expand)));
    }
}

fn decode(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if path.ends_with("artifacts.dat") {
        let (ifaces, _) = elmbin::read_artifacts_ifaces(&bytes).map_err(|e| e.to_string())?;
        for (module, d) in &ifaces {
            if let DependencyInterface::Public(iface) = d {
                print_values(module, iface);
            }
        }
    } else {
        let iface = elmbin::read_elmi(&bytes).map_err(|e| e.to_string())?;
        // Elm names `.elmi` files by hyphenated module name (`Foo-Bar.elmi` is `Foo.Bar`).
        let stem = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("?");
        print_values(&stem.replace('-', "."), &iface);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["decode", path] => nuni_parity::on_big_stack(|| decode(path)),
        _ => Err("usage: nuni_parity decode <file.elmi|artifacts.dat>".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nuni_parity: {e}");
            ExitCode::FAILURE
        }
    }
}
