#!/usr/bin/env bash
# Stop hook: block Claude from finishing while fmt or clippy fail.
# Exit 2 sends stderr back to Claude and keeps the turn going.
# The full test suite is slow and needs Python, so it runs in CI and in the `pr` skill instead.
set -uo pipefail

# Prefer the hook's cwd (follows worktrees), fall back to the project root.
cwd=""
if command -v jq >/dev/null 2>&1; then
  cwd=$(jq -r '.cwd // empty' 2>/dev/null)
fi
cd "${cwd:-${CLAUDE_PROJECT_DIR:-.}}" || exit 0
root=$(git rev-parse --show-toplevel 2>/dev/null) || exit 0
cd "$root" || exit 0

[ -f Cargo.toml ] || exit 0

# Skip turns that touched no Rust or Cargo files.
[ -n "$(git status --porcelain -- '*.rs' '*.toml' 'Cargo.lock')" ] || exit 0

run() {
  local out
  if ! out=$("$@" 2>&1); then
    {
      echo "Stop blocked: \`$*\` failed. Fix it before finishing."
      echo "$out" | tail -n 60
    } >&2
    exit 2
  fi
}

run cargo fmt --all -- --check
run cargo clippy --all-targets --all-features --workspace -- -D warnings
exit 0
