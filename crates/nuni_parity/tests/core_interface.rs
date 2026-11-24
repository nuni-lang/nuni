//! elm/core's interface as nuni builds it, against facts about elm/core 1.0.5 taken from its
//! documentation (independent of nuni): the operators' associativity and precedence. Needs
//! the oracle (its home holds elm/core).

use nuni_driver::{Options, check};
use nuni_ir::Assoc;

#[test]
fn elm_core_operators_have_their_documented_fixity() {
    let Some(oracle) =
        nuni_parity::testing::oracle_or_skip(nuni_parity::oracle::default_cache_root().unwrap())
    else {
        return;
    };
    let packages = oracle.ensure_elm_home().expect("the oracle's home").join("0.19.1/packages");
    let core = packages.join("elm/core/1.0.5");
    let pkgs = nuni_elm_project::Packages { root: &packages, solution: None };
    let (project, _) = nuni_elm_project::load_with(&core, &pkgs).expect("elm/core loads");
    let options = Options { through: nuni_base::Phase::Names, ..Options::default() };
    let result = check(&project, &options);
    let mut got = std::collections::BTreeMap::new();
    for iface in &result.interfaces {
        for b in &iface.binops {
            let module = result.interner.resolve(iface.canonical.module).to_owned();
            got.insert(result.interner.resolve(b.name).to_owned(), (module, b.assoc, b.prec));
        }
    }
    use Assoc::*;
    let want = [
        ("|>", "Basics", Left, 0),
        ("<|", "Basics", Right, 0),
        ("||", "Basics", Right, 2),
        ("&&", "Basics", Right, 3),
        ("==", "Basics", Non, 4),
        ("<", "Basics", Non, 4),
        ("++", "Basics", Right, 5),
        ("::", "List", Right, 5),
        ("+", "Basics", Left, 6),
        ("-", "Basics", Left, 6),
        ("*", "Basics", Left, 7),
        ("//", "Basics", Left, 7),
        ("^", "Basics", Right, 8),
        ("<<", "Basics", Left, 9),
        (">>", "Basics", Right, 9),
    ];
    for (op, module, assoc, prec) in want {
        assert_eq!(got.get(op), Some(&(module.to_owned(), assoc, prec)), "{op}");
    }
}
