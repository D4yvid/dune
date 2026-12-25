#!/usr/bin/env bash
# Agent session checks for scripts/smoke-docker.sh, which sources this file after
# scripts/smoke-docker-launcher.sh and provides `in_dune`, `compose`, `pid_of` and
# a running `dune-smoke` stack whose owner password is `smoke-test-pw`.

agent_token=/tmp/smoke-client-token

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

# Starts a session on the fake engine and checks its answer and its processes.
check_agent_session() {
  local out sid holder agent nspid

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

  # `session.item` events can come before the reply, so read for a while.
  out=$( (printf '%s\n' "{\"kind\":\"session.start\",\"profile_id\":\"$profile_id\",\"project_id\":\"$project_id\",\"title\":null,\"prompt\":\"hi\"}"; sleep 4) \
    | agent_client)
  sid=$(reply_field "$out" session session.id)
  [ -n "$sid" ] || { echo "smoke failed: no session: $out" >&2; exit 1; }
  echo "session $sid"
  # The daemon puts its harness rule before the first prompt; the fake echoes it all.
  in_dune dune jq -e -s '[.[] | select(.type == "session.item" and .data.item.kind == "agent") | .data.item.text]
      | last | startswith("echo: ") and endswith("hi")' <<< "$out" >/dev/null \
    || { echo "smoke failed: no echo of the prompt: $out" >&2; exit 1; }
  in_dune dune jq -e -s 'any(.[]; .type == "session.item" and .data.item.kind == "tool"
      and .data.item.title == "Read README.md")' <<< "$out" >/dev/null \
    || { echo "smoke failed: no tool row: $out" >&2; exit 1; }
  echo "the agent answered the prompt"

  holder=$(pid_of "/usr/local/bin/dune hold --session $sid")
  agent=$(pid_of "/usr/local/bin/dune acp fake")
  [ -n "$holder" ] && [ -n "$agent" ] \
    || { echo "smoke failed: no holder ($holder) or agent ($agent)" >&2; exit 1; }
  # The holder runs outside the sandbox as the agent uid; its agent is the
  # sandbox's child.
  [ "$(in_dune dune stat -c %u "/proc/$holder")" = "$DUNE_UID" ] \
    || { echo "smoke failed: the holder does not run as the agent uid" >&2; exit 1; }
  nspid=$(in_dune dune cat "/proc/$agent/status" | grep '^NSpid:')
  echo "agent $nspid"
  [ "$(awk '{ print NF }' <<< "$nspid")" = 3 ] \
    || { echo "smoke failed: the agent has no PID namespace" >&2; exit 1; }
  # From the agent's root: its project is there, the data dir and the other
  # projects are not.
  in_dune -u dune-agent dune sh -c "test -d /proc/$agent/root/work/smoke-agents \
    && test ! -e /proc/$agent/root/work/core \
    && test ! -e /proc/$agent/root/var/lib/dune" \
    || { echo "smoke failed: the agent is not sandboxed to its project" >&2; exit 1; }
  echo "holder $holder runs as uid $DUNE_UID; agent $agent is sandboxed"
  session_id=$sid
}

# A restart of dune serve in the middle of a turn loses and repeats nothing.
check_agent_restart() {
  local serve out ticks_once='[.[] | select(.type == "result" and .data.reply.kind == "session.transcript") | .data.reply.items] | first
    | ([.[] | select(.kind == "agent") | .text] | join("")) as $text
    | (last.kind == "turn_end")
      and all(range(1; 7); . as $n | ([$text | match("tick \($n)"; "g")] | length) == 1)'
  local transcript="{\"kind\":\"session.transcript\",\"session_id\":\"$session_id\",\"from\":0,\"limit\":200}"

  echo "==> dune serve restarts in the middle of a turn"
  (printf '%s\n' "{\"kind\":\"session.prompt\",\"session_id\":\"$session_id\",\"text\":\"sleep 6\"}"; sleep 5) \
    | agent_client >/dev/null 2>&1 &
  sleep 2
  serve=$(pid_of "/usr/local/bin/dune serve")
  [ -n "$serve" ] || { echo "smoke failed: no dune serve process" >&2; exit 1; }
  in_dune dune kill -9 "$serve"
  wait || true
  wait_healthy "serve was not restarted"
  for _ in $(seq 1 40); do
    out=$(printf '%s\n' "$transcript" | agent_client 2>/dev/null || true)
    if in_dune dune jq -e -s "$ticks_once" <<< "$out" >/dev/null 2>&1; then
      echo "serve $serve was killed at tick 2; tick 1..6 appear once each, then the turn ends"
      return 0
    fi
    sleep 1
  done
  echo "smoke failed: the transcript after the restart is wrong: $out" >&2
  exit 1
}

check_agent_close() {
  local out agent

  echo "==> session.close ends the session and its processes"
  agent=$(pid_of "/usr/local/bin/dune acp fake")
  out=$(printf '%s\n' "{\"kind\":\"session.close\",\"session_id\":\"$session_id\"}" | agent_client)
  [ "$(reply_field "$out" session session.state)" = closed ] \
    || { echo "smoke failed: close: $out" >&2; exit 1; }
  for _ in $(seq 1 25); do
    in_dune dune test -e "/proc/$agent" || { echo "agent $agent is gone"; return 0; }
    sleep 0.4
  done
  echo "smoke failed: the agent $agent outlived its closed session" >&2
  exit 1
}

# The install command of docs/install/docker.md, with a small package: a
# sandbox finds what the agent user installs into its per-user profile.
check_engine_install() {
  local out

  echo "==> a package installed for the agent user is visible in a sandbox"
  in_dune dune sh -c 'install -d -o dune-agent -g dune-agent /nix/var/nix/profiles/per-user/dune-agent'
  in_dune -u dune-agent -e HOME=/home/dune-agent dune \
    nix profile add --profile /nix/var/nix/profiles/per-user/dune-agent/profile nixpkgs#hello
  out=$(sandbox /nix/var/nix/profiles/per-user/dune-agent/profile/bin/hello)
  echo "$out"
  [ "$out" = "Hello, world!" ] || { echo "smoke failed: hello in the sandbox: $out" >&2; exit 1; }
}

check_agents() {
  check_engine_install
  check_agent_session
  check_agent_restart
  check_agent_close
}
