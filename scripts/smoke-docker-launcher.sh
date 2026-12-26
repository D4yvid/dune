#!/usr/bin/env bash
# Launcher checks for scripts/smoke-docker.sh, which sources this file and
# provides `in_dune`, `compose` and a running `dune-smoke` stack.

# "pid uid cmdline" for every process in the container.
procs() {
  in_dune dune sh -c 'for p in /proc/[0-9]*; do
    c=$(tr "\0" " " < "$p/cmdline" 2>/dev/null) || continue
    echo "${p#/proc/} $(stat -c %u "$p" 2>/dev/null) $c"
  done'
}

# The pid of the first process whose command line starts with $1. awk reads
# all its input: exiting early would fail the pipeline with SIGPIPE.
pid_of() {
  procs | awk -v prefix="$1" '{
    command = $0
    sub(/^[^ ]+ [^ ]+ /, "", command)
  }
  !found && index(command, prefix) == 1 { print $1; found = 1 }'
}

# Sends a request line as the dune user; prints the reply line.
launcher_request() {
  in_dune -u dune dune dune launcher-ping --request "$1" 2>/dev/null || true
}

expect_reply() {
  grep -q "$2" <<< "$1" || { echo "smoke failed: $3: $1" >&2; exit 1; }
  echo "$3: $1"
}

check_launcher_socket() {
  local modes out

  echo "==> the launcher socket is root:dune and only dune serve may use it"
  modes="$(in_dune dune stat -c '%U:%G %a' /run/dune /run/dune/launcher.sock | tr '\n' ' ')"
  echo "$modes"
  [ "$modes" = "root:dune 750 root:dune 660 " ] \
    || { echo "smoke failed: launcher socket modes are $modes" >&2; exit 1; }
  out=$(in_dune -u dune dune dune launcher-ping)
  [ "$out" = '{"ok":true,"path":"/work/.dune-smoke"}' ] \
    || { echo "smoke failed: launcher-ping as dune: $out" >&2; exit 1; }
  echo "dune: $out"
  out=$(in_dune -u dune-agent dune dune launcher-ping 2>&1 || true)
  expect_reply "$out" 'Permission denied' "dune-agent is refused"
  out=$(in_dune dune dune launcher-ping 2>/dev/null || true)
  expect_reply "$out" '"error":"forbidden"' "root fails the peer check"
}

