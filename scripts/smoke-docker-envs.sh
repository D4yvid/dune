#!/usr/bin/env bash
# Project package set checks for scripts/smoke-docker.sh, which sources this file after
# scripts/smoke-docker-engines.sh and provides `in_dune`, `agent_client`, `reply_field`,
# `engine_command`, `start_session`, `close_session`, `pid_of`, `wait_transcript`, `$echoed`,
# `$profile_id` and `$project_id` (the project `smoke-agents`).
#
# Network: `project.env.build` runs `nix build` inside the project's sandbox against the pinned
# nixpkgs, which needs github.com (the flake) and cache.nixos.org (`hello` comes from the cache).
# The wait for the answer is bounded by $nix_timeout seconds.

check_envs() {
  local out path roots agent session_path

  echo "==> project.env.build builds .dune/packages.nix through Nix in the project's sandbox"
  in_dune -u dune-agent dune sh -c "mkdir -p /work/smoke-agents/.dune && printf '%s\n' \
    '{ pkgs }: pkgs.buildEnv { name = \"dune-project-env\"; paths = [ pkgs.hello ]; }' \
    > /work/smoke-agents/.dune/packages.nix"
  out=$(engine_command "{\"kind\":\"project.env.build\",\"project_id\":\"$project_id\"}")
  path=$(reply_field "$out" project.env path)
  [[ "$path" =~ ^/nix/store/[0-9a-z]{32}-[^/[:space:]]+$ ]] \
    || { echo "smoke failed: project.env.build did not answer a store path: $out" >&2; exit 1; }
  echo "the package set is built: $path"

  roots=$(in_dune dune nix-store --gc --print-roots)
  grep -F "/nix/var/nix/gcroots/dune/envs/smoke-agents" <<< "$roots" | grep -qF "$path" \
    || { echo "smoke failed: the envs link is not a GC root of $path: $roots" >&2; exit 1; }
  echo "the envs link is a GC root"
  [ "$(in_dune dune stat -c '%U:%a' /nix/var/nix/gcroots/dune/envs)" = root:755 ] \
    || { echo "smoke failed: the envs folder is not root:755" >&2; exit 1; }
  in_dune -u dune-agent dune "$path/bin/hello" >/dev/null \
    || { echo "smoke failed: $path/bin/hello does not run" >&2; exit 1; }

  echo "==> a new session of the project has the package set first on its PATH"
  start_session "$profile_id"
  wait_transcript "$started" "$echoed" "the session did not answer"
  agent=$(pid_of "/usr/local/bin/dune acp fake")
  [ -n "$agent" ] || { echo "smoke failed: no agent process" >&2; exit 1; }
  # The agent's environ is readable only by its own user; filter it on this side,
  # as the image has no sed.
  session_path=$(in_dune -u dune-agent dune cat "/proc/$agent/environ" | tr '\0' '\n' | grep '^PATH=' | cut -d= -f2-)
  case "$session_path" in
    "$path/bin:"*) ;;
    *) echo "smoke failed: the agent's PATH is $session_path, not $path/bin first" >&2; exit 1 ;;
  esac
  [ "$(in_dune -u dune-agent dune env "PATH=$session_path" sh -c 'command -v hello')" = "$path/bin/hello" ] \
    || { echo "smoke failed: hello does not resolve from the agent's PATH" >&2; exit 1; }
  echo "hello runs from the agent's PATH ($path/bin/hello)"
  close_session "$started" "$agent"
}
