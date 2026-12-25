#!/usr/bin/env bash
# The single verification command. Run it before every commit.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

echo "==> fmt"
cargo fmt --all --check

echo "==> clippy"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> file length"
scripts/check-file-length.sh

echo "==> commit subject rule"
scripts/check-commits.test.sh

echo "==> machete"
cargo machete

echo "==> jscpd"
# Scan only the source directories that exist yet; real duplication still fails (threshold 0).
jscpd_paths=()
for dir in crates web/src; do
  if [ -d "$dir" ]; then
    jscpd_paths+=("$dir")
  fi
done
# The ${arr[@]+...} form keeps an empty array valid under `set -u` on bash < 4.4.
bunx jscpd ${jscpd_paths[@]+"${jscpd_paths[@]}"}

echo "==> tests"
cargo nextest run --workspace --no-tests=pass

echo "==> generated bindings are committed"
# Tests regenerate web/src/lib/proto; any difference from the index means stale bindings.
git diff --exit-code -- web/src/lib/proto
if [ -n "$(git ls-files --others --exclude-standard -- web/src/lib/proto)" ]; then
  echo "untracked generated bindings: git add web/src/lib/proto" >&2
  exit 1
fi

echo "==> golden fixtures vs TypeScript bindings"
scripts/check-ts-golden.sh

if [ -f web/package.json ]; then
  echo "==> web"
  (cd web && bun install --frozen-lockfile && bun run verify)
fi
