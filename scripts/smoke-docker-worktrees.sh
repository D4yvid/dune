#!/usr/bin/env bash
# Worktree session checks for scripts/smoke-docker.sh, which sources this file after
# scripts/smoke-docker-agents.sh and provides `in_dune`, `agent_client`, `reply_field`,
# `wait_transcript`, `close_session`, `pid_of`, `echoed`, `$profile_id` and `$project_id` (the
# project `smoke-agents`, made by the launcher with a first commit on main).

# A worktree session runs in its own worktree, and session.merge brings its commit into main,
# all through the launcher.
check_worktrees() {
  local out id tree merged subjects

  echo "==> a worktree session works in its own worktree and merges back through the launcher"
  out=$(printf '%s\n' "{\"kind\":\"session.start\",\"profile_id\":\"$profile_id\",\"project_id\":\"$project_id\",\"title\":null,\"prompt\":\"hi\",\"mode\":\"worktree\"}" \
    | agent_client)
  id=$(reply_field "$out" session session.id)
  [ -n "$id" ] || { echo "smoke failed: no worktree session: $out" >&2; exit 1; }
  [ "$(reply_field "$out" session session.branch)" = "dune/$id" ] \
    || { echo "smoke failed: the worktree session has no branch: $out" >&2; exit 1; }
  [ "$(reply_field "$out" session session.base)" = main ] \
    || { echo "smoke failed: the base is not main: $out" >&2; exit 1; }
  wait_transcript "$id" "$echoed" "the worktree session did not answer"

  tree=/work/.dune-worktrees/smoke-agents/$id
  printf '%s\n' "{\"kind\":\"session.prompt\",\"session_id\":\"$id\",\"text\":\"pwd\"}" | agent_client >/dev/null
  wait_transcript "$id" "any(.[]; .kind == \"agent\" and .text == \"cwd: $tree\")" \
    "the agent does not run in its worktree"
  echo "the agent of $id runs in $tree"

  in_dune -u dune-agent dune git -C "$tree" -c user.name=smoke -c user.email=smoke@localhost \
    commit --quiet --allow-empty -m smoke-work
  out=$(printf '%s\n' "{\"kind\":\"session.merge\",\"session_id\":\"$id\"}" | agent_client)
  merged=$(reply_field "$out" session.merged result.commit)
  [ -n "$merged" ] && [ "$merged" != null ] \
    || { echo "smoke failed: the merge made no commit: $out" >&2; exit 1; }
  subjects=$(in_dune -u dune-agent dune git -C /work/smoke-agents log main --format=%s)
  grep -qx smoke-work <<< "$subjects" \
    || { echo "smoke failed: main does not have the session's commit: $subjects" >&2; exit 1; }
  echo "session.merge brought smoke-work into main ($merged)"
  close_session "$id" "$(pid_of "/usr/local/bin/dune acp fake")"
}
