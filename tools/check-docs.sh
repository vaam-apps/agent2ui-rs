#!/bin/sh
# The docs checks CI runs (the `docs` job) and anyone can run before pushing.
#   sh tools/check-docs.sh [BASE]    BASE defaults to origin/main.
# 1. The agent guide stays within its context budget.
# 2. The Markdown pages this change touches pass the plain-language check, in the paragraphs it touched.
set -eu
base=${1:-origin/main}
skills=.agents/skills
node "$skills/aa-context-budget/scripts/context-budget.mjs" --strict
files=$(git diff --name-only --diff-filter=AM "$base" -- '*.md' \
  ':!.agents' ':!.claude' ':!.goose' ':!.kiro' ':!.opencode' ':!CHANGELOG.md' || true)
if [ -z "$files" ]; then
  echo "no Markdown page changed since $base"
  exit 0
fi
# shellcheck disable=SC2086
node "$skills/aa-plain-language/scripts/prose-check.mjs" --strict --diff "$base" $files