check_launcher_spawn() {
  local sid=s_00000000000000a1 reply holder agent dir keys nspid

  echo "==> the launcher spawns a sandboxed holder as dune-agent"
  reply=$(launcher_request "{\"v\":1,\"op\":\"spawn_holder\",\"session\":\"$sid\",\"engine_argv\":[\"dune\",\"acp\",\"fake\"],\"engine_kind\":\"acp\",\"env\":{\"DUNE_HOLD_IDLE_TTL\":\"600\"}}")
  dir="/home/dune-agent/.local/state/dune/sessions/$sid"
  expect_reply "$reply" "\"socket\":\"$dir/hold.sock\"" "spawn"
  holder=$(pid_of "/usr/local/bin/dune hold --session $sid")
  agent=$(pid_of "/usr/local/bin/dune acp fake")
  [ -n "$holder" ] && [ -n "$agent" ] \
    || { echo "smoke failed: no holder ($holder) or agent ($agent)" >&2; exit 1; }
  [ "$(in_dune dune stat -c %u "/proc/$holder")" = "$DUNE_UID" ] \
    || { echo "smoke failed: the holder does not run as the agent uid" >&2; exit 1; }
  # NSpid lists the pid in each PID namespace: the holder runs outside any
  # sandbox; its agent is pid 2 in its own.
  nspid=$(in_dune dune cat "/proc/$holder/status" | grep '^NSpid:')
  echo "holder $nspid"
  [ "$(awk '{ print NF }' <<< "$nspid")" = 2 ] \
    || { echo "smoke failed: the holder runs in a PID namespace" >&2; exit 1; }
  nspid=$(in_dune dune cat "/proc/$agent/status" | grep '^NSpid:')
  echo "agent $nspid"
  [ "$(awk '{ print NF }' <<< "$nspid")" = 3 ] \
    || { echo "smoke failed: the agent has no PID namespace" >&2; exit 1; }
  # Root has no CAP_SYS_PTRACE here; the agent user owns the sandbox's
  # namespaces. From the agent's root, the session dir (hold.sock) and the
  # data dir do not exist.
  in_dune -u dune-agent dune sh -c "test -d /proc/$agent/root/work/scratch \
    && test ! -e /proc/$agent/root/var/lib/dune \
    && test ! -e /proc/$agent/root$dir \
    && test ! -e /proc/$agent/root/home/dune-agent/.local" \
    || { echo "smoke failed: the agent is not sandboxed or sees the session dir" >&2; exit 1; }
  echo "the agent cannot see $dir"
  echo "session dir: $(in_dune dune stat -c '%U:%G %a' "$dir"), socket: $(in_dune dune stat -c '%G %a' "$dir/hold.sock")"
  [ "$(in_dune dune stat -c '%U:%G %a' "$dir")" = "dune-agent:dune 2770" ] \
    || { echo "smoke failed: session dir owner or mode" >&2; exit 1; }
  echo "hold.log: $(in_dune dune stat -c '%U:%G %a' "$dir/hold.log")"
  [ "$(in_dune dune stat -c '%U:%G %a' "$dir/hold.log")" = "dune-agent:dune 640" ] \
    || { echo "smoke failed: hold.log owner or mode" >&2; exit 1; }
  in_dune -u dune dune test -r "$dir/hold.log" \
    || { echo "smoke failed: dune cannot read hold.log" >&2; exit 1; }
  keys=$(in_dune -u dune-agent dune sh -c "tr '\0' '\n' < /proc/$agent/environ | cut -d= -f1 | sort | tr '\n' ' '")
  echo "agent environment: $keys"
  # bwrap itself sets PWD to the --chdir dir; nothing else may get through.
  for key in $keys; do
    case "$key" in
      PATH | HOME | USER | LANG | TERM | PWD | DUNE_HOLD_IDLE_TTL | DUNE_HOLD_JOURNAL_CAP) ;;
      *) echo "smoke failed: $key reached the agent" >&2; exit 1 ;;
    esac
  done
  reply=$(launcher_request "{\"v\":1,\"op\":\"spawn_holder\",\"session\":\"$sid\",\"engine_argv\":[\"dune\",\"acp\",\"fake\"],\"engine_kind\":\"acp\"}")
  expect_reply "$reply" '"error":"conflict"' "a second holder for the session"

  echo "==> killing the holder takes its agent down with the PID namespace"
  in_dune dune kill -9 "$holder"
  for _ in $(seq 1 25); do
    in_dune dune test -e "/proc/$agent" || break
    sleep 0.2
  done
  if in_dune dune test -e "/proc/$agent"; then
    echo "smoke failed: the agent $agent outlived its holder" >&2
    exit 1
  fi
  echo "agent $agent is gone"
}

