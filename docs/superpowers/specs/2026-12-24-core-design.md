# dune: milestone 1, the core

Status: approved by the owner (2026-12-24)
Design: `docs/DESIGN.md` (the system design this spec details)
Plans (milestone 1 is 4 plans):
- plan 1, foundation: `docs/superpowers/plans/2026-12-24-foundation.md` (merged);
- plan 2, agent runtime: `docs/superpowers/plans/2026-12-25-agents.md` (launcher, holders, ACP client, Claude and Codex adapters, sessions, projects, debug client);
- plan 3, agent services: process registry, MCP and search tools, engine install via Nix, `/init`, quota, worktrees, Antigravity;
- plan 4, machines: `dune node`, PTY tasks, `run_task`, environment history, guard.

## 1. Scope

In: the daemon and its roles, holders, ACP client, Claude and Codex adapters, native ACP agents, SQLite store, the WebSocket API with generated TS types, authentication and device pairing, projects (create/import), agent sessions (start, prompt, steer, stop, resume, transcript), machine registry and per-project permissions, `run_task` with queues and remote execution, the environment history, the dune MCP server with the first tools, and a minimal debug client to exercise the API before the frontend exists.

Out (later milestones): teams/roles/channel/approvals workflow, logbook guard, codegraph, ingest, views, design tool.

## 2. Repository layout (dune itself)

```
Cargo.toml                 workspace
crates/
  dune-proto/              API types (serde), envelope, versioning, TS generation
  dune-core/               pure domain model and logic (no I/O)
  dune-store/              SQLite store: one writer thread, read-only readers, migrations gated by user_version (moe ADR 0040, 0044)
  dune-acp/                ACP client + holder protocol (from moe-acp)
  dune-adapters/           `dune acp claude|codex` (from moe-adapters)
  dune-machines/           registry, permissions, ssh, run_task runner and queues (moe ADR 0114/0116/0124)
  dune-mcp/                MCP server exposed to agents; role-gated tools
  dune-daemon/             the binary: roles (serve, hold, acp, task-run, mcp), event hub, API server, supervisor
web/                       SvelteKit frontend (separate track)
docs/                      dune's own ADRs, specs, plans, logbook (same layout as §11.1 of `docs/DESIGN.md`)
```

Copied moe code keeps attribution in file headers and a NOTICE entry, is translated to English where needed, and is renamed to dune.

## 3. Processes

- `dune serve`: the daemon. Owns the store, the event hub, the API listener, the MCP socket, the supervisor. Restartable at any time without stopping agents.
- `dune hold <session>`: detached (own process group), owns one agent process, journals ACP traffic with sequence numbers, replays from a sequence on attach over a Unix socket; idle TTL (while attached, the daemon itself stops an agent left idle for 30 minutes with nothing in flight, if it reported a resume token; one without a token is kept, since it could not resume); resumes the ACP session on next use (moe ADR 0003, 0032, 0033).
- `dune acp claude|codex`: adapters, run by a holder as the agent command.
- `dune task-run`: detached runner for `run_task` (local or remote over ssh), queues via flock slots.
- `dune mcp`: stdio MCP server spawned per agent session, connecting back to the daemon over the Unix socket with a per-session token.

### 3.1 Process registry

- Every process the daemon starts is written to a `processes` table when it starts: pid, process start time (pid + start time identify it across pid reuse), role (`serve`, `hold`, `agent`, `acp-adapter`, `mcp`, `task-run`, `index`, `ingest`, `relay`), Unix user, parent, and links to session, agent, project and task run when they apply. Exit time and exit status are written when it ends. The table is append-only history plus a live view.
- **Process trees**: agent processes spawn their own children (shells, builds, test runners). The daemon discovers them by walking the process tree under each registered root (the agent user from `docs/DESIGN.md`I §7 makes this unambiguous: everything run as `dune-agent` belongs to some holder), and attributes their usage to the root's session/agent/project.
- **On daemon restart** it re-adopts live holders and their trees from the table (checking pid + start time), so the registry survives restarts like the agents do.
- **Sampling**: CPU %, resident memory, disk read/write rates, open file count and uptime, per process and aggregated, using `sysinfo` or `/proc`. Sampled only while a client is subscribed (moe ADR 0027), at a configurable interval (default 2 s); otherwise only start/exit are recorded. A low-rate summary (e.g. per-minute averages per agent) is kept for history.
- Remote task runs report their remote process (host, remote pid, state) through the task runner; remote resource usage stays in the machine stats (§7.4), not in dune's own usage.

## 4. Data model (first cut)

