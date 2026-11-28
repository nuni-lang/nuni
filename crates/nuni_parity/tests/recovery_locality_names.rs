//! I9 for names (milestone 3, checkpoint 8): see `locality`. Corpus modules have no Names
//! errors; the planted `nuniI9Probe = nuniI9Unbound` gives "keep them" one to keep.

mod locality;

#[test]
fn names_diagnostics_are_local() {
    locality::run(&locality::Config {
        phase: nuni_base::Phase::Names,
        mutants: 2_000,
        seed: 0x1209_2027,
        probe: b"\n\n\nnuniI9Probe =\n    nuniI9Unbound\n",
        min_changed: 5.0,
        strip_half: false,
        syntax_mutants: false,
        min_cascades: (100, 100),
    });
}
