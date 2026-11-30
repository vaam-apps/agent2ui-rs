#!/usr/bin/env bash
# What a change needs, before the jobs start: `rust=true|false` and `docs=true|false`.
#
#   tools/ci-changes.sh BASE HEAD   the commits between them (CI)
#   tools/ci-changes.sh BASE        BASE against the working tree, new files included (locally)
#   tools/ci-changes.sh             everything
#
#   rust    fmt, clippy, test, doc, deny   the crates, the lockfile, the toolchain, clippy.toml, deny.toml
#   docs    docs                           docs/, every Markdown page, .agents/ (the context budget reads its
#                                          skills), tools/check-docs.sh
#
# **Fails open**: no usable diff base, or a change to Cargo.toml, Cargo.lock, rust-toolchain.toml, clippy.toml,
# deny.toml or `.github/` (this workflow included), runs both.
set -euo pipefail

base=${1:-}
head=${2:-}
rust=true
docs=true

# The files that decide how anything is built or checked.
shared='Cargo\.(toml|lock)|rust-toolchain\.toml|clippy\.toml|deny\.toml|\.github/'

if [ -n "$base" ] && [ "$base" != 0000000000000000000000000000000000000000 ] \
  && changed="$(git diff --name-only "$base" ${head:+"$head"})"; then
  [ -n "$head" ] || changed+=$'\n'"$(git ls-files -o --exclude-standard)"
  printf 'Changed:\n%s\n' "$changed" >&2
  grep -qE "^(crates/|${shared})" <<<"$changed" || rust=false
  grep -qE "^(docs/|.*\.md$|\.agents/|\.(claude|goose|kiro|opencode)/|tools/check-docs\.sh|${shared})" <<<"$changed" || docs=false
else
  echo "No usable diff base: running everything." >&2
fi

# In CI the answers must reach `$GITHUB_OUTPUT` (the `changes` job's `outputs:` reads them from there);
# locally they are just printed. `tee -a` does both in CI, so the step log shows what the gate decided.
if [ -n "${GITHUB_OUTPUT:-}" ]; then
  { echo "rust=$rust"; echo "docs=$docs"; } | tee -a "$GITHUB_OUTPUT"
else
  echo "rust=$rust"
  echo "docs=$docs"
fi
