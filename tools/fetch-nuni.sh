#!/bin/sh
# Fetches the nuni that builds this source, which `nuni-version` names, into DIRECTORY:
#
#   tools/fetch-nuni.sh DIRECTORY        DIRECTORY/nuni is the program
#
# The checksum that is published with it is compared. For those that were made by hand it is in docs/bootstrap.md too.
set -eu

[ $# = 1 ] || { echo "usage: tools/fetch-nuni.sh DIRECTORY" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(cat "$root/nuni-version")
case "$version" in
    [0-9]*) tag=v$version ;;
    *) tag=$version ;;
esac
name=nuni-linux-$(uname -m)
from=https://github.com/nuni-lang/nuni/releases/download/$tag

mkdir -p "$1"
cd "$1"
curl -fsSL --proto '=https' --retry 3 -O "$from/$name.tar.gz" -O "$from/$name.tar.gz.sha256"
sha256sum -c "$name.tar.gz.sha256"
tar -xzf "$name.tar.gz" --strip-components 1
rm "$name.tar.gz" "$name.tar.gz.sha256"
./nuni --version
