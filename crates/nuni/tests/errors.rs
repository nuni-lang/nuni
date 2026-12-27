//! `docs/errors.md`: of each page with examples, the first has its error and the second none.

use nuni_base::DiagKind;
use nuni_driver::{Options, check};

/// The codes `source` gives.
fn errors(source: &str) -> Vec<u16> {
    let whole = match source.starts_with("module ") {
        true => source.to_owned(),
        false => format!("module Main exposing (..)\n\n{source}"),
    };
    let options = Options { through: nuni_base::Phase::Patterns, ..Options::default() };
    let result = check(&nuni_project::load_file(whole.into_bytes()), &options);
    let module = result.modules.iter().find(|m| m.package == 0).expect("the module");
    let found = module.diagnostics.iter().filter(|d| d.kind == DiagKind::Error);
    found.chain(&module.warnings).map(|d| d.code.0).collect()
}

#[test]
fn every_page_shows_its_error_and_a_way_out() {
    nuni_base::on_big_stack(|| {
        let pages = include_str!("../../../docs/errors.md");
        let (mut shown, mut wrongs) = (0, String::new());
        for page in pages.split("\n## ").skip(1) {
            let code: u16 = page[..4].parse().expect("a code");
            let examples: Vec<&str> =
                page.split("```nuni\n").skip(1).filter_map(|p| p.split("```").next()).collect();
            if examples.is_empty() {
                continue;
            }
            let [wrong, right] = examples[..] else { panic!("{code}: two examples") };
            let found = errors(wrong);
            if !found.contains(&code) {
                wrongs.push_str(&format!("{code}: the first example gives {found:?}\n"));
            }
            let found = errors(right);
            if !found.is_empty() {
                wrongs.push_str(&format!("{code}: the second example gives {found:?}\n"));
            }
            shown += 1;
        }
        assert!(wrongs.is_empty(), "{wrongs}");
        assert!(shown >= 30, "{shown}");
    });
}
