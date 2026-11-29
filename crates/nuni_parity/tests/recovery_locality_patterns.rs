//! I9 for patterns and `main` (milestone 5, checkpoint 5): see `locality`. Through Patterns,
//! every definition that does not refer to the mutated one keeps its Patterns diagnostics and
//! its type; the planted `nuniI9Probe` is a `case` missing `::`. Through Main, the planted
//! `main = ()` (only in modules without a `main`) keeps its `BAD MAIN TYPE`. Each also on
//! syntax mutants, whose broken definition adds no error of any phase after Syntax. What
//! changes is mostly types (corpus definitions have no Patterns or Main errors to lose): about
//! 37% of the local mutants (100% of the syntax ones, whose definition becomes poison).

mod locality;

const PATTERNS_PROBE: &[u8] =
    b"\n\n\nnuniI9Probe nuniI9List =\n    case nuniI9List of\n        [] ->\n            0\n";
const MAIN_PROBE: &[u8] = b"\n\n\nmain =\n    ()\n";

#[test]
fn pattern_errors_are_local() {
    locality::run(&locality::Config {
        phase: nuni_base::Phase::Patterns,
        mutants: 1_000,
        seed: 0x1209_2053,
        probe: PATTERNS_PROBE,
        min_changed: 25.0,
        strip_half: true,
        syntax_mutants: false,
        min_cascades: (0, 100),
    });
}

#[test]
fn pattern_errors_survive_a_syntax_error_elsewhere() {
    locality::run(&locality::Config {
        phase: nuni_base::Phase::Patterns,
        mutants: 500,
        seed: 0x1209_2054,
        probe: PATTERNS_PROBE,
        min_changed: 90.0,
        strip_half: true,
        syntax_mutants: true,
        min_cascades: (0, 100),
    });
}

#[test]
fn main_errors_are_local() {
    locality::run(&locality::Config {
        phase: nuni_base::Phase::Main,
        mutants: 500,
        seed: 0x1209_2055,
        probe: MAIN_PROBE,
        min_changed: 25.0,
        strip_half: true,
        syntax_mutants: false,
        min_cascades: (0, 100),
    });
}

#[test]
fn main_errors_survive_a_syntax_error_elsewhere() {
    locality::run(&locality::Config {
        phase: nuni_base::Phase::Main,
        mutants: 500,
        seed: 0x1209_2056,
        probe: MAIN_PROBE,
        min_changed: 90.0,
        strip_half: true,
        syntax_mutants: true,
        min_cascades: (0, 100),
    });
}
