# Contributing

nuni changes a lot, so for anything larger than a fix please open an issue first.

## Bugs

What helps most is a small program that shows it, what you expected, and what you got, with your system and `cc --version`. A program that
crashes, or gives something else with `--release` than without, is always a bug. So is an error message that did not help you.

## Building

You need Linux and a C compiler. nuni is written in nuni, and each version is built with one before it, which `nuni-version` names:

```sh
tools/fetch-nuni.sh .nuni/before
.nuni/before/nuni build         # makes .nuni/Main; with --release it is faster, and takes longer to make
.nuni/Main test                 # each part of the compiler, and the cases of the specification
```

[`src/README.md`](src/README.md) has the longer checks, which CI runs too. The library and the runtime are read from `library` and `runtime`, so a change there works at once.

The source may use only what the version in `nuni-version` knows. If it should use something newer, that is released first.

## Where things are

| | |
| --- | --- |
| `src` | the compiler and the `nuni` command. [`src/README.md`](src/README.md) says where to begin |
| `library` | the library, in nuni |
| `runtime` | what programs need in C |
| `tests` | the tests, and programs with what they should print |
| `long` | the checks that take minutes |
| `tools` | what CI and a release need |
| `docs/design.md` | what is settled and why |

## Changes

- Add a test that fails without the change.
- `.nuni/Main format` lays out nuni's code, and there is no other style.
- For speed, say what you measured before and after.

What you contribute is under the licences of the project, MIT and Apache 2.0.

## Releases

The version is in `src/Project/Version.nuni`: `0.1.0-alpha.1`, then `0.1.0-alpha.2`. What is new in it is in `docs/releases`, in a file named as its
tag. Once CI has passed on `master`, a tag of that name with a `v` before it
builds the programs and publishes them (`.github/workflows/release.yml`).

The packages, such as `github.com/nuni-lang/csv`, are made in repositories of their own, where their issues and changes belong; a tag there is a
version. `python3 tests/packages/run.py .nuni/Main DIRECTORY` runs the tests of all of them, and the examples of their READMEs, with the nuni
that is here; CI does so too. It takes them from `DIRECTORY/NAME`, or clones them there. The `nuni` in a package's `nuni.toml` is the first nuni that it
works with: raise it when the package uses something new. The programs here use the published versions.
