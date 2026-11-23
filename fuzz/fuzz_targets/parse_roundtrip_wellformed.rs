//! I2, I3 and I5 on any input: the tree reprints the input exactly, is well formed, and the
//! parser survives any nesting. Then the whole pipeline (`nuni_driver::check`, so `analyze`
//! too) runs on it: a panic anywhere fails the target (libFuzzer's panic hook aborts before
//! the driver's `catch_unwind` could turn it into an `Internal` diagnostic), and so does any
//! `Internal` diagnostic.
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
            (true, _) => "elm/core",
            (false, true) => "author/project",
            _ => "app",
        };
        let project = Project {
            packages: vec![Package {
                name: name.into(),
                modules: vec![ModuleSource { name: "Main".into(), bytes: src, in_source_dir: false }],
                ..Package::default()
            }],
            root: 0,
        };
        let result = check(&project, &Options::default());
        for m in &result.modules {
            let internal: Vec<_> = m.diagnostics.iter().filter(|d| d.kind == DiagKind::Internal).collect();
            assert!(internal.is_empty(), "internal errors: {internal:?}");
        }
    });
});