check_launcher_refusals() {
  local reply

  echo "==> the launcher refuses path tricks and missing engines"
  in_dune dune sh -c 'ln -sfn /etc /work/.dune-escape && mkdir -p /work/.dune-smoke/nested'
  for path in /work/.dune-escape /work/../etc /work/.dune-smoke/nested /work/missing; do
    reply=$(launcher_request "{\"v\":1,\"op\":\"import_project\",\"path\":\"$path\"}")
    expect_reply "$reply" '"error":"bad_request"' "import $path"
  done
  in_dune dune rm -f /work/.dune-escape
  reply=$(launcher_request '{"v":1,"op":"clone_project","name":"x","url":"--upload-pack=touch"}')
  expect_reply "$reply" '"error":"bad_request"' "an option-looking URL"
  reply=$(launcher_request '{"v":1,"op":"spawn_holder","session":"s_00000000000000a2","engine_argv":["/nix/store/nothing/bin/agent"],"engine_kind":"acp"}')
  expect_reply "$reply" 'is not installed' "a missing engine"
  reply=$(launcher_request '{"v":1,"op":"create_project","name":"smoke-created"}')
  expect_reply "$reply" '"path":"/work/smoke-created"' "create_project"
  in_dune -u dune-agent dune test -d /work/smoke-created/.git \
    || { echo "smoke failed: create_project made no git repo" >&2; exit 1; }

  echo "==> a clone runs git inside the agent sandbox and a failed one leaves no folder"
  reply=$(launcher_request '{"v":1,"op":"clone_project","name":"smoke-clone","url":"https://127.0.0.1:1/x.git"}')
  expect_reply "$reply" 'git clone failed: .*unable to access' "a clone of an unreachable remote"
  if in_dune dune test -e /work/smoke-clone; then
    echo "smoke failed: a failed clone left /work/smoke-clone" >&2
    exit 1
  fi

  echo "==> a real https clone works inside the agent sandbox (CA bundle, network)"
  reply=$(launcher_request '{"v":1,"op":"clone_project","name":"smoke-hello","url":"https://github.com/octocat/Hello-World.git"}')
  expect_reply "$reply" '"path":"/work/smoke-hello"' "a clone of octocat/Hello-World"
  in_dune -u dune-agent dune sh -c 'test -f /work/smoke-hello/README && git -C /work/smoke-hello rev-parse --verify HEAD' \
    || { echo "smoke failed: /work/smoke-hello holds no cloned repo" >&2; exit 1; }
}

check_launcher_restarts_serve() {
  local serve healthy=false

  echo "==> the launcher restarts dune serve when it dies"
  serve=$(pid_of "/usr/local/bin/dune serve")
  [ -n "$serve" ] || { echo "smoke failed: no dune serve process" >&2; exit 1; }
  in_dune dune kill -9 "$serve"
  for _ in $(seq 1 30); do
    if in_dune dune curl -fsS http://127.0.0.1:7420/v1/health >/dev/null 2>&1; then
      healthy=true
      break
    fi
    sleep 1
  done
  [ "$healthy" = true ] || { compose logs dune >&2; echo "smoke failed: serve was not restarted" >&2; exit 1; }
  echo "dune serve $serve was killed and restarted as $(pid_of "/usr/local/bin/dune serve")"
}

# The git the launcher runs: the first executable `git` on the launcher's own PATH, the way
# `start.rs` resolves `ctx.git`.
launcher_git() {
  local launcher

  launcher=$(pid_of "dune launcher --")
  [ -n "$launcher" ] || { echo "smoke failed: no dune launcher process" >&2; exit 1; }
  # Only shell builtins and coreutils' `tr`: the image has no sed or awk.
  # shellcheck disable=SC2016 # expanded by the container's sh
  in_dune dune sh -c 'set -f
    tr "\0" "\n" < "/proc/$1/environ" | {
      path=
      while IFS= read -r entry; do
        case "$entry" in PATH=*) path=${entry#PATH=} ;; esac
      done
      IFS=:
      for dir in $path; do
        if [ -n "$dir" ] && [ -f "$dir/git" ] && [ -x "$dir/git" ]; then
          echo "$dir/git"
          exit 0
        fi
      done
      exit 1
    }' sh "$launcher"
}

check_launcher_git() {
  local audited git found

  echo "==> the launcher's git is the one GIT_BASE_ARGS and the worktree guard were audited against"
  audited=$(sed -n 's/^pub const AUDITED_GIT_VERSION: &str = "\(.*\)";$/\1/p' crates/dune-launcher/src/gitargs.rs)
  [ -n "$audited" ] || { echo "smoke failed: no AUDITED_GIT_VERSION in gitargs.rs" >&2; exit 1; }
  git=$(launcher_git) || { echo "smoke failed: no git on the launcher's PATH" >&2; exit 1; }
  found=$(in_dune -w / dune env -i "$git" --version)
  if [ "$found" != "$audited" ]; then
    echo "smoke failed: the launcher runs $git, \"$found\", audited against \"$audited\"" >&2
    exit 1
  fi
  echo "$git: $found"
}

check_launcher() {
  check_launcher_git
  check_launcher_socket
  check_launcher_spawn
  check_launcher_refusals
  check_launcher_restarts_serve
}
