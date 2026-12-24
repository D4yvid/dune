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
bunx jscpd "${jscpd_paths[@]}"

echo "==> tests"
cargo nextest run --workspace --no-tests=pass

if [ -f web/package.json ]; then
  echo "==> web"
  (cd web && bun install --frozen-lockfile && bun run typecheck)
fi
