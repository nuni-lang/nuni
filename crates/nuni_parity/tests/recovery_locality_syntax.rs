//! I9 on syntax mutants (milestone 5, checkpoint 2): see `locality`. A mutant whose mutated
//! definition no longer parses is kept (its header and imports still parse): that definition
//! is a broken item bound to the poison type, and every definition that does not refer to it
//! keeps its Names and Types diagnostics, its resolution and its type (plan M5, recovery). The
//! broken definition adds no diagnostic its pristine version lacked. Its own diagnostics rarely
//! change (corpus definitions have none), so few planted diagnostic cascades are required;
//! through Types its type changes (to the poison type), so type cascades are plentiful.

mod locality;

#[test]
fn names_survive_a_syntax_error_elsewhere() {
    locality::run(&locality::Config {
        phase: nuni_base::Phase::Names,
        mutants: 500,
        seed: 0x1209_2051,
        probe: b"\n\n\nnuniI9Probe =\n    nuniI9Unbound\n",
        min_changed: 50.0,
        strip_half: false,
        syntax_mutants: true,
        min_cascades: (0, 0),
    });
}

#[test]
fn types_survive_a_syntax_error_elsewhere() {
    locality::run(&locality::Config {
        phase: nuni_base::Phase::Types,
        mutants: 500,
        seed: 0x1209_2052,
        probe: b"\n\n\nnuniI9Probe =\n    1 + \"a\"\n",
        min_changed: 15.0,
        strip_half: true,
        syntax_mutants: true,
        min_cascades: (0, 100),
    });
}
