#!/bin/sh
# Installs nuni, or the newest version over an older one:
#
#   curl -fsSL https://raw.githubusercontent.com/nuni-lang/nuni/master/install.sh | bash
#
# Each version is a directory in ~/.local/share/nuni, with the library and the runtime beside the program, and ~/.local/bin/nuni is a link to
# the one that is used. So the versions before stay, and installing one again only moves the link.
#
# NUNI_VERSION=0.1.0-alpha.1 takes that version. NUNI_INSTALL=DIRECTORY puts the link there, and NUNI_HOME=DIRECTORY the versions.
set -eu

fail() {
    echo "nuni: $1" >&2
    exit 1
}

fetch() {
    if command -v curl > /dev/null; then
        curl -fsSL --proto '=https' "$1" -o "$2"
    elif command -v wget > /dev/null; then
        wget -q "$1" -O "$2"
    else
        fail "curl or wget is needed"
    fi
}

# In a function, so that nothing runs if only half of this arrives.
main() {
    [ "$(uname -s)" = Linux ] || fail "it only runs on Linux so far"
    case "$(uname -m)" in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) fail "there is none for $(uname -m)" ;;
    esac

    to=${NUNI_INSTALL:-$HOME/.local/bin}
    home=${NUNI_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/nuni}
    name=nuni-linux-$arch
    from=https://github.com/nuni-lang/nuni/releases
    if [ -n "${NUNI_VERSION:-}" ]; then
        from=$from/download/v${NUNI_VERSION#v}
    else
        from=$from/latest/download
    fi

    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    fetch "$from/$name.tar.gz" "$dir/$name.tar.gz" || fail "cannot download $from/$name.tar.gz"
    fetch "$from/$name.tar.gz.sha256" "$dir/$name.tar.gz.sha256" || fail "cannot download its checksum"
    (cd "$dir" && sha256sum -c "$name.tar.gz.sha256" > /dev/null 2>&1) || fail "the download is damaged: its checksum is another"
    tar -xzf "$dir/$name.tar.gz" -C "$dir"

    # All is moved into place at once, so that it can replace one that runs, and half a version is never there.
    mkdir -p "$to"
    rm -f "$to/.nuni-new"
    if [ -d "$dir/$name/library" ]; then
        version=$("$dir/$name/nuni" --version | cut -d' ' -f2)
        [ -n "$version" ] || fail "what was downloaded does not run here"
        mkdir -p "$home"
        home=$(cd "$home" && pwd)
        rm -rf "$home/.new" "$home/.old"
        cp -R "$dir/$name" "$home/.new"
        if [ -e "$home/$version" ]; then mv "$home/$version" "$home/.old"; fi
        mv "$home/.new" "$home/$version"
        rm -rf "$home/.old"
        ln -s "$home/$version/nuni" "$to/.nuni-new"
    else
        # Up to 0.1.0-alpha.3 all of it was in the program.
        cp "$dir/$name/nuni" "$to/.nuni-new"
        chmod 755 "$to/.nuni-new"
    fi
    mv -f "$to/.nuni-new" "$to/nuni"
    echo "$("$to/nuni" --version) is in $to"

    case ":$PATH:" in
        *":$to:"*) ;;
        *) printf '\nIt is not on your PATH yet. Add this to your shell'"'"'s profile:\n\n    export PATH="%s:$PATH"\n' "$to" ;;
    esac
    if ! command -v "${NUNI_CC:-cc}" > /dev/null; then
        printf '\nnuni needs a C compiler, such as gcc:\n\n'
        if command -v apt-get > /dev/null; then echo "    sudo apt-get install gcc libc6-dev"
        elif command -v dnf > /dev/null; then echo "    sudo dnf install gcc"
        elif command -v pacman > /dev/null; then echo "    sudo pacman -S gcc"
        else echo "    with your system's package manager"
        fi
    fi
    if ls /lib/ld-musl-* > /dev/null 2>&1; then
        printf '\nThis system has musl, and what nuni builds needs glibc so far.\n'
    fi
    printf '\nTo begin:\n\n    nuni new hello\n    cd hello\n    nuni run\n'
}

main
