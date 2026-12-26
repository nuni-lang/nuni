# The program bank

Generated programs, each a directory test (`elm.json` and `src/`) whose headers hold elm
0.19.1's answers. `cargo test -p nuni_suite` checks nuni against
them with no oracle (`every_bank_program_meets_its_headers`) and checks the spread and size
rules (`bank_spread.rs`).

They were made, and judged by Elm's compiler, with a tool that ends at the tag `milestone-E4`.

`<generator>/<seed>-<n>` is program `n` of `seed` (`nuni_suite::bank`); a program depends
only on its seed and number, so running `bank` with a larger count adds programs and keeps the
existing ones. Programs Elm could not judge, or that a ledger rule touches, are never written.
