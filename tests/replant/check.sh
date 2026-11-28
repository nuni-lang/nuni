#!/bin/sh
# Re-plants (architecture: Conformance tests, "Re-plants"): each `<ref>.patch` here
# reintroduces a fixed frontend bug. This checks that every patch still applies to HEAD and
# that its test then fails. Run it under the memory cap (CLAUDE.md), from the repository:
#   tests/replant/check.sh [tests/replant/<ref>.patch ...]
# A patch starts with three lines before its diff (git apply skips them):
#   replant: <ref>
#   test: suite <conformance test path>            (nuni_suite's runner must fail on it)
#   test: cargo <cargo test arguments>             (that test must fail, or hang past 15 min)
# then one line saying what the bug was.
set -u
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
wt="$root/target/replant/worktree"
export CARGO_TARGET_DIR="$root/target/replant/target"
[ $# -gt 0 ] || set -- tests/replant/*.patch
failed=0
for p in "$@"; do
    test=$(sed -n 's/^test: //p' "$p" | head -n 1)
    git worktree remove --force "$wt" 2>/dev/null
    git worktree add --force --detach "$wt" HEAD >/dev/null 2>&1 || { echo "$p: no worktree"; exit 2; }
    if ! git -C "$wt" apply "$root/$p"; then
        echo "FAIL $p: does not apply"
        failed=1
        continue
    fi
    case "$test" in
        suite\ *)
            path=${test#suite }
            out=$(cd "$wt" && cargo test -q --release -j 4 -p nuni_suite --test frozen every_conformance_test_meets_its_headers -- --test-threads=4 2>&1)
            if printf '%s' "$out" | grep -q "\"$path: "; then caught=1; else caught=0; fi
            ;;
        cargo\ *)
            # The patched tree must build: a patch that breaks the build proves nothing.
            # shellcheck disable=SC2086
            if ! (cd "$wt" && cargo test -q --release -j 4 --no-run ${test#cargo } >/dev/null 2>&1); then
                echo "FAIL $p: does not build"
                failed=1
                continue
            fi
            # shellcheck disable=SC2086
            if (cd "$wt" && timeout 900 cargo test -q --release -j 4 ${test#cargo } -- --test-threads=4 >/dev/null 2>&1); then caught=0; else caught=1; fi
            ;;
        *)
            echo "FAIL $p: no test line"
            failed=1
            continue
            ;;
    esac
    if [ "$caught" = 1 ]; then echo "ok   $p: $test fails"; else echo "FAIL $p: $test still passes"; failed=1; fi
done
git worktree remove --force "$wt" 2>/dev/null
exit $failed