- `projects` (id, name, path on server, created_at, settings JSON)
- `machines` (id, name, ssh target, kind: `node` | `ssh`, node version, created_at) — writable only through the owner-authenticated API, never through the MCP.
- `project_machines` (project, machine, access: tasks | shell | ask, is_default)
- `engine_profiles` (id, engine: claude | codex | acp-command, command, account/env reference, model)
- `sessions` (id, project nullable for quick agents, engine_profile, acp_session_id, holder socket, last_applied_seq, state, created_at)
- `transcript_chunks` (session, seq range, zstd frames; moe ADR 0035, 0045, 0060)
- `events` ring for API resume (in memory) plus durable domain records in tables
- `env_history` (id, ts, project, machine, actor, kind: command | deploy | build | failure | attempt, summary, detail ref, why) — append-only (no UPDATE/DELETE path in code; enforced by a trigger)
- `tasks_runs` (id, project, machine, task, args, state, queue, log path, summary, timestamps)
- `devices` (id, name, token hash, created_at, last_seen) and `owner` (password hash)
- `processes` (pid, start_time, role, unix_user, parent, session, agent, project, task_run, started_at, exited_at, exit_status) and `process_usage_minutely` (process or agent, minute, cpu avg, rss avg/max, io bytes)
- Every row that a future multi-instance design might need carries no tenant column: dune is single-user by decision.

## 5. API surface (first cut)

Commands (typed replies): `hello`; `auth.login`, `device.pair`, `device.revoke`; `project.create`, `project.import`, `project.list`; `machine.add|update|remove|list`, `project.machines.set`; `engine.profile.add|list`; `session.start`, `session.prompt`, `session.steer`, `session.stop`, `session.list`, `session.transcript(range)`; `permission.answer`; `task.run`, `task.cancel`, `task.list`; `env_history.query`.

Events: session lifecycle, ACP updates folded into transcript items (message chunks, tool calls with status, plans, permission requests), task progress/done, machine stats (CPU, memory, disk; sampled only while a client watches), env_history appended.

Resource usage (API only): `usage.subscribe {scope: total | project | agent | session | process, interval}` / `usage.unsubscribe` stream `usage.sample` events (CPU, memory, disk I/O per process plus the aggregate for the scope); `process.list {live | history}` returns the registry with trees; `usage.history {scope, range}` returns the per-minute summaries.

Streams (binary frames): task terminals (raw PTY bytes, live and replay from an offset), file upload chunks.

## 6. Authentication

Single owner. Password login creates a session; each device is paired and gets a revocable token. The daemon listens on a configurable address; the recommended deployment is behind TLS (reverse proxy or a private network such as Tailscale). CSRF/origin checks for the browser client (moe ADR 0101). Remote access equals remote code execution on the server (moe ADR 0049), so auth is mandatory even on a private network.

## 7. Clarifications from the builder check

**Decided by the owner: agent isolation is a separate Unix user plus adapter refusal (A + B).**

- Agents (holders and the agent processes they run) run as a dedicated Unix user (e.g. `dune-agent`) with no ssh keys, no access to the owner's ssh agent, and no read access to dune's data directory, database or ssh key. The daemon runs as the owner's user and is the only holder of dune's ssh key; the only way from an agent to another machine is through dune's tools (`run_task`, `remote_exec`), which check the project's permissions and write the environment history.
- Engine logins (Claude, Codex, others) live in that user's home (one config directory per account, §7.6). Project directories are shared with that user through a group with the right permissions.
- **Filesystem sandbox per agent** (owner decision, 2026-12-24): every agent process runs inside a mount + PID namespace sandbox (bubblewrap), as the agent user. Inside it the agent sees only: its project at `/work/<project>` (read-write; not the other projects), `/nix/store` read-only (core packages, languages and global tools), its engine's config dir (credentials) and nothing else of the home, a private `/tmp`, its own `/proc`. dune's data dir, database, ssh key and other projects do not exist inside the sandbox. Projectless agents get an empty scratch dir instead of a project.
- **Project-level packages through Nix**: each project has its own Nix package set (a flake or dev shell under the project, e.g. `.dune/packages.nix`); the agent edits it to add what it needs, the Nix daemon outside the sandbox builds it (the sandbox exposes only the daemon socket), and the result is active only in that project's environment. Nothing is installed globally.
- **In Docker** the sandbox needs namespace creation inside the container; the compose file grants the minimum this needs (a seccomp profile or capability, decided by testing). Network stays open in the sandbox for now (§26.1).
- On top of that, adapters refuse `ssh`/`scp`/`rsync` and heavy commands with a clear message pointing to `run_task` (§7.3), so agents get guidance instead of a confusing permission error.
- With this barrier, running Claude Code and Codex in bypass mode is acceptable (§7.2).

