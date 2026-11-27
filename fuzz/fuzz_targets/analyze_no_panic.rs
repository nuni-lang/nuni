//! `analyze` on any module (architecture: Verification, fuzz targets): canonicalization and
//! inference never panic and never report an internal error, whatever the tree, against fixed
//! elm/core interfaces. elm/core 1.0.5 is analyzed once, through Names, from the corpus cache
//! (or `$NUNI_FUZZ_ELM_CORE`); each input is then parsed as an application's `Main`, its
//! imports resolved against elm/core's modules by name, and analyzed through Main. Without
//! elm/core it is analyzed against no imports.
#![no_main]

use std::collections::HashMap;
use std::sync::Arc;

use libfuzzer_sys::fuzz_target;
use nuni_base::{DiagKind, FileId, Interner, ModuleId, Phase};
use nuni_ir::Interface;
use nuni_syntax::{SourceText, SyntaxKind, lex, parse};

struct Core {
    interner: Interner,
    /// Module name → its id and interface.
    modules: HashMap<String, (ModuleId, Arc<Interface>)>,
}

fn core() -> Option<&'static Core> {
    static CORE: std::sync::OnceLock<Option<Core>> = std::sync::OnceLock::new();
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
        let (project, _) = nuni_elm_project::load_with(&dir, &pkgs).ok()?;
        let options = nuni_driver::Options { through: Phase::Names, ..Default::default() };
        let result = nuni_driver::check(&project, &options);
        let modules = result
            .modules
            .iter()
            .map(|m| (m.name.clone(), (m.id, result.interfaces[m.id.0 as usize].clone())))
            .collect();
        Some(Core { interner: result.interner, modules })
    })
    .as_ref()
}

fuzz_target!(|data: &[u8]| {
    let src = data.to_vec();
    nuni_base::on_big_stack(move || {
        let core = core();
        let mut interner = core.map_or_else(Interner::new, |c| c.interner.clone());
        let n = core.map_or(0, |c| c.modules.len() as u32);
        let file = FileId(n);
        let text = SourceText::new(src).expect("fuzz inputs are small");
        let (mut tree, local) = parse(lex(&text, file), file, nuni_driver::parse_options("app"));
        tree.name_syms.remap(&interner.merge(&local));
        drop(local);
        let canonical = nuni_ir::ModuleName {
            author: interner.intern("author"),
            project: interner.intern("project"),
            module: interner.intern("Main"),
        };
        let defaults: &[nuni_sema::ImportSpec] =
            if core.is_some() { nuni_sema::default_imports("app") } else { &[] };
        // The default imports, then the written ones, each to elm/core's module of that name.
        let mut names: Vec<String> = defaults.iter().map(|d| d.module.to_owned()).collect();
        for c in tree.children(tree.root()) {
            if tree.node(c).kind != SyntaxKind::Import {
                continue;
            }
            let name = tree
                .children(c)
                .into_iter()
                .find(|&n| tree.node(n).kind == SyntaxKind::ModuleName)
                .and_then(|n| tree.first_significant(n))
                .map(|t| {
                    let (s, e) = tree.tokens.range(t);
                    String::from_utf8_lossy(&text.bytes()[s as usize..e as usize]).into_owned()
                })
                .unwrap_or_default();
            names.push(name);
        }
        let imports: Vec<nuni_sema::Import<'_>> = names
            .iter()
            .map(|name| match core.and_then(|c| c.modules.get(name)) {
                Some((id, iface)) => nuni_sema::Import { module: *id, interface: Some(iface) },
                None => nuni_sema::Import { module: ModuleId(u32::MAX), interface: None },
            })
            .collect();
        let input = nuni_sema::ModuleInput {
            module: ModuleId(n),
            file,
            source: text.bytes(),
            tree: &tree,
            interner: &interner,
            canonical,
            kernel: false,
            defaults,
            imports: &imports,
            through: Phase::Main,
            field_rank: &nuni_sema::field_rank(&interner),
        };
        let out = nuni_sema::analyze(&input);
        let internal: Vec<_> =
            out.diagnostics.iter().filter(|d| d.kind == DiagKind::Internal).collect();
        assert!(internal.is_empty(), "internal errors: {internal:?}");
    });
});
