//! Canonicalization and inference on any module (architecture: Verification, fuzz targets),
//! through [`nuni_driver::Session`], the way `check` analyzes one: they never panic and never
//! report an internal error, and an accepted module's typed IR passes recheck (I7) and holds
//! no poison. The session is an application over the vendored prelude (elm/core, elm/json)
//! whose `Main` imports every module they expose, so each is read; each input is then analyzed
//! as a module of that application, named by its header (`Main` without one), through Main.
#![no_main]

use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;
use nuni_base::{DiagKind, Phase};
use nuni_driver::Session;

fn session() -> &'static Session {
    static SESSION: OnceLock<Session> = OnceLock::new();
    SESSION.get_or_init(|| {
        let prelude = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/prelude");
        let project =
            nuni_suite::load::load_file(Vec::new(), prelude.as_ref()).expect("the prelude");
        let mut main = String::from("module Main exposing (..)\n\n");
        for pkg in project.packages.iter().filter(|p| p.name.starts_with("elm/")) {
            for m in &pkg.exposed {
                main.push_str(&format!("import {m}\n"));
            }
        }
        main.push_str("\n\nmain =\n    0\n");
        let project =
            nuni_suite::load::load_file(main.into_bytes(), prelude.as_ref()).expect("the prelude");
        nuni_base::on_big_stack(|| {
            let options = nuni_driver::Options { through: Phase::Types, ..Default::default() };
            let result = nuni_driver::check(&project, &options);
            Session::new(&project, result)
        })
    })
}

fuzz_target!(|data: &[u8]| {
    let session = session();
    let bytes = data.to_vec();
    // On a big stack for recheck, which walks the typed IR.
    nuni_base::on_big_stack(move || {
        let out = session.analyze(bytes, session.root(), Phase::Main);
        let internal: Vec<_> =
            out.diagnostics.iter().filter(|d| d.kind == DiagKind::Internal).collect();
        assert!(internal.is_empty(), "internal errors: {internal:?}");
        if out.verdict == nuni_driver::Verdict::Accept {
            let typed = out.typed.as_ref().expect("an accepted module was analyzed");
            if let Err(e) = nuni_recheck::recheck(typed, out.deps()) {
                panic!("recheck: {:?}", &e[..e.len().min(3)]);
            }
            if let Err(e) = nuni_recheck::poison_free(typed) {
                panic!("accepted with poison: {}", e.message);
            }
        }
    });
});
