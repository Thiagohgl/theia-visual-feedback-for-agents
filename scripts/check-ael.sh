#!/bin/sh
# Check the staged index, a Git commit, or the working tree.
set -eu
project=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
PATH="$HOME/.local/bin:$PATH"
export PATH
command -v ael >/dev/null || { echo "Install AEL 0.3.0 from https://ael.sh to validate Theia." >&2; exit 1; }
cd "$project"
case "${1:-}" in
  '') root="$project" ;;
  --install)
    hooks="$(git rev-parse --show-prefix).githooks"
    current=$(git config --get --default '' core.hooksPath)
    if [ -n "$current" ] && [ "$current" != "$hooks" ]; then
      echo "Git uses $current. Chain Theia's hooks there to preserve the existing hooks." >&2
      exit 1
    fi
    for hook in pre-commit pre-merge-commit pre-applypatch; do
      if [ -z "$current" ] && [ -x "$(git rev-parse --git-path hooks)/$hook" ]; then
        echo "An active $hook hook already exists. Chain Theia's $hooks/$hook there." >&2
        exit 1
      fi
      chmod +x ".githooks/$hook"
    done
    git config --local core.hooksPath "$hooks"
    echo "Enabled Theia's strict AEL hooks in $hooks."
    root="$project"
    ;;
  --staged|--commit)
    prefix=$(git rev-parse --show-prefix)
    if [ "$1" = --staged ]; then tree=$(git write-tree)
    else tree=$(git rev-parse --verify "${2:?Commit required}^{tree}"); fi
    if [ -n "$prefix" ]; then tree=$(git rev-parse --verify "$tree:${prefix%/}"); fi
    # The subtree has already been selected. checkout-index from a subfolder
    # would filter it a second time and omit the specification.
    cd "$(git rev-parse --show-toplevel)"
    snapshot=$(mktemp -d)
    trap 'rm -rf "$snapshot"' EXIT
    # Use an independent index. Do not mix in unstaged files or untracked pins.
    export GIT_INDEX_FILE="$snapshot/index"
    git read-tree "$tree"
    mkdir "$snapshot/tree"
    git checkout-index --all --prefix="$snapshot/tree/"
    unset GIT_INDEX_FILE
    root="$snapshot/tree"
    ;;
  *) echo "Use --install, --staged, --commit SHA, or no arguments." >&2; exit 2 ;;
esac
test -f "$root/.ael/kcl.mod" || { echo "Missing Theia AEL spec in the selected tree." >&2; exit 1; }
cd "$root"
unset GIT_DIR GIT_WORK_TREE GIT_PREFIX AEL_BASE
ael --no-daemon --root "$root" check --allow-spec-edit --strict
