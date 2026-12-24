# Shared by tests/replant/check.sh and tests/snapshot/check-plants.sh (sourced, with $root
# set to the repository): a fresh worktree at HEAD with one patch applied.
#   patched_worktree <worktree> <patch>
# Returns 1 (after a FAIL line) when the patch does not apply; exits 2 without a worktree.
patched_worktree() {
    git worktree remove --force "$1" 2>/dev/null
    git worktree add --force --detach "$1" HEAD >/dev/null 2>&1 || { echo "$2: no worktree"; exit 2; }
    git -C "$1" apply "$root/$2" || { echo "FAIL $2: does not apply"; return 1; }
}
