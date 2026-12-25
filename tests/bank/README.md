# The program bank

Generated programs, each a directory test (`elm.json` and `src/`) whose headers hold elm
0.19.1's answers (architecture: Program bank). `cargo test -p elmx_suite` checks elmx against
them with no oracle (`every_bank_program_meets_its_headers`) and checks the spread and size
rules (`bank_spread.rs`).

Made with (from the repository root):

    elmx_parity bank types 1 400
    elmx_parity bank names 1 400
    elmx_parity bank mutants 1 400
    elmx_parity freeze tests/bank

`<generator>/<seed>-<n>` is program `n` of `seed` (`elmx_suite::bank`); a program depends
only on its seed and number, so running `bank` with a larger count adds programs and keeps the
existing ones. Programs Elm could not judge, or that a ledger rule touches, are never written.
