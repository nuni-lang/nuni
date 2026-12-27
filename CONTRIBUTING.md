# Contributing

nuni changes a lot, so for anything larger than a fix please open an issue first.

## Bugs

What helps most is a small program that shows it, what you expected, and what you got, with your system and `cc --version`. A program that
crashes, or gives something else with `--release` than without, is always a bug. So is an error message that did not help you.

## Building

You need Linux, a C compiler and [Rust](https://rustup.rs); `rust-toolchain.toml` says which version, and rustup fetches it.

```sh
cargo build --profile gate -p nuni              # target/gate/nuni, with the checks between the compiler's passes
cargo test --profile gate --workspace -j 4 -- --test-threads=4
```

The whole suite takes several minutes and some gigabytes of memory. The library and the runtime are part of the binary: build again after a
change in `library/` or `runtime/`.

## Where things are

| | |
| --- | --- |
| `crates/nuni_syntax`, `nuni_canon`, `nuni_types` | the front end: parsing, names, types |
| `crates/nuni_core`, `nuni_middle`, `nuni_low`, `nuni_c` | the back end: optimizing, reference counting, C |
| `crates/nuni` | the `nuni` command |
| `library` | the library, in nuni |
| `runtime` | what programs need in C |
| `tests`, `crates/nuni_suite` | programs with what they should print, and what runs them |
| `docs/design.md` | what is settled and why |

## Changes

- Add a test that fails without the change.
- The text of error messages is only in the `messages.rs` and `mismatch.rs` files.
- Do not run `cargo fmt --all`: some tables are laid out by hand. `target/gate/nuni format` is for nuni's own code.
- For speed, say what you measured before and after.

What you contribute is under the licences of the project, MIT and Apache 2.0.

## Releases

The version is in `Cargo.toml`: `0.1.0-alpha.1`, then `0.1.0-alpha.2`. What is new in it is in `docs/releases`, in a file named as its
tag. Once CI has passed on `master`, a tag of that name with a `v` before it
builds the programs and publishes them (`.github/workflows/release.yml`).

The packages in `packages/published.toml` have repositories of their own, `github.com/nuni-lang/NAME`, which are written from here:
`python3 packages/export.py NAME DIRECTORY` makes what is in one, and a tag there is its version. Before that, `python3 packages/check.py target/gate/nuni`
installs each and runs the example of its README. The `nuni` in its `nuni.toml` is the first nuni that it works with: raise it when a package
uses something new.
