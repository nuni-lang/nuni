# The switch to the compiler in nuni

Done on 2026-12-29: `0.1.0-alpha.4` is the first release made with the compiler in nuni, `last-rust` is the last commit with the one in Rust, and what follows is the plan as it was written the day before. It was released before the owner had used it in Zed for some days, as "Before it is done" asks, and the slow cases in `docs/compiler.md`, "When it is right", were known.
It is not about speed: that is the release after.

It was tried on a copy: the two repositories were merged, everything of Rust was removed, all 1,158 tests passed there, and the result ran a new project from a directory as it would
be installed. "Tried" below means there. Codex has reviewed this, and its remarks are in it.

## What the repository looks like

```
nuni.toml  nuni.lock  src/  tests/  long/     the compiler, its tests, and the checks that take minutes
library/  runtime/  docs/  bench/  install.sh    as today
```

- **History.** `compiler` is merged with `git merge --allow-unrelated-histories`, so each commit of both stays. Three files are in both and are put together by hand: `README.md`,
  `.gitignore` and `.gitattributes`. (Tried.)
- **What goes:** `crates`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `rustfmt.toml`. The commit before gets the tag `last-rust`, so all of it is found again with one name.
- **Tests.** The programs in `tests/host`, `core`, `run`, `time`, `url` and `conformance` stay: the new compiler is checked with them today. For `tests/bank`, `prelude` and `fixtures`, which
  only the tests in Rust read, each is either run by the new tests or removed, after a look at what it checks that nothing else does.
- **To keep a file is not to keep what it checks.** 123 files in `tests/conformance` also say which type a value has or what a name means (`expect-type`, `expect-resolved`), and the new tests do not read
  that yet. Each test in Rust is looked at for such things before it goes.
- The paths `../nuni/…` in `tests` and `long` become paths from the root, so that a clone may have any name. (Tried.)
- The directory `compiler` on the owner's computer stays until alpha.4 is out and works. It is deleted only when the owner says so.

## How it is installed

The Rust binary has the library and the runtime inside of it. The new one reads them from files, and they are put beside it, as Go does:

```
~/.local/share/nuni/0.1.0-alpha.4/    nuni  library/  runtime/  docs/errors.md  LICENSE
~/.local/bin/nuni                     a link to the nuni in there
```

- The program finds them from its own place, through the link. (Tried.) The same rule finds them in a clone of this repository, so there is one way and no setting.
- `install.sh` unpacks into a new directory and then moves the link, so a version is there wholly or not at all. The version before stays beside it: going back is moving the link.
- `NUNI_INSTALL=DIRECTORY` says where the link goes, as today, and `NUNI_HOME=DIRECTORY` where the versions go.
- The download is about 13 MB, and was 7.

Files and not one binary, because then they can be read: "go to definition" on `List.map` opens the real file. Nothing needs to be unpacked at the first start either.

## How it is built: each version by the one before

`nuni-version` in the root names the release that builds this source, for example `0.1.0-alpha.4`. CI and people download that one and run `nuni build --release`. The source may
use only what that release knows, and of the library and the runtime only what that release has with it. When it should use something newer, there is a release first, and then the file is changed.

**The first time there is no such release**, as alpha.3 cannot read this source. So once, by a workflow of its own (`.github/workflows/bootstrap.yml`):

1. The compiler in Rust builds `61f57fe` of `compiler`, the last commit it can read.
2. That one builds the source of the switch, on x86-64 and on ARM.
3. The two programs become the release `bootstrap-1` on GitHub, marked as a pre-release so that `install.sh` never takes it.

`docs/bootstrap.md` then has the exact commits of all that was used, also of the library, the runtime and `toml`, the checksums, and the commands, so that anybody can do it again. If GitHub ever lost the
releases, that is the way back.

The first two steps were done on x86-64: the result was, byte for byte, the compiler that had built itself. On ARM they are still to do.

## CI and releases

- **CI**, on both processors: download the compiler that `nuni-version` names, build A with it, B with A, and compare the C that A and B make of the source: that must be the same (`long/src/Itself.nuni` does it). The release before may well make other C. Then `nuni test`, the programs in `long`,
  and the packages with Postgres and Redis. No Rust anywhere. Today CI runs for `master` only, so the branch is named there too.
- **Release**: the same build, linked with all of the C library inside so that it runs on any Linux, as today. That needs `-static`, which `nuni build` does not give; for the release, `NUNI_CC` is a script that adds it. Then it is packed as above; tried from the archive, outside of the clone, with a new project, `doc`, `explain` and `licenses`; then published by the tag.

## What gets worse

- The compiler takes longer than the one in Rust. How much is measured before the release and stands in its notes.
- Programs take 0.7 to 1.25 times as long as those of the Rust compiler. `docs/compiler.md` wanted none to be slower; this gives that up for alpha.4, and the release after makes it good.
- Some options change: `--message-format json` is `--json`, `check --fix` only removes imports that are not used, and `dump` is gone. The notes of the release say so.
- Reading the source of nuni now needs a nuni of the right version, where any Rust did before.

## Before it is done

On the commit that becomes the release, nothing known to be wrong, and:

1. The list "When it is right" in `docs/compiler.md`. Open today: the types in `tests/conformance`, tests for each condition of each optimization, functions that no test reaches, damaged files with the new patterns, and ARM.
2. The owner has used it in Zed for some days.

The merge does not have to wait for these, as it is only on this computer until it is pushed. The release does.

## The order

| | Step | Can be undone |
| --- | --- | --- |
| 1 | Merge, remove Rust, new paths, `install.sh`, CI: all in a branch `self-hosted`, only here | yes, wholly |
| 2 | The rest of the list; the owner uses it in Zed from that branch | |
| 3 | Push the branch, so that CI runs on GitHub, with the release `bootstrap-1` | yes |
| 4 | `self-hosted` becomes `master`; the tag `last-rust` | yes: `last-rust` still builds |
| 5 | The tag `v0.1.0-alpha.4`, right after 4: the new `install.sh` finds alpha.3 until then, and must install that too | alpha.3 stays, and `NUNI_VERSION=0.1.0-alpha.3` installs it |
| 6 | The grammar and the Zed extension with the new patterns are pushed | yes |

After that the library and the packages may use the new patterns, and speed is next. Steps 3 to 6 are asked for one by one.
