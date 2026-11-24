//! I2, I3 and I5 on any input: the tree reprints the input exactly, is well formed, and the
//! parser survives any nesting. Then the whole pipeline (`nuni_driver::check` through Names,
//! so imports and canonicalization too, against elm/core's sources from the corpus cache or
//! `$NUNI_FUZZ_ELM_CORE`; without them, against no dependencies) runs on it: a panic anywhere
//! fails the target (libFuzzer's panic hook aborts before the driver's `catch_unwind` could
//! turn it into an `Internal` diagnostic), and so does any `Internal` diagnostic.
//!
//! The first byte picks the parse options (bit 0: kernel package; bits 0–1: package); the rest
//! is the source. Seeds are the conformance tests and parity fixtures, each behind the flag
//! bytes 0, 1 and 2:
//!
//! ```sh
//! find tests/conformance tests/parity-fixtures -name '*.elm' -size -20k | while read f; do
//!   for b in 0 1 2; do { printf "\\x0$b"; cat "$f"; } > fuzz/corpus/parse_roundtrip_wellformed/$b-$(echo "$f" | tr / _); done
//! done
//! ```
#![no_main]

use libfuzzer_sys::fuzz_target;
use nuni_base::{DiagKind, FileId};
use nuni_driver::{ModuleSource, Options, Package, Project, check};
use nuni_syntax::{ParseOptions, SourceText, lex, parse};

/// elm/core 1.0.5's sources, loaded once.
fn core() -> Option<&'static Package> {
    static CORE: std::sync::OnceLock<Option<Package>> = std::sync::OnceLock::new();
    CORE.get_or_init(|| {
        let dir =
            std::env::var_os("NUNI_FUZZ_ELM_CORE").map(std::path::PathBuf::from).or_else(|| {
                Some(
                    std::path::PathBuf::from(std::env::var_os("HOME")?)
                        .join(".cache/nuni/corpus/src/elm/core/1.0.5"),
                )
            })?;
        let root = dir.parent()?.parent()?.parent()?.to_path_buf();
        let pkgs = nuni_elm_project::Packages { root: &root, solution: None };
        let (p, _) = nuni_elm_project::load_with(&dir, &pkgs).ok()?;
        p.packages.into_iter().next()
    })
    .as_ref()
}

fuzz_target!(|data: &[u8]| {
    let Some((&flags, src)) = data.split_first() else { return };
    let src = src.to_vec();
    nuni_base::on_big_stack(move || {
        let opts = ParseOptions { kernel: flags & 1 != 0, package: flags & 3 != 0 };
        let text = SourceText::new(src.clone()).expect("fuzz inputs are small");
        let (tree, _) = parse(lex(&text, FileId(0)), FileId(0), opts);
        assert_eq!(tree.print(text.bytes()), text.bytes(), "I2: the tree reprints the input");
        tree.verify().expect("I3");

        let name = match (opts.kernel, opts.package) {
            (true, _) => "elm/fuzz",
            (false, true) => "author/project",
            _ => "app",
        };
        let project = Project {
            packages: vec![Package {
                name: name.into(),
                modules: vec![ModuleSource {
                    name: "Main".into(),
                    bytes: src,
                    in_source_dir: false,
                }],
                direct_deps: if core().is_some() { vec![1] } else { Vec::new() },
                ..Package::default()
            }],
            root: 0,
        };
        let mut project = project;
        project.packages.extend(core().cloned());
        let options = Options { through: nuni_base::Phase::Names, ..Options::default() };
        let result = check(&project, &options);
        for m in &result.modules {
            let internal: Vec<_> =
                m.diagnostics.iter().filter(|d| d.kind == DiagKind::Internal).collect();
            assert!(internal.is_empty(), "internal errors: {internal:?}");
        }
    });
});
