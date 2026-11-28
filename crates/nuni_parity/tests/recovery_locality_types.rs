//! I9 for types (milestone 4, checkpoint 7): see `locality`. Through Types, every definition
//! that does not refer to the mutated one keeps its Types diagnostics and its type. The
//! planted `nuniI9Probe = 1 + "a"` is a Types error in an unrelated definition, kept by every
//! mutant. At least 15% of the mutants must change a Types diagnostic or a type. Half the
//! modules are checked with their annotations stripped.

mod locality;

#[test]
fn types_and_type_errors_are_local() {
    locality::run(&locality::Config {
        phase: nuni_base::Phase::Types,
        mutants: 2_000,
        seed: 0x1209_2028,
        probe: b"\n\n\nnuniI9Probe =\n    1 + \"a\"\n",
        min_changed: 15.0,
        strip_half: true,
        syntax_mutants: false,
        min_cascades: (100, 100),
    });
}
