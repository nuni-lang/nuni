//! I2, I3 and I5 on any input: the tree reprints the input exactly, is well formed, matches the
//! shape table (`nuni_syntax::shape`), and the parser survives any nesting. Then the whole
//! pipeline (`nuni_driver::check` through Names, so imports and canonicalization too, against
//! elm/core's sources from the vendored prelude) runs on it: a panic anywhere fails the target
//! (libFuzzer's panic hook aborts before the driver's `catch_unwind` could turn it into an
//! `Internal` diagnostic), and so does any `Internal` diagnostic.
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

/// elm/core's sources, from the vendored prelude, loaded once.
fn core() -> &'static Package {
    static CORE: std::sync::OnceLock<Package> = std::sync::OnceLock::new();
    CORE.get_or_init(|| {
        let prelude = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/prelude");
        let project =
            nuni_suite::load::load_file(Vec::new(), prelude.as_ref()).expect("the prelude");
        project.packages.into_iter().find(|p| p.name == "elm/core").expect("elm/core")
    })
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
        nuni_syntax::shape::conforms(&tree).expect("the tree matches the shape table");

        let name = match (opts.kernel, opts.package) {
            (true, _) => "elm/fuzz",
            (false, true) => "author/project",
            _ => "app",
        };
        let project = Project {
            packages: vec![
                Package {
                    name: name.into(),
                    modules: vec![ModuleSource {
                        name: "Main".into(),
                        bytes: src,
                        in_source_dir: false,
                    }],
                    direct_deps: vec![1],
                    ..Package::default()
                },
                core().clone(),
            ],
            root: 0,
        };
        let options = Options { through: nuni_base::Phase::Names, ..Options::default() };
        let result = check(&project, &options);
        for m in &result.modules {
            let internal: Vec<_> =
                m.diagnostics.iter().filter(|d| d.kind == DiagKind::Internal).collect();
            assert!(internal.is_empty(), "internal errors: {internal:?}");
        }
    });
});
