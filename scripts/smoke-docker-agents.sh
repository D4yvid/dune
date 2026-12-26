#!/usr/bin/env bash
# Agent session checks for scripts/smoke-docker.sh, which sources this file after
# scripts/smoke-docker-launcher.sh and provides `in_dune`, `compose`, `pid_of` and
# a running `dune-smoke` stack whose owner password is `smoke-test-pw`.
#
# Network: the engine-install check runs `nix profile add <pinned nixpkgs>#hello`, which
# needs access to channels.nixos.org and cache.nixos.org (the image build needs
# the network too). It is bounded by $nix_timeout seconds.

agent_token=/tmp/smoke-client-token
nix_timeout=600
per_user_profile=/nix/var/nix/profiles/per-user/dune-agent
# The nixpkgs revision dune pins (DEFAULT_NIXPKGS): no Nix command uses the bare registry entry.
nixpkgs_pin=github:NixOS/nixpkgs/ff8c1669a92f2e940794464130164ea73ed8c9a6

# Runs `dune client` against the stack as the dune user.
agent_client() {
  in_dune -u dune dune dune client --url http://127.0.0.1:7420 --token-file "$agent_token" "$@"
}

# The first result of kind $2 (a reply kind) in the client output $1, as the
# jq path $3 into the reply.
reply_field() {
  in_dune dune jq -r "select(.type == \"result\" and .data.reply.kind == \"$2\") | .data.reply.$3" <<< "$1" \
    | head -n 1
}

wait_healthy() {
  for _ in $(seq 1 60); do
    if in_dune dune curl -fsS http://127.0.0.1:7420/v1/health >/dev/null 2>&1; then
      return 0
    fi
    sleep 1
  done
  compose logs dune >&2
  echo "smoke failed: $1" >&2
  exit 1
}

# Polls the transcript of session $1 until the jq predicate $2, applied to its
# array of items, holds (at most 60 seconds). $3 names the check for failures.
wait_transcript() {
  local out request="{\"kind\":\"session.transcript\",\"session_id\":\"$1\",\"from\":0,\"limit\":200}"
  local select='[.[] | select(.type == "result" and .data.reply.kind == "session.transcript") | .data.reply.items] | first | '

  for _ in $(seq 1 60); do
    out=$(printf '%s\n' "$request" | agent_client 2>/dev/null || true)
    if in_dune dune jq -e -s "$select$2" <<< "$out" >/dev/null 2>&1; then
      return 0
    fi
    sleep 1
  done
  echo "smoke failed: $3: $out" >&2
  exit 1
}

# Starts a session of profile $1 in the project (prompt "hi") and sets
# `started` to its id.
start_session() {
  local out

  out=$(printf '%s\n' "{\"kind\":\"session.start\",\"profile_id\":\"$1\",\"project_id\":\"$project_id\",\"title\":null,\"prompt\":\"hi\"}" \
    | agent_client)
  started=$(reply_field "$out" session session.id)
  [ -n "$started" ] || { echo "smoke failed: no session: $out" >&2; exit 1; }
  echo "session $started"
}

# The daemon puts its harness rule before the first prompt; the fake echoes it all.
echoed='[.[] | select(.kind == "agent") | .text] | any(startswith("echo: ") and endswith("hi"))'

