#!/usr/bin/env bash
# Type-checks every golden fixture against the generated TypeScript bindings.
# Each fixture is inlined as an object literal, so wrong tags, missing fields and
# excess properties all fail the compile.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

golden=crates/dune-proto/tests/golden/v1
proto="$PWD/web/src/lib/proto"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

{
  echo "import type { ClientFrame, Envelope, Welcome } from \"$proto\";"
  i=0
  for file in "$golden"/*.json; do
    name=$(basename "$file")
    case "$name" in
      hello*.json | command-*.json) type=ClientFrame ;;
      welcome.json) type=Welcome ;;
      *) type=Envelope ;;
    esac
    i=$((i + 1))
    echo "export const f$i: $type = $(cat "$file"); // $name"
  done
} > "$tmp/golden.ts"

cat > "$tmp/tsconfig.json" <<JSON
{ "compilerOptions": { "strict": true, "noEmit": true, "target": "ES2022", "module": "ESNext", "moduleResolution": "bundler", "skipLibCheck": true, "allowImportingTsExtensions": true }, "files": ["golden.ts"] }
JSON

# Use web's pinned TypeScript so the check matches `bun run check`.
tsc=web/node_modules/.bin/tsc
if [ ! -x "$tsc" ]; then
  (cd web && bun install --frozen-lockfile >/dev/null)
fi
"$tsc" -p "$tmp/tsconfig.json"
echo "golden fixtures match the generated TypeScript types"
