#!/usr/bin/env bash
# A stand-in for bwrap in tests (the real one needs user namespaces; the golden argv tests and the
# Docker smoke pin the real command line). It applies each `--bind SRC DST` and
# `--ro-bind SRC DST` by rewriting a DST prefix in `--chdir` and in the command after `--`,
# applies each `--setenv KEY VALUE` (with the value rewritten the same way), ignores every other
# option, and execs the command. Only `HOME`, `PATH` and `GIT_ALLOW_PROTOCOL` keep the values the
# test set: its own home and tools, and the clone's widened protocols (see `support/mod.rs`).
# Ignoring `--tmpfs` leaves the agent's home visible, which no test relies on.
set -euo pipefail

sources=()
targets=()
setenvs=()
chdir=""

while [ "$#" -gt 0 ]; do
  case "$1" in
    --) shift; break ;;
    --bind | --ro-bind) sources+=("$2"); targets+=("$3"); shift 3 ;;
    --setenv)
      case "$2" in
        HOME | PATH | GIT_ALLOW_PROTOCOL) ;;
        *) setenvs+=("$2" "$3") ;;
      esac
      shift 3
      ;;
    --bind-try | --ro-bind-try) shift 3 ;;
    --chdir) chdir="$2"; shift 2 ;;
    --proc | --dev | --tmpfs) shift 2 ;;
    *) shift ;;
  esac
done

# The host path of `$1`: the latest mount whose target is it or one of its parents wins.
rewrite() {
  local word="$1" i target

  for ((i = ${#targets[@]} - 1; i >= 0; i--)); do
    target="${targets[i]}"

    if [ "$word" = "$target" ]; then
      printf '%s' "${sources[i]}"
      return
    fi

    case "$word" in
      "$target"/*) printf '%s' "${sources[i]}${word#"$target"}"; return ;;
    esac
  done

  printf '%s' "$word"
}

for ((i = 0; i < ${#setenvs[@]}; i += 2)); do
  export "${setenvs[i]}=$(rewrite "${setenvs[i + 1]}")"
done

if [ -n "$chdir" ]; then
  cd "$(rewrite "$chdir")"
fi

command=()

for word in "$@"; do
  command+=("$(rewrite "$word")")
done

exec "${command[@]}"