Calls made by the design author (marked *[call]*), open to the owner's correction:

1. **Environment history scope** *[call]*: everything that passes through dune (API commands, session lifecycle, `run_task` runs local and remote, machine operations, confirmations) plus agent tool calls of ACP kind `execute`/`edit`/`delete`/`move` taken from the ACP stream (ACP tool calls are standardized, so this is engine-agnostic once adapters emit ACP). Each entry carries project, machine, session and agent.
2. **Agent permission prompts** *[call]*: adapters run Claude Code and Codex in bypass mode (as moe does) behind dune's guard (§7.3); permission requests from native ACP agents are auto-allowed unless they match the guard, in which case they go to the owner as a permission item in the session transcript. In M2 these become approval cards in the thread.
3. **Guard and tamper-proofing** *[call]*:
   - `.dune/tasks.toml` (agent-editable) only declares commands. The **classification** of tasks as `deploy`/`migrate` and the confirmation policy live **server-side**, set by the owner per project. Any run on a machine at `ask` access requires confirmation regardless of what the repo says.
   - Adapters refuse heavy commands and direct `ssh`/`scp`/`rsync` with a fixed message pointing to `run_task` (moe ADR 0116 style: Claude PreToolUse hook, Codex approval decline, PATH shims for other agents).
   - In M1 confirmations appear as permission items in the session transcript and in the API as events.
   - `shell` access means the MCP tool `remote_exec {machine, command}` is available for that machine (logged to the environment history); `tasks` access offers only `run_task`.
   - **Deploys run remotely through `run_task`** (kind `deploy`), always with owner confirmation. This intentionally differs from moe ADR 0124, which forbids remote deploys.
4. **Remote machines**: two kinds, node machines (with `dune node`) and SSH targets (plain ssh), as decided by the owner (DESIGN.md §13). M1 includes `dune node` for Linux (x86-64 and aarch64) and macOS (aarch64), its install/upgrade flow, and the machine API. The node protocol is versioned like the holder protocol (§7.9). dune uses its **own ssh key**; the owner adds its public key to each machine. The owner's ssh agent is never used.
5. **Frontend track needs** *[call]*: `dune-proto` defines from M1 the types the v9 screens need (team members, channel messages and threads, mentions, inbox items, work items and their threads, agent-per-machine attribution), even though their behavior arrives in M2. `dune serve --fixtures` runs a fixture mode that serves scripted data and live events matching the v9 scenario, so the frontend can be built against the real protocol before M2. `task_runs` gains `session` and `agent` columns.
6. **Engine accounts** *[call]*: the owner logs in once per account on the server (in a terminal); an engine profile points at that account's config directory (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, or the agent's equivalent). dune runs no login flows in M1. Quota/usage-limit detection pauses the session and resumes after the reset (moe ADR 0034) and is in M1 for Claude and Codex.
7. **Native ACP target** *[call]*: Antigravity is the native-agent target for the done criteria. For agents without steering, "steer" passes when the message is queued and delivered at the end of the turn and the UI shows it as queued. For agents without `session/load`, resume starts a new session with a summary of recent history in its first prompt (moe ADR 0122).
8. **Working directories** *[call]*: `session.start` takes a mode, `project-root` or `worktree` (dune creates a git worktree and branch per session); `sessions` gains `workdir` and `branch`. `project.import` accepts a server path or a git clone URL. Quick agents run in a scratch directory per session under dune's data directory.
9. **Upgrades** *[call]*: "restartable at any time" includes upgrading the daemon binary. The holder protocol and the journal format are versioned from day one, and a daemon attaches to holders speaking the previous protocol version.

## 8. Done criteria for milestone 1

- Start a Claude, a Codex and a native ACP agent session in a project from the debug client; prompt, steer mid-turn, stop, resume after a daemon restart without losing the turn.
- Restart the daemon while an agent is mid-turn: the turn completes, the client resyncs.
- Register a machine, allow it for one project, run a declared task there from an agent through `run_task`; refused for a project that did not allow it; deploy-kind tasks require owner confirmation.
- Every command and remote run appears in the environment history; there is no code path that updates or deletes it.
- The process registry lists the daemon, every holder, agent and child process with correct attribution; it survives a daemon restart; `usage.subscribe` streams per-agent and total CPU/memory while subscribed and stops sampling when no client is subscribed.
- TS types generated from `dune-proto` compile in `web/`.
- Tests: unit and property tests for `dune-core` and `dune-proto` (wire compatibility fixtures, moe ADR 0063 item 6 style), integration tests for holder replay/resume, store migrations, machine permission checks; fuzz targets for the wire decoder.
