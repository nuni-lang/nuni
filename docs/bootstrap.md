# From nothing to nuni

nuni is written in nuni, so an earlier one has to build it. `nuni-version` in the root names that one, and `tools/fetch-nuni.sh` fetches it from the releases. That is all that most people and CI need.

This page is for the day on which there is no such release: for another processor, or if the releases were lost.

```sh
tools/bootstrap.sh DIRECTORY
```

It needs Rust, git and a compiler of C, and makes three programs, each with the one before:

| | Made of | Made by |
| --- | --- | --- |
| 1 | the compiler in Rust, commit `b4321d5a` | Rust, in the version that its `rust-toolchain.toml` names |
| 2 | the compiler in nuni, commit `61f57fe`, the last that the first can read | 1 |
| 3 | what is checked out | 2 |

All of it is in the history of this repository, also the library and the runtime that each step uses. The one thing from elsewhere is the package `nuni/toml`, at the commit that `nuni.lock` has.

## When the source needs something newer

A commit may use only what the version in `nuni-version` knows. When that file changes, the third step cannot build the newest source any more, and the version that the file named before becomes a step between: 1, 2, then each version that `nuni-version` ever named, in order.
`git log -p nuni-version` lists them. The file changes only when the source needs it, so that there are few.

## `bootstrap-1`

The first version in `nuni-version` is no release of nuni but the program of the third step, for both processors. GitHub made it with this script when the tag of that name was pushed (`.github/workflows/bootstrap.yml`), and let it make itself once more, which had to give the same program.
It is a pre-release, which `install.sh` never takes, and its page has the checksums.
