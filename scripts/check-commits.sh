#!/usr/bin/env bash
# Fails when a commit in <base>..HEAD does not follow Conventional Commits.
set -euo pipefail

if [ $# -ne 1 ]; then
  echo "usage: $0 <base>" >&2
  exit 2
fi

pattern='^(feat|fix|chore|docs|refactor|test|ci|perf|build)(\([a-z0-9-]+\))?!?: .+'
status=0

while IFS=$'\t' read -r sha subject; do
  if ! [[ "$subject" =~ $pattern ]]; then
    echo "bad commit subject: $sha $subject"
    status=1
  fi
done < <(git log --format='%h%x09%s' "$1..HEAD")

# Not redundant: a loop exits with its last command, which can hide an earlier failure.
exit "$status"
