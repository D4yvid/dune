#!/usr/bin/env bash
# Fails when a commit in <base>..HEAD does not follow Conventional Commits.
set -euo pipefail

if [ $# -ne 1 ]; then
  echo "usage: $0 <base>" >&2
  exit 2
fi

# One or more comma-separated scopes: `fix(store,daemon): ...`.
pattern='^(feat|fix|chore|docs|refactor|test|ci|perf|build)(\([a-z0-9-]+(,[a-z0-9-]+)*\))?!?: .+'
status=0

while IFS=$'\t' read -r sha subject; do
  if ! [[ "$subject" =~ $pattern ]]; then
    echo "bad commit subject: $sha $subject"
    status=1
  fi
# Merge commits are skipped: on a pull request CI checks out GitHub's
# synthetic "Merge <head> into <base>" commit, and GitFlow merges are not
# authored subjects.
done < <(git log --no-merges --format='%h%x09%s' "$1..HEAD")

# Not redundant: a loop exits with its last command, which can hide an earlier failure.
exit "$status"
