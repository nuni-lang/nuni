#!/bin/sh
# The self-snapshot's planted changes (plan E1): each `plants/<class>.patch` changes one class
# of elmx's output that Elm's gates cannot see. This checks that `self-snapshot check` is clean
# on HEAD, then that it reports each plant, with entries, in every set the patch heads. Run it
# under the memory cap (CLAUDE.md), from the repository, after `self-snapshot record`:
#   tests/snapshot/check-plants.sh [tests/snapshot/plants/<class>.patch ...]
# A patch starts with three lines before its diff (git apply skips them):
#   plant: <class>
#   sets: <set> ...        (each must report a difference with its entries)
# then one line saying what the plant changes. Plants run one after another: the drill-down of
# a digest-only set builds the baseline in one shared worktree.
set -u
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
. "$root/tests/lib/patched-worktree.sh"
# The plants are applied to HEAD, so HEAD is what must be clean: refuse a dirty tree.
git diff --quiet HEAD || { echo "the tree is dirty: commit first (the plants apply to HEAD)"; exit 2; }
wt="$root/target/snapshot-plants/worktree"
[ $# -gt 0 ] || set -- tests/snapshot/plants/*.patch
# HEAD and the plants build into separate directories: one shared directory lets a plant's
# binary stand in for HEAD's.
head_target="$root/target"
plant_target="$root/target/snapshot-plants/target"
build() { (cd "$1" && CARGO_TARGET_DIR="$2" cargo build -q --release -j 4 -p elmx_parity); }
sets_of() { sed -n 's/^sets: //p' "$1" | head -n 1; }

# HEAD must be clean on every set a plant heads, or a report proves nothing.
all=$(for p in "$@"; do sets_of "$p"; done | tr ' ' '\n' | sort -u | tr '\n' ' ')
args=$(for s in $all; do printf -- '--set %s ' "$s"; done)
build "$root" "$head_target" || { echo "HEAD does not build"; exit 2; }
# shellcheck disable=SC2086
out=$("$head_target/release/elmx_parity" self-snapshot check --jobs 4 $args 2>&1)
clean=$?
if [ "$clean" != 0 ]; then
    printf '%s\n' "$out"
    echo "HEAD is not clean (self-snapshot check exits $clean)"
    exit 2
fi

failed=0
for p in "$@"; do
    patched_worktree "$wt" "$p" || { failed=1; continue; }
    if ! build "$wt" "$plant_target"; then echo "FAIL $p: does not build"; failed=1; continue; fi
    sets=$(sets_of "$p")
    args=$(for s in $sets; do printf -- '--set %s ' "$s"; done)
    # shellcheck disable=SC2086
    out=$(cd "$wt" && "$plant_target/release/elmx_parity" self-snapshot check --jobs 4 $args 2>&1)
    code=$?
    if [ "$code" != 1 ]; then echo "FAIL $p: exit $code, not 1"; failed=1; continue; fi
    for s in $sets; do
        if printf '%s\n' "$out" | grep -A1 "^DIFFERS $s/" | grep -q '^    [-+] '; then
            echo "ok   $p: reported in $s"
        else
            echo "FAIL $p: no difference with entries in $s"
            failed=1
        fi
    done
done
git worktree remove --force "$wt" 2>/dev/null
exit $failed
