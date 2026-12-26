#!/usr/bin/env bash
# Engine installation checks for scripts/smoke-docker.sh, which sources this file after
# scripts/smoke-docker-worktrees.sh and provides `in_dune`, `agent_client`, `reply_field`,
# `$nix_timeout` and `$per_user_profile` (from scripts/smoke-docker-agents.sh).
#
# Network: `engine.install codex` runs `nix profile add` against the pinned nixpkgs, which needs
# github.com (the flake) and cache.nixos.org (codex is not unfree and comes from the cache).
# Each command is bounded by $nix_timeout seconds.

# Sends the engine command $1 through `dune client` and prints everything the client printed.
# The client leaves 10 s after its stdin ends, and an install takes longer, so stdin (a FIFO)
# stays open until the answer (a result or an error) is in, for at most $nix_timeout seconds. A
# client that dies ends the wait at once.
engine_command() {
  local log fifo client

  log=$(mktemp)
  fifo=$(mktemp -u)
  mkfifo "$fifo"
  agent_client < "$fifo" > "$log" 2>&1 &
  client=$!
  exec 3> "$fifo"
  printf '%s\n' "$1" >&3
  for _ in $(seq 1 $((nix_timeout / 2))); do
    kill -0 "$client" 2>/dev/null || break
    grep -Eq '"type":"(result|error)"' "$log" && break
    sleep 2
  done
  exec 3>&-
  wait "$client" || true
  cat "$log"
  rm -f "$log" "$fifo"
}

# The jq predicate $2 (over the array of all client output lines) must hold in the output $1.
engine_expect() {
  in_dune dune jq -e -s "$2" <<< "$1" >/dev/null \
    || { echo "smoke failed: $3: $1" >&2; exit 1; }
}

# The version of codex that `engine.available` lists, or an empty string.
codex_version() {
  local out

  out=$(printf '%s\n' '{"kind":"engine.available"}' | agent_client)
  in_dune dune jq -r -s '[.[] | select(.type == "result" and .data.reply.kind == "engine.available")
    | .data.reply.engines[] | select(.engine == "codex") | "\(.state) \(.version // "")"] | first' <<< "$out"
}

check_engines() {
  local out listed owner

  echo "==> engine.install codex goes through the launcher and ends installed"
  out=$(engine_command '{"kind":"engine.install","engine":"codex"}')
  [ "$(reply_field "$out" engine engine.state)" = installed ] \
    || { echo "smoke failed: engine.install did not end installed: $out" >&2; exit 1; }
  engine_expect "$out" \
    'any(.[]; .type == "engine.updated" and .data.engine == "codex" and .data.state == "installing")' \
    "no engine.updated installing"
  engine_expect "$out" \
    'any(.[]; .type == "engine.updated" and .data.engine == "codex" and .data.state == "installed")' \
    "no engine.updated installed"
  echo "codex is installed: $(reply_field "$out" engine engine.version)"

  listed=$(codex_version)
  case "$listed" in
    "installed "?*) echo "engine.available lists codex ($listed)" ;;
    *) echo "smoke failed: engine.available lists codex as: $listed" >&2; exit 1 ;;
  esac

  owner=$(in_dune dune stat -c '%U:%a' /nix/var/nix/profiles/per-user/dune-agent)
  [ "$owner" = dune-agent:755 ] \
    || { echo "smoke failed: per-user/dune-agent is $owner, not dune-agent:755" >&2; exit 1; }
  echo "per-user/dune-agent is $owner"

  echo "==> engine.remove codex ends absent"
  out=$(engine_command '{"kind":"engine.remove","engine":"codex"}')
  [ "$(reply_field "$out" engine engine.state)" = absent ] \
    || { echo "smoke failed: engine.remove did not end absent: $out" >&2; exit 1; }
  [ "$(codex_version)" = "absent " ] \
    || { echo "smoke failed: engine.available still lists codex: $(codex_version)" >&2; exit 1; }
  echo "codex is removed"
}
