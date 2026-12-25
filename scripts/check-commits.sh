#!/usr/bin/env bash
# Fails when a commit in <base>..HEAD does not follow Conventional Commits.
# `--subject <text>` checks one subject instead (used by check-commits.test.sh).
set -euo pipefail

usage() {
  echo "usage: $0 <base> | --subject <text>" >&2
  exit 2
}

# Types from AGENTS.md; one or more comma-separated scopes
# (`fix(store,daemon): ...`); the description starts with a non-space.
pattern='^(feat|fix|chore|docs|refactor|test|ci|perf|build)(\([a-z0-9-]+(,[a-z0-9-]+)*\))?!?: [^[:space:]].*'

valid() {
  [[ "$1" =~ $pattern ]]
}

if [ "${1:-}" = "--subject" ]; then
  [ $# -eq 2 ] || usage
  valid "$2"
  exit
fi

[ $# -eq 1 ] || usage

status=0

while IFS=$'\t' read -r sha subject; do
  if ! valid "$subject"; then
    echo "bad commit subject: $sha $subject"
    status=1
  fi
# Merge commits are skipped: on a pull request CI checks out GitHub's
# synthetic "Merge <head> into <base>" commit, and GitFlow merges are not
# authored subjects.
done < <(git log --no-merges --format='%h%x09%s' "$1..HEAD")

# Not redundant: a loop exits with its last command, which can hide an earlier failure.
exit "$status"
