#!/usr/bin/env bash
# Fails when a tracked source file has more than 300 lines.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

limit=300
status=0

while IFS= read -r file; do
  [ -f "$file" ] || continue
  lines=$(wc -l < "$file")
  if [ "$lines" -gt "$limit" ]; then
    echo "too long ($lines lines, limit $limit): $file"
    status=1
  fi
done < <(git ls-files --cached --others --exclude-standard -- '*.rs' '*.ts' '*.svelte' '*.sh' \
  ':!:web/src/lib/proto/**' ':!:crates/*/tests/golden/**')

# Not redundant: a loop exits with its last command, which can hide an earlier failure.
exit "$status"