# Starts a session on the fake engine and checks its answer and its processes.
check_agent_session() {
  local out holder agent nspid

  echo "==> a session runs the fake engine in a holder (agent uid) and a sandbox"
  out=$(printf '%s\n%s\n%s\n' smoke-test-pw \
    '{"kind":"engine.profile.add","name":"fake","engine":"acp-command","account":"default","model":null,"command":["dune","acp","fake"]}' \
    '{"kind":"project.create","name":"smoke-agents"}' \
    | agent_client --password-stdin)
  profile_id=$(reply_field "$out" engine.profile profile.id)
  project_id=$(reply_field "$out" project project.id)
  [ -n "$profile_id" ] && [ -n "$project_id" ] \
    || { echo "smoke failed: no profile or project: $out" >&2; exit 1; }
  echo "profile $profile_id, project $project_id"

  start_session "$profile_id"
  session_id=$started
  wait_transcript "$session_id" "$echoed" "no echo of the prompt"
  wait_transcript "$session_id" 'any(.[]; .kind == "tool" and .title == "Read README.md")' "no tool row"
  echo "the agent answered the prompt"

  holder=$(pid_of "/usr/local/bin/dune hold --session $session_id")
  agent=$(pid_of "/usr/local/bin/dune acp fake")
  [ -n "$holder" ] && [ -n "$agent" ] \
    || { echo "smoke failed: no holder ($holder) or agent ($agent)" >&2; exit 1; }
  # The holder runs outside the sandbox as the agent uid; its agent, the
  # sandbox's child, runs as the same uid inside the sandbox.
  [ "$(in_dune dune stat -c %u "/proc/$holder")" = "$DUNE_UID" ] \
    || { echo "smoke failed: the holder does not run as the agent uid" >&2; exit 1; }
  [ "$(in_dune dune stat -c %u "/proc/$agent")" = "$DUNE_UID" ] \
    || { echo "smoke failed: the agent does not run as the agent uid" >&2; exit 1; }
  nspid=$(in_dune dune cat "/proc/$agent/status" | grep '^NSpid:')
  echo "agent $nspid"
  [ "$(awk '{ print NF }' <<< "$nspid")" = 3 ] \
    || { echo "smoke failed: the agent has no PID namespace" >&2; exit 1; }
  # From the agent's root: its project is there; the data dir and the other
  # projects are not. /work/core is another project's folder that
  # scripts/smoke-docker.sh creates in its "core packages" check.
  in_dune -u dune-agent dune sh -c "test -d /proc/$agent/root/work/smoke-agents \
    && test ! -e /proc/$agent/root/work/core \
    && test ! -e /proc/$agent/root/var/lib/dune" \
    || { echo "smoke failed: the agent is not sandboxed to its project" >&2; exit 1; }
  echo "holder $holder runs as uid $DUNE_UID; agent $agent is sandboxed"
  check_agent_mcp
}

# The agent's `dune mcp` runs in the real sandbox as the agent user, reaches the daemon's
# socket through the read-only setgid bind of /run/dune-mcp, and searches its project.
check_agent_mcp() {
  local word=mcpsmokeword

  echo "==> the agent's dune mcp server answers from inside the sandbox"
  in_dune -u dune-agent dune sh -c "printf '$word is here\n' > /work/smoke-agents/README.md"
  printf '%s\n' "{\"kind\":\"session.prompt\",\"session_id\":\"$session_id\",\"text\":\"mcp search {\\\"pattern\\\":\\\"$word\\\"}\"}" \
    | agent_client >/dev/null
  wait_transcript "$session_id" \
    "any(.[]; .kind == \"agent\" and (.text | test(\"README.md:[0-9]+:$word\")))" \
    "dune mcp did not find the README word"
  echo "dune mcp searched the project from inside the sandbox"
}

# A restart of dune serve in the middle of a turn loses and repeats nothing.
check_agent_restart() {
  local serve ticks_once='([.[] | select(.kind == "agent") | .text] | join("")) as $text
    | (last.kind == "turn_end")
      and all(range(1; 7); . as $n | ([$text | match("tick \($n)"; "g")] | length) == 1)'

  echo "==> dune serve restarts in the middle of a turn"
  (printf '%s\n' "{\"kind\":\"session.prompt\",\"session_id\":\"$session_id\",\"text\":\"sleep 6\"}"; sleep 5) \
    | agent_client >/dev/null 2>&1 &
  sleep 2
  serve=$(pid_of "/usr/local/bin/dune serve")
  [ -n "$serve" ] || { echo "smoke failed: no dune serve process" >&2; exit 1; }
  in_dune dune kill -9 "$serve"
  wait || true
  wait_healthy "serve was not restarted"
  wait_transcript "$session_id" "$ticks_once" "the transcript after the restart is wrong"
  echo "serve $serve was killed at tick 2; tick 1..6 appear once each, then the turn ends"
}

# Closes session $1 and waits for the agent process $2 to go. The launcher
# removes the session's folder (hold.log included) before the close answers.
close_session() {
  local out

  [ -n "$2" ] || { echo "smoke failed: no agent process to wait for (session $1)" >&2; exit 1; }
  out=$(printf '%s\n' "{\"kind\":\"session.close\",\"session_id\":\"$1\"}" | agent_client)
  [ "$(reply_field "$out" session session.state)" = closed ] \
    || { echo "smoke failed: close: $out" >&2; exit 1; }
  in_dune dune test ! -e "/home/dune-agent/.local/state/dune/sessions/$1" \
    || { echo "smoke failed: the session folder outlived its closed session" >&2; exit 1; }
  echo "the session folder of $1 is gone"
  for _ in $(seq 1 25); do
    in_dune dune test -e "/proc/$2" || { echo "agent $2 is gone"; return 0; }
    sleep 0.4
  done
  echo "smoke failed: the agent $2 outlived its closed session" >&2
  exit 1
}

