#!/usr/bin/env bash
# Checks the subject rule of check-commits.sh against known good and bad
# subjects. Run by verify.sh.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

status=0

expect() {
  local want="$1" subject="$2" got=ok

  scripts/check-commits.sh --subject "$subject" >/dev/null || got=bad

  if [ "$got" != "$want" ]; then
    echo "check-commits: expected $want for subject: '$subject'" >&2
    status=1
  fi
}

for subject in \
  'feat: add the hub' \
  'fix(daemon): close idle sockets' \
  'fix(store,daemon): back up with VACUUM INTO' \
  'refactor!: rename the store' \
  'perf(hub): avoid a clone' \
  'build(docker): pin base images' \
  'ci: build natively'; do
  expect ok "$subject"
done

for subject in \
  'style: blank lines' \
  'feat:no space' \
  'feat: ' \
  'feat:    ' \
  'fix(): empty scope' \
  'fix(a,): trailing comma' \
  'fix(Daemon): upper case scope' \
  'Merge branch feature/x' \
  'update stuff'; do
  expect bad "$subject"
done

exit "$status"
