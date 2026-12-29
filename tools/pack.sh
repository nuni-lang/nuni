#!/bin/sh
# Packs what install.sh installs:
#
#   tools/pack.sh PROGRAM NAME        makes NAME.tar.gz and NAME.tar.gz.sha256 here, with the directory NAME in it
#
# PROGRAM is a nuni that was built from this source. It finds the library and the runtime beside itself.
set -eu

[ $# = 2 ] || { echo "usage: tools/pack.sh PROGRAM NAME" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
[ ! -e "$2" ] || { echo "$2 is there already" >&2; exit 1; }

mkdir -p "$2/docs"
cp "$1" "$2/nuni"
strip "$2/nuni"
# Only what git has, and not what was built in there.
(cd "$root" && git archive HEAD library runtime docs/errors.md LICENSE-MIT LICENSE-APACHE) | tar -x -C "$2"
rm -rf "$2/runtime/tests"
"$2/nuni" licenses > "$2/LICENSES.txt"
tar -czf "$2.tar.gz" "$2"
sha256sum "$2.tar.gz" > "$2.tar.gz.sha256"