# The install command of docs/install/docker.md, with a small package, then an
# engine that lives in the agent user's per-user profile folder, started by the
# launcher: its sandbox must see that folder. The engine runs the profile's
# `hello` (the marker lands in the project) and then the fake agent. Its path
# is under /nix/var/nix/profiles, which the launcher's engine policy allows.
check_engine_install() {
  local engine=$per_user_profile/smoke-engine marker=/work/smoke-agents/.engine-marker agent out

  echo "==> the launcher's sandbox sees what the agent user installs"
  grep -q "\"$nixpkgs_pin\"" crates/dune-launcher/src/engines/mod.rs \
    || { echo "smoke failed: nixpkgs_pin differs from DEFAULT_NIXPKGS" >&2; exit 1; }
  # Only the per-user profile has `hello`: the wrapper finds it by name on the
  # sandbox's PATH (the per-user profile first, then the default one).
  in_dune dune test ! -e /nix/var/nix/profiles/default/bin/hello \
    || { echo "smoke failed: the default profile already has hello" >&2; exit 1; }
  in_dune dune sh -c "install -d -o dune-agent -g dune-agent $per_user_profile"
  in_dune -u dune-agent -e HOME=/home/dune-agent dune \
    timeout "$nix_timeout" nix profile add --profile "$per_user_profile/profile" "$nixpkgs_pin#hello" \
    || { echo "smoke failed: nix profile add (network to the Nix cache needed, limit ${nix_timeout}s)" >&2; exit 1; }
  in_dune -u dune-agent dune sh -c "printf '%s\n' \
    '#!/nix/var/nix/profiles/default/bin/sh' \
    'hello > $marker' \
    'exec /usr/local/bin/dune acp fake' > $engine && chmod 755 $engine"
  out=$(printf '%s\n' "{\"kind\":\"engine.profile.add\",\"name\":\"wrapped\",\"engine\":\"acp-command\",\"account\":\"default\",\"model\":null,\"command\":[\"$engine\"]}" \
    | agent_client)
  wrapped_id=$(reply_field "$out" engine.profile profile.id)
  [ -n "$wrapped_id" ] || { echo "smoke failed: no profile: $out" >&2; exit 1; }
  start_session "$wrapped_id"
  wait_transcript "$started" "$echoed" "the wrapped engine did not answer"
  agent=$(pid_of "/usr/local/bin/dune acp fake")
  [ "$(in_dune -u dune-agent dune cat "$marker")" = "Hello, world!" ] \
    || { echo "smoke failed: the sandbox did not run the per-user hello" >&2; exit 1; }
  echo "the engine ran hello, found on the sandbox PATH in the per-user profile, inside the launcher's sandbox"
  close_session "$started" "$agent"
}

# A session without a project works in a scratch folder, which survives its
# close (the session can be reopened and resumed).
check_scratch_close() {
  local out id scratch

  echo "==> closing a session without a project keeps its scratch folder"
  out=$(printf '%s\n' "{\"kind\":\"session.start\",\"profile_id\":\"$profile_id\",\"project_id\":null,\"title\":null,\"prompt\":\"hi\"}" \
    | agent_client)
  id=$(reply_field "$out" session session.id)
  [ -n "$id" ] || { echo "smoke failed: no projectless session: $out" >&2; exit 1; }
  wait_transcript "$id" "$echoed" "the projectless session did not answer"
  close_session "$id" "$(pid_of "/usr/local/bin/dune acp fake")"
  scratch=/home/dune-agent/scratch/$id
  in_dune dune test -d "$scratch" \
    || { echo "smoke failed: the scratch folder went with the closed session" >&2; exit 1; }
  echo "the scratch folder of $id survives its close"
}

check_agents() {
  check_agent_session
  check_agent_restart
  echo "==> session.close ends the session and its processes"
  close_session "$session_id" "$(pid_of "/usr/local/bin/dune acp fake")"
  check_scratch_close
  check_engine_install
}
