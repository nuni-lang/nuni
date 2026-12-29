#!/bin/sh
# Makes nuni from nothing but its history, a compiler of C and Rust:
#
#   tools/bootstrap.sh DIRECTORY [COMMIT]        DIRECTORY/nuni/.nuni/Main is the program, made of COMMIT or of what is checked out
#
# nuni is built by the version before it. The first one was built by a compiler in Rust, which knows the language of that time. So there are
# three steps, each in a copy of this repository at the commit that it needs:
#
#   1. Rust builds the last compiler in Rust.
#   2. That builds the last source of the one in nuni that it can read.
#   3. That builds COMMIT.
#
# The third step works as long as COMMIT needs nothing newer than what the second knows. After that a commit in between comes before it.
# docs/bootstrap.md has more, also what was made in this way.
set -eu

rust=b4321d5a
readable=61f57fe

[ $# = 1 ] || [ $# = 2 ] || { echo "usage: tools/bootstrap.sh DIRECTORY [COMMIT]" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
wanted=$(git -C "$root" rev-parse "${2:-HEAD}")
[ ! -e "$1" ] || { echo "$1 is there already" >&2; exit 1; }
mkdir -p "$1"
cd "$1"
here=$(pwd)

copy() {
    git clone -q --no-checkout "$root" "$1"
    git -C "$1" checkout -q "$2"
}

# The compiler of the second step stood beside a directory `nuni` with the library, and still looks for that.
mkdir before
copy before/nuni "$rust"
copy before/compiler "$readable"
copy nuni "$wanted"

echo "1. The compiler in Rust"
(cd before/nuni && { command -v rustup > /dev/null && rustup toolchain install; cargo build --locked --release -j "${JOBS:-4}" -p nuni; })
echo "2. The first one in nuni"
# Without --release: the one in Rust writes that as a single file of C, for which the compiler of C needs more than 6 GB.
(cd before/compiler && NUNI_CC=cc "$here/before/nuni/target/release/nuni" build)
echo "3. $wanted"
(cd nuni && NUNI_CC="${NUNI_CC:-cc}" "$here/before/compiler/.nuni/Main" build --release)
nuni/.nuni/Main --version
