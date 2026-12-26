# Agent Services Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the agent runtime of plan 2 the services around it. This plan adds:
- the process registry and resource usage;
- the dune MCP server, with `search`, `find_files` and `read_range`;
- engine installation through Nix;
- project package sets and `/init`;
- quota sleep and wake;
- worktree sessions with merge back and sync;
- session delete;
- Antigravity as the native ACP agent, plus engine-swap handoff.

**Architecture:**
- The launcher stays the only root process, and every new privileged action is a new launcher op checked by pure policy functions:
  - worktree create, merge and remove;
  - session delete;
  - engine install;
  - project env build;
  - I/O sampling.
- With the launcher, every git command dune runs on a project, `git clone` included, runs as the agent user inside that project's bubblewrap sandbox, with hooks off. The direct spawner (`--unsandboxed-agents`, dev only) runs the same git logic unsandboxed, with the same hardening flags.
- `dune mcp` is a new role (crate `dune-mcp`). The engine starts it inside the sandbox as a stdio MCP server, so the file tools see exactly what the agent sees. Tools that need the daemon go over a token-checked Unix socket that the sandbox mounts read-only.
- The daemon gains:
  - a process registry (a 10 s `/proc` walk under each registered holder);
  - per-connection usage samplers;
  - a quota clock;
  - the commands that drive all of the above.

This is plan 3 of 4 for milestone 1. It follows plan 2 (`2026-12-25-agents.md`, merged). Plan 4, machines, adds:
- `dune node`, PTY tasks and `run_task`;
- the machine API and the environment history;
- the command guard.

Agent memory, named agents, work items, the merged view and presence are milestone 2. They are not here.

**Tech Stack:** what plan 2 uses, plus:
- `jiff` with the `tzdb-bundle-always` feature, to parse quota resets (the Nix image has no zoneinfo);
- `ignore`, `grep-regex` and `grep-searcher` (ripgrep's own libraries) for `search` and `find_files`;
- `git` ≥ 2.48 in the image, for `git worktree add --relative-paths`.

**Spec:** `docs/superpowers/specs/2026-12-24-core-design.md`: §3, §3.1, §4 (`processes`, `process_usage_minutely`), §5 (usage API), §7 (clarifications 2, 6, 7 and 8) and §8. Also:
- `docs/superpowers/specs/2026-12-25-agent-memory-design.md` §4: worktree per writing agent, merge back by dune, sync tool; per session in milestone 1.
- `docs/DESIGN.md`:
  - §7, the process registry;
  - §8: engine installation, quota and lean agents;
  - §24 (skills stay native);
  - §25 `/init`;
  - §25.3: `search`, `find_files` and `read_range`.

Mechanisms come from moe (https://github.com/ry-diffusion/moe, AGPL-3.0-only). Port its code with the attribution header (`// Adapted from moe (<path>), AGPL-3.0-only.`) and a `NOTICE` entry:
- `crates/moe-core/src/sleep.rs`: reset parsing, plan-limit tests and the wake plan;
- `crates/moe-adapters/src/claude.rs` `turn_error`;
- `crates/moe-adapters/src/codex.rs`: `codex_quota_error` and `quota_metadata`.

The moe ADRs these follow:
- 0027: sampling only while watched;
- 0034: quota sleep and resume after the reset;
- 0037: lean agents;
- 0122: the destination agent summarizes recent history.

## Global Constraints

- English only: code, identifiers, comments, docs, commit messages, file and folder names.
- License AGPL-3.0-only: `license = "AGPL-3.0-only"` in every crate, the new `dune-mcp` included. Code copied from moe keeps the attribution header and a `NOTICE` line.
- Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`, `ci:`, `perf:`, `build:`, optional scope, several separated by commas). `scripts/check-commits.sh` enforces it.
- GitFlow:
  - work on `feature/agent-services`, branched from `master`;
  - merge into `master` by pull request only, with the owner's permission;
  - never commit to `main` or `master`.
- Every source file ≤ 300 lines. Function cognitive complexity ≤ 15. New behavior goes into new files, named in each task. Files near the limit are split by the first task that would push them over, into the file named here *(plan call)*:

  | File (lines today) | Grown by Tasks | Split by | Extraction |
  |---|---|---|---|
  | `dune-daemon/src/agents/lifecycle.rs` (284) | 8, 11, 16, 18 | 8 | `agents/plan.rs` takes `Actor::plan` |
  | `dune-daemon/src/agents/direct.rs` (284) | 7, 8, 14, 17 | 7 | `agents/direct_impl.rs` takes `impl Spawner for DirectSpawner` (fields become `pub(super)`) |
  | `dune-daemon/src/agents/turn.rs` (269) | 12, 18 | 12 | `agents/turn_end.rs` takes `end_turn` and its helpers |
  | `dune-daemon/src/server/mod.rs` (242) | 11, 12, 16, 17 | 11 | `server/state.rs` takes `AppState` and `open_state`; `server/services.rs` starts the background services (MCP listener, quota clock, registry, usage hub) |
  | `dune-daemon/src/server/session/mod.rs` (266) | 17 | 17 | `session/frames.rs` takes `direct` and `error_event`; the usage handling is the new `session/usage.rs` |
  | `dune-daemon/src/cli.rs` (238) | 9, 11, 13 | 9 | `cli/serve.rs` takes `ServeArgs` and its conversion to `ServerConfig` |
  | `dune-adapters/src/serve.rs` (281) | 10, 18 | 10 | `serve.rs` becomes `serve/mod.rs`; `serve/session.rs` takes `new_session` and `start` |
  | `dune-adapters/src/fake.rs` (256) | 8, 10, 16, 18 | 8 | `fake/dispatch.rs` takes the prompt dispatch out of `Backend::prompt`; each new prompt word is one arm there |
  | `dune-launcher/src/holder.rs` (247) | 6, 11, 14 | 6 | `holder.rs` becomes `holder/mod.rs`; `holder/spec.rs` takes `holder_spec` |

- **Every commit compiles and passes `scripts/verify.sh`.** A task that changes a shared type (a new enum variant, a new struct field, a new trait method) updates every user in every crate in the same commit, and its Files list names them. New struct fields that callers need not set get a default; new commands get a stub until the task that implements them.
- Every new module is declared in its parent (`lib.rs`, `mod.rs`), and the task's Files list names that parent.
- Every new `Spawner` method has a default body that returns `Err(SpawnError::NotAvailable(..))`, so test doubles and the other spawner keep compiling.
- New daemon settings go into `ServerConfig::services: ServiceConfig`, a struct with a `Default` (created in Task 11). Later tasks add fields to `ServiceConfig` only, so no `ServerConfig { … }` literal changes after Task 11.
- **Floats** are `f64` on the wire and in the store, never `f32`. Integer-to-float conversions avoid `as`: `f64::from(u32::try_from(x).unwrap_or(u32::MAX))`.
- No `unwrap()`/`expect()` outside tests. Lock with `lock().unwrap_or_else(PoisonError::into_inner)`.
- No `as` casts (use `From`/`TryFrom`; moe's `i as i8` becomes `i8::try_from`). `unsafe` is forbidden: use `rustix` and the `setpriv`/`bwrap` binaries.
- Readability: a blank line before `return`, before and after `if` blocks, and after multi-line `let` statements.
- **The dune binary path** is injectable everywhere it is used: serve takes `--dune-bin` (env `DUNE_BIN`, default `current_exe()`), like `dune launcher` already does, and the launcher passes its own `dune_bin` to serve as `DUNE_BIN`. In-process tests pass `env!("CARGO_BIN_EXE_dune")`, never the test binary.
- **The agent user is configured, never hard-coded.** Every agent path (`/nix/var/nix/profiles/per-user/<agent>/profile`, `/home/<agent>`) is derived from the configured agent user: in the launcher from `Context::agent`, in the daemon from `ServiceConfig::agent_user` (serve's `--agent-user`, env `DUNE_AGENT_USER`, default `dune-agent`, passed by the launcher to serve). `dune-agent` below is that default.
- TDD: every behavior starts with a failing test. The report shows the RED run.
- Wire: additive only.
  - Add new commands, replies, events and fields; never rename.
  - Unknown kinds decode to `Unknown`; unknown commands get `unknown_command`.
  - Envelope `v = 1`, `PROTOCOL_MIN = 1`, `PROTOCOL_MAX = 1`.
  - A new optional field on an existing command is `#[serde(default)]` and `#[ts(optional)]`, so existing clients still compile and decode.
  - A new field on an existing server type is `#[serde(default)]`.
- TypeScript types are regenerated into `web/src/lib/proto/` and committed. Golden fixtures under `crates/dune-proto/tests/golden/v1/` cover every new message. Never touch `web/` except the generated types.
- The launcher protocol stays JSON lines with `"v":1`, unknown fields ignored, and a newer `v` refused. Holder protocol unchanged.
- Plan 2 conventions, unchanged:
  - the launcher is the only root process;
  - agents run as `dune-agent` in bwrap, and the holder runs outside bwrap;
  - every launcher request field is validated by pure policy functions;
  - one tokio task per session;
  - never hold a lock across an `.await` or a blocking wait, and never run a callback under a lock;
  - every buffer, channel and output is bounded.
- **Git on projects:** with the launcher, every git command dune runs on a project repo runs as the agent user inside that project's sandbox (`bwrap`), never as root and never unsandboxed. This covers `init`, the first commit, `clone`, `worktree`, `merge-tree`, `commit-tree`, `update-ref`, `merge`, `branch` and `status`. Every command gets `GIT_BASE_ARGS`: `-c core.hooksPath=/dev/null -c core.fsmonitor=false -c user.name=dune -c user.email=dune@localhost`.
  - The direct spawner runs the same git logic (the shared `GitRun` code) unsandboxed, as the daemon user. That is acceptable only because the direct spawner is dev-only (`--unsandboxed-agents`, which already runs agents unsandboxed); its git still gets `GIT_BASE_ARGS` *(controller ruling)*.
- **Engine installs** go only through the launcher, only for catalog ids, into the agent's per-user profile `/nix/var/nix/profiles/per-user/<agent>/profile`. The command is the one the plan 2 smoke proved, with the pinned nixpkgs: `nix profile add --impure --profile <profile> <nixpkgs pin>#<attr>`, run as the agent with `HOME=/home/<agent>` and `NIXPKGS_ALLOW_UNFREE=1` (`--impure` lets that variable reach the flake). The launcher first creates the profile folder `/nix/var/nix/profiles/per-user/<agent>` (owner the agent).
- **Pinned nixpkgs** *(controller ruling)*: dune records one nixpkgs revision in its config and passes it to every Nix command it runs. The launcher's `--nixpkgs` (env `DUNE_NIXPKGS`) and serve's `ServiceConfig::nixpkgs` default to `DEFAULT_NIXPKGS = "github:NixOS/nixpkgs/<40-hex revision>"` in `dune_launcher::engines`. The implementer sets the revision to the commit of the nixpkgs channel the image ships, and records it in the report. A pure `check_nixpkgs(ref)` accepts only `^github:NixOS/nixpkgs/[0-9a-f]{40}$`. No Nix command uses the bare `nixpkgs` registry entry or an unpinned `getFlake`.
- **MCP tokens:**
  - 32 random bytes, hex, new for every agent connection;
  - only the SHA-256 hex is stored;
  - never logged, never on a command line, never in the process table.
- Usage samples are direct events for the subscribing connection. They never go through the hub ring and are never replayed.
- Each new launcher `Context` field is added to the test context builders (`crates/dune-launcher/tests/*`, `crates/dune-daemon/tests/launcher_support/mod.rs`) in the task that adds it.
- Single-user: no tenant columns. Targets: Linux x86-64 and aarch64.
- `scripts/verify.sh` passes before every commit. Commit only your own paths (`git commit -- <paths>`); the frontend track commits in its own worktree.
- Never write the devbox host name into committed files. The Docker smoke runs against `DOCKER_HOST=ssh://<devbox>` as the `dune-smoke` compose project only.

## Review Focus

1. **The agent controls the repo dune runs git in.** An agent sets `core.hooksPath`, `core.fsmonitor` or a `post-merge` hook in `.git/config`, then the owner merges its worktree. Expected: nothing runs outside the project sandbox, and the hook does not run at all. Tests in Tasks 5 and 6: `git_runs_with_hooks_off` and the argv goldens.
2. **Merging into a base the owner is editing.** The base branch is checked out in the project folder, which has uncommitted edits, or it is checked out in another session's worktree. Expected: `session.merge` answers `conflict` with a readable reason, and no ref, file or index changes. Conflicting changes are listed, and nothing changes either (Task 6).
3. **Quota misfires.** Expected:
   - An `Overloaded`/529, a bare 429 without a rejected limit, or a "prompt is too long" error never puts an account to sleep.
   - A sleep survives a daemon restart and still wakes on time.
   - A prompt sent while asleep is queued and sent at wake, never lost.

   Task 12.
4. **What an agent passes to the MCP tools.** `read_range` of `../x`, of `/etc/passwd`, or through a symlink out of the work dir is refused. So is a binary file. A 100 MiB file, a 1 MiB line or 10⁶ matches still give a bounded answer that says what it left out (Task 9).
5. **Delete races.**
   - Expected: `session.delete` on a working session stops the agent first.
   - Expected: a prompt or a re-attach that arrives during the delete is refused and never revives the session.
   - Expected: no holder, scratch dir, worktree or row is left behind (Task 7).

---

### Task 1: Wire types for worktrees, delete, engines, processes and usage

**Files:**
- Create: `crates/dune-proto/src/model/engine.rs`, `crates/dune-proto/src/model/process.rs`
- Modify: `crates/dune-proto/src/model/{mod.rs,session.rs}`, `command.rs`, `reply.rs`, `event.rs` (move the lenient decode helpers to `event/decode.rs` to stay ≤ 300 lines), `crates/dune-proto/tests/{export_ts.rs,golden.rs,lenient_session.rs,prop.rs}`, `web/src/lib/proto/*` (generated)
- Modify in the daemon, so the commit compiles:
  - `crates/dune-daemon/src/agents/profiles.rs`: `engine_name` maps `Antigravity` to `"antigravity"`; creating an `antigravity` profile answers `bad_request` `antigravity profiles arrive later` until Task 18;
  - `crates/dune-daemon/src/agents/report.rs`: `state_name`, `wire` and `parse_state` know `sleeping`; the `Session` it builds sets the new fields (`mode` from the row once Task 2 lands, `ProjectRoot` and `None`s until then);
  - `crates/dune-daemon/src/server/commands.rs`: `execute` answers every new command with `not_available` (the existing `NOT_YET` message) until the task that implements it replaces the arm.
- Create goldens `crates/dune-proto/tests/golden/v1/`:
  - commands: `command-session-start-worktree.json`, `command-session-delete.json`, `command-session-merge.json`, `command-session-switch-profile.json`, `command-project-init.json`, `command-project-env-build.json`, `command-engine-available.json`, `command-engine-install.json`, `command-engine-update.json`, `command-engine-remove.json`, `command-process-list.json`, `command-usage-subscribe.json`, `command-usage-unsubscribe.json`, `command-usage-history.json`;
  - replies: `result-session-merged.json`, `result-project-env.json`, `result-engine-available.json`, `result-engine.json`, `result-process-list.json`, `result-usage-subscribed.json`, `result-usage-history.json`;
  - events: `event-session-deleted.json`, `event-engine-updated.json`, `event-engine-progress.json`, `event-usage-sample.json`.
  
  Existing goldens that carry a `Session` gain the new fields.

**Interfaces:**
- Produces. All types derive `Serialize, Deserialize, TS, Debug, Clone, PartialEq` (`Eq` where no float). Every enum has the ts-skipped `#[serde(other)] Unknown` sentinel.
  - `model::session`:
    - `EngineKind` gains `Antigravity` (`"antigravity"`).
    - `WorkMode`, kebab-case: `ProjectRoot` (`"project-root"`, the `Default`) and `Worktree`.
    - `SessionState` gains `Sleeping` (`"sleeping"`).
    - `Session` gains, each `#[serde(default)]`: `mode: WorkMode`, `workdir: Option<String>`, `branch: Option<String>`, `base: Option<String>`, `sleep_until: Option<u64>` (unix ms).
    - `MergeResult { commit: Option<String>, conflicts: Vec<String>, uncommitted: u32 }`.
  - `model::engine`:
    - `EngineState`, snake_case: `Absent`, `Installing`, `Removing`, `Installed`, `Failed`, `Manual` (no Nix: detected only).
    - `EngineInfo { engine: EngineKind, name: String, package: Option<String> /* the nixpkgs attribute */, state: EngineState, version: Option<String>, message: Option<String> }`.
  - `model::process`:
    - `ProcessRole`, kebab-case: `Serve`, `Hold`, `Agent`, `AcpAdapter`, `Mcp`, `TaskRun`, `Index`, `Ingest`, `Relay`, `Child`.
    - `ProcessView`, snake_case: `Live`, `History`.
    - `ProcessInfo { pid: u32, start_time: u64, role: ProcessRole, unix_user: String, parent: Option<u32>, session_id: Option<String>, project_id: Option<String>, command: String, started_at: u64, exited_at: Option<u64>, exit_status: Option<i32>, children: Vec<ProcessInfo> }`.
    - `UsageScope`, snake_case: `Total`, `Project`, `Agent`, `Session`, `Process`.
    - `UsageNumbers { cpu_percent: f64, rss_bytes: u64, read_bytes_per_sec: Option<u64>, write_bytes_per_sec: Option<u64>, open_files: Option<u32> }`.
    - `ProcessUsage { pid: u32, role: ProcessRole, session_id: Option<String>, uptime_secs: u64, usage: UsageNumbers }`.
    - `UsagePoint { minute: u64, cpu_avg: f64, rss_avg: u64, rss_max: u64, read_bytes: Option<u64>, write_bytes: Option<u64> }`.
  - `Command` additions:
    - `session.start` gains `mode: Option<WorkMode>` and `base: Option<String>`;
    - `session.delete {session_id}`;
    - `session.merge {session_id}`;
    - `session.switch_profile {session_id, profile_id}`;
    - `project.create` and `project.import` gain `init_profile_id: Option<String>`;
    - `project.init {project_id, profile_id}`;
    - `project.env.build {project_id}`;
    - `engine.available`;
    - `engine.install {engine: EngineKind}`, `engine.update {engine}`, `engine.remove {engine}`;
    - `process.list {view: ProcessView}`;
    - `usage.subscribe {scope: UsageScope, id: Option<String>, interval_ms: Option<u32>}`;
    - `usage.unsubscribe {subscription_id}`;
    - `usage.history {scope, id: Option<String>, from: u64, to: u64}`.
  - `Reply` additions:
    - `session.merged {result: MergeResult}`;
    - `project.env {path: String}`;
    - `engine.available {engines: Vec<EngineInfo>}`;
    - `engine {engine: EngineInfo}`;
    - `process.list {processes: Vec<ProcessInfo>}`;
    - `usage.subscribed {subscription_id: String}`;
    - `usage.history {points: Vec<UsagePoint>}`.
  - `Event` additions:
    - `session.deleted {session_id}`;
    - `engine.updated` (payload `EngineInfo`);
    - `engine.progress {engine: EngineKind, line: String, skipped: u32}` (`skipped`: lines dropped since the previous progress event);
    - `usage.sample {subscription_id: String, at: u64, total: UsageNumbers, processes: Vec<ProcessUsage>}`.

    Each one goes through the lenient decoder.

- [ ] **Step 1: Write the failing tests.**
  - Round-trip every new golden through `decode_server`/`decode_client` and `try_encode_envelope`. `golden.rs` also checks that every new command, reply and event kind has a golden.
  - In `lenient_session.rs`:
    - `"state":"sleeping"` decodes to `SessionState::Sleeping`;
    - `"mode":"hologram"` decodes to `WorkMode::Unknown`;
    - a `Session` JSON without the new fields (an older daemon) decodes with `mode == WorkMode::ProjectRoot` and `None`s;
    - `"role":"daemon-x"` decodes to `ProcessRole::Unknown`;
    - a `usage.sample` with an extra field `"gpu":1` decodes.
  - `prop.rs`: `Session` round-trips with any `WorkMode` and `SessionState` (no floats involved).

  Run: `cargo nextest run -p dune-proto`. Expected: FAIL (types missing).
- [ ] **Step 2: Implement the types.** Add the exports to `export_ts.rs`.
- [ ] **Step 3: Regenerate and check the bindings.** Run: `cargo nextest run -p dune-proto && scripts/check-ts-golden.sh`. Expected: PASS. Commit the regenerated `web/src/lib/proto/`.
- [ ] **Step 4: Commit.** Message: `feat(proto): worktrees, delete, engines, processes and usage`.

### Task 2: Store schema v4

**Files:**
- Create: `crates/dune-store/migrations/0004_agent_services.sql`, `crates/dune-store/src/{sleeps.rs,processes.rs,usage.rs,sessions_more.rs}`
- Modify: `crates/dune-store/src/{lib.rs,migrate.rs,sessions.rs}`
- Modify, so the commit compiles (every `SessionRow { … }` literal sets the new fields: `mode: "project-root".into()`, `None`s, `cut: false`):
  - `crates/dune-daemon/src/agents/{seed.rs,projects/tests.rs,reattach/tests.rs,persist/tests.rs}`;
  - `crates/dune-store/tests/{chunk_slices.rs,chunks.rs,agents.rs}`.
- Test: `crates/dune-store/tests/{services.rs,processes.rs}`, `crates/dune-store/tests/migrate.rs`

**Interfaces:**
- Produces:
  - `SCHEMA_VERSION = 4`. The migration from v3 backs up to `.bak-v3`, as before. (Task 15 adds v5, `init_runs`.)
  - SQL:
    ```sql
    ALTER TABLE sessions ADD COLUMN mode TEXT NOT NULL DEFAULT 'project-root';
    ALTER TABLE sessions ADD COLUMN workdir TEXT;
    ALTER TABLE sessions ADD COLUMN branch TEXT;
    ALTER TABLE sessions ADD COLUMN base_branch TEXT;
    ALTER TABLE sessions ADD COLUMN mcp_token_hash TEXT;
    ALTER TABLE sessions ADD COLUMN cut INTEGER NOT NULL DEFAULT 0;
    CREATE UNIQUE INDEX sessions_by_token ON sessions(mcp_token_hash) WHERE mcp_token_hash IS NOT NULL;
    CREATE TABLE engine_sleeps (engine TEXT NOT NULL, account TEXT NOT NULL, until INTEGER NOT NULL,
        reason TEXT NOT NULL, started_at INTEGER NOT NULL, PRIMARY KEY (engine, account));
    CREATE TABLE processes (id INTEGER PRIMARY KEY, pid INTEGER NOT NULL, start_time INTEGER NOT NULL,
        role TEXT NOT NULL, unix_user TEXT NOT NULL, parent_pid INTEGER, session_id TEXT, agent TEXT,
        project_id TEXT, task_run TEXT, command TEXT NOT NULL, started_at INTEGER NOT NULL,
        exited_at INTEGER, exit_status INTEGER, UNIQUE (pid, start_time));
    CREATE INDEX processes_live ON processes(exited_at) WHERE exited_at IS NULL;
    CREATE TABLE process_usage_minutely (scope TEXT NOT NULL, minute INTEGER NOT NULL,
        cpu_avg REAL NOT NULL, rss_avg INTEGER NOT NULL, rss_max INTEGER NOT NULL,
        read_bytes INTEGER, write_bytes INTEGER, PRIMARY KEY (scope, minute));
    ```
    `processes.session_id` has no foreign key *(plan call: history outlives deleted sessions)*. `agent` and `task_run` stay NULL until milestone 2 and plan 4.
  - `SessionRow` gains `mode: String`, `workdir: Option<String>`, `branch: Option<String>`, `base_branch: Option<String>`, `mcp_token_hash: Option<String>`, `cut: bool`. `insert_session` writes them.
  - `sessions_more.rs`, re-exported from `sessions`:
    - `set_workdir(tx, id, workdir: &str, now)`;
    - `set_mcp_token(tx, id, hash: Option<&str>)`;
    - `set_cut(tx, id, cut: bool)`;
    - `set_profile(tx, id, profile_id, now)`, which also clears `acp_session_id` and `resume_token`;
    - `delete_session(tx, id) -> Result<(), StoreError>`: removes its `session_chunks` and the row; a missing row is `StoreError::NotFound`;
    - `find_by_token(reader, hash) -> Result<Option<SessionRow>, StoreError>`.
  - `sleeps.rs`:
    - `SleepRow { engine: String, account: String, until: u64, reason: String, started_at: u64 }`;
    - `put_sleep(tx, &SleepRow)` (upsert);
    - `clear_sleep(tx, engine, account)`;
    - `list_sleeps(reader) -> Vec<SleepRow>`.
  - `processes.rs`:
    - `ProcessRow { pid: u32, start_time: u64, role: String, unix_user: String, parent_pid: Option<u32>, session_id: Option<String>, project_id: Option<String>, command: String, started_at: u64, exited_at: Option<u64>, exit_status: Option<i32> }`;
    - `record_process(tx, &ProcessRow) -> Result<bool, StoreError>`: `false` when `(pid, start_time)` is already recorded;
    - `mark_exited(tx, pid, start_time, at, status: Option<i32>)`;
    - `list_live(reader)`;
    - `list_history(reader, limit: u32)`, newest `started_at` first.
  - `usage.rs`:
    - `UsageRow { scope: String, minute: u64, cpu_avg: f64, rss_avg: u64, rss_max: u64, read_bytes: Option<u64>, write_bytes: Option<u64> }`;
    - `put_usage(tx, &UsageRow)` (replace);
    - `usage_range(reader, scope, from, to) -> Vec<UsageRow>`, ordered by minute;
    - `prune_usage(tx, before: u64) -> Result<usize, StoreError>`.

- [ ] **Step 1: Write the failing tests.**
  - `a_v3_database_migrates_to_v4_and_keeps_its_sessions`: existing rows get `mode = 'project-root'` and `cut = false`; `.bak-v3` exists.
  - `delete_session_removes_its_slices_and_row` and `deleting_a_missing_session_is_not_found`.
  - `find_by_token_returns_the_session_with_that_hash`, plus `two_sessions_cannot_share_a_token_hash` (`Conflict`).
  - `set_profile_clears_the_resume_token_and_acp_id`.
  - `a_sleep_is_upserted_listed_and_cleared`.
  - `a_process_is_recorded_once_per_pid_and_start_time`, `mark_exited_moves_it_out_of_the_live_list`, `history_is_newest_first_and_limited`.
  - `usage_rows_replace_by_scope_and_minute`, `usage_range_is_inclusive_and_ordered`, `prune_removes_rows_before_the_cutoff`.

  Run: `cargo nextest run -p dune-store`. Expected: FAIL.
- [ ] **Step 2: Implement it.** Keep `sessions.rs` ≤ 300 lines; the new writers live in `sessions_more.rs`.
- [ ] **Step 3: Run the tests.** Run: `cargo nextest run -p dune-store`. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(store): worktrees, sleeps, processes and usage history`.

### Task 3: Quota rules (`dune-core`)

**Files:**
- Create: `crates/dune-core/src/quota/{mod.rs,reset.rs}`
- Modify: `crates/dune-core/{Cargo.toml (jiff with tzdb-bundle-always),src/lib.rs}`, `NOTICE`
- Test: `crates/dune-core/tests/quota.rs`

**Interfaces:**
- Produces: `dune_core::quota`, a port of `moe-core/src/sleep.rs` without moe's lease, role and migrate parts.
  - `pub const WAKE_GRACE_SECS: i64 = 60;`, `pub const FALLBACK_SLEEP_SECS: i64 = 1800;`, `pub const CONTINUE_PROMPT: &str = "continue";`.
  - `parse_reset(text: &str, now: i64, local: Option<&str>) -> Option<i64>` (unix seconds; moe's grammar):
    - `resets 1pm (America/Sao_Paulo)`;
    - `resets Dec 3, 9am (Europe/London)`;
    - a time with no date is the next one after `now`;
    - Codex's `try again at <time>`.
  - `choose_until(exact: Option<i64>, parsed: Option<i64>, now: i64) -> i64`: the parsed text first, then `exact`, else `now + FALLBACK_SLEEP_SECS`. Only values `> now` count.
  - `is_plan_limit(text) -> bool`, `is_context_limit(text) -> bool`, `is_codex_plan_limit(text) -> bool`, as in moe.
  - `turn_sleep(result: &serde_json::Value, limits: Option<&serde_json::Value>, now: i64) -> Option<i64>`. It reads the prompt response of a finished turn:
    - With `_meta.dune.turnError {source: "codex", message, code}` (Codex): always `None`. Codex quota failures always arrive as `quotaError` (Task 4), so a Codex turn error never sleeps, whatever its message says *(controller ruling: Codex gets Codex's rules, not Claude's)*.
    - With `_meta.dune.turnError {message, status}` and `source` `"claude"` or absent (Claude, and test agents): `None` when `is_context_limit(message)`. A sleep happens when `is_plan_limit(message)`, or when `status == 429` and `limits.status == "rejected"`. `exact` is `limits.resetsAt` when `limits.status == "rejected"`; the result is `choose_until(exact, parse_reset(message, now, None), now)`.
    - With `_meta.dune.quotaError {message, reportedAt}` (Codex): always a sleep. `exact` is the latest `resetsAt` of a `limits` window (`primary`/`secondary`) with `usedPercent >= 100`. The result is `exact`, else `parse_reset(message, min(reportedAt, now), None)`, else `reportedAt + FALLBACK_SLEEP_SECS`.
    - Anything else: `None`.

    The rules come from the meta, not from the profile's engine *(plan call: any adapter can report these, and test agents can too)*.
  - `Wake` (`Queued`, `Continue`, `Idle`) and `wake_action(queued: usize, cut: bool) -> Wake`: queued prompts first, then a cut turn continues, else idle.

- [ ] **Step 1: Port moe's sleep tests first**, renamed to plain English:
  - `an_hour_with_a_timezone_is_parsed`;
  - `an_hour_without_a_timezone_uses_utc`;
  - `minutes_and_another_zone_are_parsed`;
  - `a_past_time_rolls_over_to_the_next_day`;
  - `an_explicit_date_rolls_over_the_year`;
  - `twenty_four_hour_times_and_garbage`;
  - `a_codex_local_time_and_the_reset_minute`;
  - `text_beats_exact_beats_the_fallback`;
  - `only_plan_limits_sleep`;
  - `a_prompt_too_long_is_a_context_limit_not_a_plan_limit`.

  Then add:
  - `a_claude_turn_error_with_a_plan_limit_sleeps_until_the_named_reset`;
  - `a_claude_429_sleeps_only_when_the_last_limit_was_rejected` (with `{"status":"allowed"}` → `None`);
  - `an_overloaded_529_never_sleeps`;
  - `a_codex_quota_error_uses_the_exhausted_window_reset`;
  - `a_replayed_codex_error_resolves_against_its_report_time`;
  - `a_result_without_dune_meta_never_sleeps`;
  - `a_codex_turn_error_never_sleeps_even_with_a_plan_limit_message` (`turnError {"source":"codex","message":"You've hit your usage limit","code":"x"}` → `None`);
  - `wake_sends_the_queue_then_continues_a_cut_turn`.

  Run: `cargo nextest run -p dune-core --test quota`. Expected: FAIL.
- [ ] **Step 2: Implement it.** Split the parser (`reset.rs`) from the decisions (`mod.rs`). Every moe `as` becomes `TryFrom`.
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(core): quota reset parsing and sleep decisions`.

### Task 4: Turn error and quota meta from the adapters

**Files:**
- Create: `crates/dune-adapters/src/codex/quota.rs`
- Modify: `crates/dune-adapters/src/claude/translate_result.rs`, `crates/dune-adapters/src/codex/{turn.rs,backend.rs,translate.rs}`, `NOTICE`
- Test: `crates/dune-adapters/tests/claude/main.rs` (new fixture `tests/fixtures/claude/plan-limit.jsonl`), `crates/dune-adapters/tests/codex/main.rs` (new fixtures `tests/fixtures/codex/quota-*.jsonl`)

**Interfaces:**
- Produces the carry-over from plan 2: restore `_meta.dune.turnError`, which was dropped in the Claude port.
  - Claude: a `result` with `is_error: true` whose stop reason is `end_turn` gets `_meta.dune.turnError = {"source": "claude", "message": <result text>, "status": <api_error_status or null>, "noStopReason": <stop_reason is null and the result text is blank>}` in its prompt response. Build the response with the meta before `turn.record`. The existing `error` update stays. A cancelled turn has no `turnError`.
  - Codex (`codex/quota.rs`, ported):
    - `codex_quota_error(error: &Value) -> Option<String>`;
    - `quota_metadata(message: String, reported_at: Option<i64>) -> Value` gives `{"message","reportedAt"}`.

    Codex rules:
    - a failed `turn/completed` with a quota error answers `{"stopReason":"end_turn","_meta":{"dune":{"quotaError":…}}}`;
    - an `error` notification with `usageLimitExceeded` is held until the turn completes;
    - a `turn/start` refused with `usageLimitExceeded` answers the prompt with `quotaError`, not an RPC error;
    - a failed non-quota turn gets `_meta.dune.turnError {"source":"codex","message","code"}`.

- [ ] **Step 1: Write the failing tests.**
  - `a_failed_claude_result_carries_the_turn_error`: plan-limit fixture with `api_error_status: 429` → `turnError.source == "claude"`, `turnError.status == 429`, the message contains `resets`.
  - `a_cancelled_claude_turn_has_no_turn_error`.
  - Port moe's:
    - `a_codex_quota_rejection_at_turn_start_is_replayable`;
    - `a_codex_quota_notification_is_reported_on_the_failed_turn`;
    - `a_failed_codex_turn_without_quota_carries_the_turn_error` (with `source: "codex"`);
    - `a_rate_limited_codex_error_is_not_a_quota_error` (`rateLimitExceeded` → `None`).

  Run: `cargo nextest run -p dune-adapters --test claude --test codex`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(adapters): report turn errors and quota errors on the turn result`.

### Task 5: Sandboxed git in the launcher (clone under bwrap)

**Files:**
- Create: `crates/dune-launcher/src/sandboxed.rs`, `crates/dune-launcher/tests/support/fake-bwrap.sh`
- Modify: `crates/dune-launcher/src/{sandbox.rs,projects.rs,lib.rs}`
- Test: `crates/dune-launcher/tests/{sandbox.rs,projects.rs}`

**Interfaces:**
- Produces the carry-over from plan 2: `git clone` no longer runs unsandboxed.
  - `sandbox::WorkDir` gains `Repo { source: PathBuf, name: String, worktrees: Option<PathBuf> }`. It binds `source` at `/work/<name>` and, when set, `worktrees` at `/work/.dune-worktrees/<name>`, read-write. The chdir is `/work/<name>`. It is for launcher git commands, never for agents.
  - `sandboxed::sandboxed_command(ctx: &Context, spec: &SandboxSpec, argv: &[OsString]) -> Vec<OsString>` returns `agent_command(ctx, [bwrap, sandbox_argv(spec)…, "--", argv…])`.
  - `sandboxed::run_sandboxed(ctx, spec, argv, limit: Duration) -> Result<Output, Failure>`, where `Output { stdout: String, stderr_tail: String, status: i32 }`:
    - stdout is capped at 1 MiB and stderr at 64 KiB; `stderr_tail` is its last 4 KiB;
    - a process that ran and exited, with any status, is `Ok(Output)`: callers read `status` (git uses exit 1 for answers such as "not an ancestor" or "conflicts");
    - `Err(Failure)` only when it could not start, or when it hit `limit` (the process group is then killed).
  - `Failure` moves here from `projects.rs` and becomes `pub struct Failure { pub kind: FailureKind, pub message: String }`, where `FailureKind` is `BadRequest`, `Failed` or `TimedOut` *(plan call)*. Public constructors `Failure::bad_request(msg)`, `Failure::failed(msg)`, `Failure::timed_out(msg)` and `Output::new(stdout, stderr_tail, status)` let the daemon's direct runner (Task 7) build them. The server maps the kinds to `bad_request`, `failed` and `failed` (`<what> timed out`).
  - `pub const GIT_BASE_ARGS: [&str; 8] = ["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false", "-c", "user.name=dune", "-c", "user.email=dune@localhost"];`, put before every git subcommand dune runs.
  - `projects::clone` now runs these steps:
    1. `mkdir` `<root>/<name>` as the agent (unchanged).
    2. `run_sandboxed` with `WorkDir::Repo { source: <root>/<name>, worktrees: None }`, no account, and `git <GIT_BASE_ARGS> clone --quiet -- <url> /work/<name>` (cloning into the empty folder).
    3. On any failure (a non-zero status, a start failure or a timeout), remove the folder it made. The reply stays `failed` with `stderr_tail`.
  - The sandbox keeps the network (core spec §7).
  - Tests run with a `bwrap` stand-in, `fake-bwrap.sh`. It applies each `--bind SRC DST`/`--ro-bind SRC DST` by rewriting a `DST` prefix in the later arguments and in `--chdir`. It ignores every other option and execs the command after `--`. The real argv is pinned by the golden tests and the Docker smoke.

- [ ] **Step 1: Write the failing tests.**
  - `sandbox.rs`:
    - `the_clone_runs_git_inside_bwrap_as_the_agent`, an exact vector: `setpriv … sh -c 'umask 022 && exec "$@"' sh <bwrap> --die-with-parent … --bind <root>/<name> /work/<name> --chdir /work/<name> … -- <git> <GIT_BASE_ARGS> clone --quiet -- <url> /work/<name>`;
    - `the_clone_sandbox_binds_no_account_and_no_other_project`.
  - `projects.rs` (fake setpriv and fake bwrap, real git, a local bare repo served through a `file://` stand-in made with `GIT_ALLOW_PROTOCOL` set only in the test):
    - `a_clone_lands_in_the_project_folder`;
    - `a_failed_clone_removes_the_folder_it_made`;
    - `a_timed_out_clone_removes_the_folder_it_made`;
    - `a_non_zero_exit_is_an_output_not_a_failure` (`run_sandboxed` of `sh -c 'echo x >&2; exit 3'` → `Ok`, `status == 3`, `stderr_tail == "x\n"`).

  Run: `cargo nextest run -p dune-launcher`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `fix(launcher): clone projects inside the agent sandbox`.

### Task 6: Worktree and delete ops in the launcher

**Files:**
- Create: `crates/dune-launcher/src/worktrees/{mod.rs,merge.rs,parse.rs}`, `crates/dune-launcher/src/delete.rs`, `crates/dune-launcher/src/protocol/reply.rs` (move `Reply` and `RawReply` out of `protocol.rs`, which becomes `protocol/mod.rs`), `crates/dune-launcher/src/holder/spec.rs` (`holder.rs` becomes `holder/mod.rs`; `holder_spec` moves to `spec.rs`)
- Modify: `crates/dune-launcher/src/{lib.rs (pub mod worktrees; pub mod delete),policy.rs,sandbox.rs,server.rs,projects.rs}`
- Modify, so the commit compiles (every `SpawnHolder { … }` literal sets `worktree: false`): `crates/dune-daemon/src/agents/lifecycle.rs`, `crates/dune-daemon/tests/support/spawner_env.rs`, `crates/dune-daemon/tests/launcher_support/mod.rs`, `crates/dune-launcher/tests/{protocol.rs,server.rs}`
- Test: `crates/dune-launcher/tests/{worktrees.rs,merge.rs,delete.rs,policy.rs,sandbox.rs,protocol.rs,projects.rs}`

**Interfaces:**
- Consumes: Task 5 `run_sandboxed`, `Output`, `Failure`, `GIT_BASE_ARGS`, `WorkDir::Repo`.
- Produces:
  - **Layout** *(plan call: outside the project folder, so project-root sessions and tools never see other sessions' trees, and `git worktree --relative-paths` stays valid both on the host and in the sandbox)*:
    - worktrees live at `<root>/.dune-worktrees/<name>/<session>`;
    - they are on the branch `dune/<session>`;
    - they are created with `git worktree add --relative-paths`.
  - **Policy** (`policy.rs`, pure):
    - `pub const WORKTREES_DIR: &str = ".dune-worktrees";`
    - `worktree_branch(session: &str) -> String` gives `dune/<session>`.
    - `check_branch(name) -> Result<(), PolicyError>`:
      - `^[A-Za-z0-9][A-Za-z0-9._/-]{0,199}$`;
      - no `..`, `//`, `@{` or trailing `/`, `.` or `.lock`.
    - `worktree_dir(root, project, session) -> Result<PathBuf, PolicyError>`: an existing dir whose canonical path is exactly `<canonical root>/.dune-worktrees/<project>/<session>`.
  - **Sandbox:**
    - `WorkDir::Worktree { git_dir: PathBuf, source: PathBuf, name: String, session: String }` binds `git_dir` at `/work/<name>/.git` and `source` at `/work/.dune-worktrees/<name>/<session>`. Its `work_dir()` is the latter. The main working tree is not visible.
    - `SpawnHolder` gains `#[serde(default)] worktree: bool`. With it, `holder_spec` builds `WorkDir::Worktree` from `project_dir` and `worktree_dir`.
  - **Protocol** (`Request`):
    - `CreateWorktree {project, session, base}` → `Reply::Worktree { workdir: PathBuf, branch: String }` (`{"ok":true,"workdir":…,"branch":…}`). `workdir` is the sandbox path.
    - `MergeWorktree {project, session, base, #[serde(default)] into: Option<String>}` → `Reply::Merged(MergeOutcome)`, where `MergeOutcome { commit: Option<String>, conflicts: Vec<String>, uncommitted: u32, packages_changed: bool }` (`{"ok":true,"merge":{…}}`). `into` names a worktree session whose branch is `base`; only `/init` (Task 15) sets it.
    - `DeleteSession {session, project: Option<String>, #[serde(default)] worktree_base: Option<String>}` → `Reply::Deleted { kept_branch: bool }` (`{"ok":true,"deleted":true,"kept_branch":…}`). `worktree_base` is set only for a worktree session, and is its base *(plan call: a project-root session runs no worktree or branch commands)*.
  - **Git runner seam,** so the direct spawner (Task 8) runs the same logic:
    - `trait GitRun: Send + Sync { fn git<'a>(&'a self, args: Vec<OsString>, limit: Duration) -> BoxFuture<'a, Result<Output, Failure>>; fn prepare<'a>(&'a self) -> BoxFuture<'a, Result<(), Failure>>; }`. `prepare` makes `<root>/.dune-worktrees/<name>` (and `<root>/.dune-worktrees`) exist before anything binds it;
    - `RepoPaths { repo: PathBuf, worktrees: PathBuf }`: the paths as the runner sees them;
    - the launcher runner prepends `GIT_BASE_ARGS` and runs in `WorkDir::Repo`. Its `prepare` runs `mkdir -p` as the agent (the same agent `mkdir` the clone uses), outside bwrap, on the host paths checked by `worktree_dir`'s rules.
  - **Worktree functions:**
    - `worktrees::create(run: &dyn GitRun, paths: &RepoPaths, session, base) -> Result<String, Failure>`: `run.prepare()`, then `rev-parse --verify refs/heads/<base>^{commit}` (a non-zero status is `Failure::bad_request("unknown base <base>")`), then `worktree add --relative-paths -b dune/<s> <worktrees>/<s> <base>` (non-zero: `Failure::failed(stderr_tail)`).
    - `worktrees::merge(run, paths, session, base, into: Option<&str>) -> Result<MergeOutcome, MergeRefusal>` (`merge.rs`). `MergeRefusal` is `Dirty`, `CheckedOut` or `Failed(Failure)` (a git step that failed unexpectedly, or a timeout):
      1. If `merge-base --is-ancestor dune/<s> <base>`, stop: `commit: None`.
      2. Run `merge-tree --write-tree --name-only --no-messages <base> dune/<s>`. Exit 1 means conflicts: return them, change nothing.
      3. Run `commit-tree <tree> -p <base> -p dune/<s> -m "Merge branch 'dune/<s>' into <base>"`.
      4. Advance the base:
         - checked out in the project folder: `status --porcelain --untracked-files=no` must be empty (else `MergeRefusal::Dirty`), then `merge --ff-only <commit>` there;
         - checked out in the worktree of `into`: the same clean check there (else `Dirty`), then `merge --ff-only <commit>` in that worktree;
         - checked out in another worktree (`worktree list --porcelain`): `MergeRefusal::CheckedOut`;
         - else `update-ref refs/heads/<base> <commit> <old>`.
      5. `uncommitted` = the lines of `status --porcelain` in the session's worktree.
      6. `packages_changed` = `diff --name-only <old> <commit> -- .dune/packages.nix` is not empty.

      The server maps `MergeRefusal` to `conflict` with these messages, and `Failed(f)` to `f`'s kind:
      - `the project folder has uncommitted changes on <base>` (or `the worktree of <into> has uncommitted changes`);
      - `<base> is checked out in another worktree`.
    - `worktrees::remove(run, paths, session, base) -> Result<bool /* kept_branch */, Failure>`:
      1. `worktree remove --force` (a missing worktree is not an error);
      2. `remove_tree` of what is left;
      3. `worktree prune`;
      4. `rev-parse --verify --quiet refs/heads/dune/<s>`: no branch returns `false`;
      5. `merge-base --is-ancestor dune/<s> <base>`: merged runs `branch -D dune/<s>` and returns `false`; unmerged (or a missing base) keeps the branch and returns `true` *(plan call: `branch -d` checks against HEAD, not the base)*.
    - `parse.rs` holds the pure output parsers: the merge-tree output, porcelain counts, worktree list.
  - **Delete** (`delete.rs`):
    1. kill the holder group (as `KillHolder` does);
    2. remove the session dir;
    3. `remove_tree(agent_home, ["scratch"], session)`;
    4. with a project and a `worktree_base`, `worktrees::remove(…, worktree_base)`.

    *(Plan call: delete keeps an unmerged branch, so no committed work is lost; the reply says so.)*
  - `projects::create` runs `git init -b main` and a first commit, `git <GIT_BASE_ARGS> commit --allow-empty -m "chore: start the project"`, through the launcher `GitRun` (sandboxed, `WorkDir::Repo`), after the agent `mkdir` *(controller ruling)*. Worktrees need a base commit. A failed step removes the folder, as a failed clone does.

- [ ] **Step 1: Write the failing tests.** Use fake setpriv and fake bwrap with a real git, as in Task 5.
  - `policy.rs`:
    - `a_bad_base_name_is_refused` (`-x`, `a..b`, `x/`, `x.lock`, `a@{1}`, 201 chars);
    - `a_symlinked_worktree_dir_is_refused`;
    - `a_worktree_of_another_project_is_refused`.
  - `sandbox.rs`: `a_worktree_session_sees_its_worktree_and_the_git_dir_only`, an exact vector, with no `--bind <root>/<name> /work/<name>`.
  - `protocol.rs`: the three new requests and replies round-trip, and `worktree` defaults to `false`.
  - `worktrees.rs`:
    - `a_worktree_is_made_on_its_own_branch_from_the_base`;
    - `the_first_worktree_of_a_project_creates_its_folder` (no `<root>/.dune-worktrees` before; the agent `mkdir` comes before the bwrap argv);
    - `a_missing_base_is_a_bad_request` (`FailureKind::BadRequest`);
    - `the_worktree_git_file_is_relative`.
  - `merge.rs`:
    - `a_clean_branch_merges_into_a_base_nobody_has_checked_out`;
    - `a_merge_into_the_checked_out_base_updates_a_clean_project_folder`;
    - `a_merge_into_a_dirty_checked_out_base_is_refused_and_changes_nothing`: compare `rev-parse <base>`, `status` and file contents before and after;
    - `a_base_checked_out_in_another_worktree_is_refused`;
    - `conflicting_changes_are_listed_and_nothing_changes`;
    - `an_already_merged_branch_reports_no_commit`;
    - `uncommitted_worktree_files_are_counted`;
    - `a_merge_reports_a_changed_package_set`;
    - `a_merge_into_the_worktree_named_by_into_fast_forwards_it`;
    - `git_runs_with_hooks_off`: the repo's `.git/config` sets `core.hooksPath` to a dir with a `post-merge` hook that writes a marker; after a merge the marker is absent.
  - `delete.rs`:
    - `delete_removes_the_scratch_the_worktree_and_a_merged_branch` (merged into the base while HEAD is elsewhere);
    - `delete_keeps_an_unmerged_branch`;
    - `deleting_a_project_root_session_runs_no_git` (no `worktree_base`: the fake git logs nothing);
    - `a_missing_branch_is_not_reported_as_kept`;
    - `deleting_a_session_with_nothing_left_is_ok`.
  - `projects.rs`:
    - `a_created_project_has_a_first_commit_on_main`;
    - `the_init_and_first_commit_run_inside_bwrap` (exact vectors).

  Run: `cargo nextest run -p dune-launcher`. Expected: FAIL.
- [ ] **Step 2: Implement it.** Each git step is one `GitRun` call whose output a `parse.rs` function reads. No function over complexity 15.
- [ ] **Step 3: Run the tests.** Run them three times. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(launcher): worktrees, merge back and session delete`.

### Task 7: Session delete in the daemon

**Files:**
- Create:
  - `crates/dune-daemon/src/agents/delete.rs`;
  - `crates/dune-daemon/src/agents/direct_git.rs`: the direct spawner's `GitRun` (runs git on host paths with `GIT_BASE_ARGS`, unsandboxed: dev only, see Global Constraints; `prepare` is `create_dir_all`), built with the public `Output`/`Failure` constructors. Task 8 reuses it;
  - `crates/dune-daemon/src/agents/direct_impl.rs`: `impl Spawner for DirectSpawner` moves here from `direct.rs` (extraction).
- Modify: `crates/dune-daemon/src/agents/{spawner.rs,launcher.rs,manager.rs,routes.rs,mod.rs (mod delete, direct_git, direct_impl),direct.rs}`, `crates/dune-daemon/src/agents/direct_fs.rs` (scratch removal, and worktree removal through `worktrees::remove` with `direct_git`), `crates/dune-daemon/src/server/commands.rs`
- Test: `crates/dune-daemon/tests/sessions_delete.rs`

**Interfaces:**
- Consumes: Task 6 `DeleteSession`, `worktrees::remove`, `GitRun`; Task 5 `Output`/`Failure` constructors; Task 2 `delete_session`.
- Produces the carry-over from plan 2: `session.delete`.
  - `Spawner::delete_session<'a>(&'a self, session: &'a str, project: Option<&'a str>, worktree_base: Option<&'a str>) -> SpawnFuture<'a, bool>` returns `kept_branch`. The daemon passes `worktree_base` only for a `worktree` row (its `base_branch`). The default is `Err(SpawnError::NotAvailable(..))`, from the new variant `SpawnError::NotAvailable(String)`, which maps to `ErrorCode::NotAvailable`. `LauncherSpawner` and `DirectSpawner` implement it.
  - `SessionManager` gains `deleting: Mutex<HashSet<String>>`. While an id is listed, `revive` and re-attach refuse it with `conflict` `the session is being deleted`.
  - `session.delete {session_id}` runs these steps:
    1. mark it as deleting;
    2. close it through its task, as `session.close` does (a working turn is cancelled by the kill);
    3. `spawner.delete_session(id, project folder, base_branch of a worktree row)`;
    4. `sessions::delete_session`;
    5. publish `session.deleted {session_id}`;
    6. unmark;
    7. reply `ok`.
    
    A spawner failure leaves the row (`closed`), so a retry works; the error is the spawner's. An unknown id is `bad_request` `unknown session`.
  - `session.close` keeps the scratch dir and the worktree, as today. `waits()` includes `SessionDelete`.

- [ ] **Step 1: Write the failing tests.** Use the direct spawner and `dune acp fake`.
  - `delete_removes_the_row_the_transcript_and_the_scratch_dir`;
  - `delete_of_a_project_session_leaves_the_project_folder_alone`;
  - `close_keeps_the_scratch_dir_and_delete_removes_it`;
  - `deleting_a_working_session_stops_its_agent_first` (`sleep 30`, then delete: the holder socket is gone and the agent pid is dead);
  - `a_prompt_during_a_delete_is_refused_and_does_not_revive_it`: a spawner double that holds `delete_session` until released, a prompt in between gets `conflict`, and after release `session.list` lacks the id;
  - `session_deleted_is_published`;
  - `deleting_an_unknown_session_is_a_bad_request`;
  - `a_failed_cleanup_keeps_the_session_for_a_retry`.

  Run: `cargo nextest run -p dune-daemon --test sessions_delete`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Run them three times. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon,launcher): delete sessions and their folders`.

### Task 8: Worktree sessions and merge back

**Files:**
- Create:
  - `crates/dune-daemon/src/agents/{worktree.rs,direct_work.rs}` (`direct_work.rs` also gives the direct spawner's `create_project` the init and first commit of Task 6, through `direct_git`);
  - `crates/dune-daemon/src/agents/plan.rs`: `Actor::plan` moves here from `lifecycle.rs` (extraction), and gains `worktree`;
  - `crates/dune-adapters/src/fake/pwd.rs`;
  - `crates/dune-adapters/src/fake/dispatch.rs`: the prompt dispatch moves here from `fake.rs` (extraction).
- Modify:
  - `crates/dune-daemon/src/agents/{mod.rs (mod worktree, direct_work, plan),seed.rs,lifecycle.rs,report.rs (wire: mode, workdir, branch, base),spawner.rs,launcher.rs,direct_impl.rs,routes.rs}`;
  - `crates/dune-adapters/src/{fake.rs (mod dispatch, pwd),fake_script.rs (Script::Pwd)}`;
  - `crates/dune-daemon/src/server/commands.rs`.
- Test: `crates/dune-daemon/tests/sessions_worktree.rs`

**Interfaces:**
- Consumes: Task 6 (`worktrees::{create, merge}`, `GitRun`, `RepoPaths`, protocol), Task 7 `direct_git`, Task 2 columns.
- Produces:
  - `Spawner::create_worktree<'a>(&'a self, project: &'a str, session: &'a str, base: &'a str) -> SpawnFuture<'a, WorktreeHandle>`, where `WorktreeHandle { workdir: PathBuf, branch: String }`.
  - `Spawner::merge_worktree<'a>(&'a self, project, session, base, into: Option<&'a str>) -> SpawnFuture<'a, MergeOutcome>`.
  - Both default to `NotAvailable`. `DirectSpawner` implements both in `direct_work.rs`, with `direct_git` and `RepoPaths` on host paths.
  - `worktree::merge_session(state, session_id, into: Option<&str>) -> Result<MergeResult, Failure>`: the in-process merge that `session.merge` calls (with `into: None`) and Task 15 calls.
  - `session.start` with `mode: worktree`:
    - it needs a project, else `bad_request` `a worktree session needs a project`;
    - `base` defaults to the project's current branch, read from `<project path>/.git/HEAD`; a detached HEAD is `bad_request` `the project has no current branch; pass base`;
    - the worktree is created before the row is inserted, and the row stores `mode = 'worktree'`, `workdir`, `branch` and `base_branch`;
    - if the insert fails, it calls `delete_session(id, project, Some(base))` to clean up;
    - the holder request sets `worktree: true`.
  - A project-root session records `workdir` (the holder's `cwd`) at its first connect.
  - `session.merge {session_id}` → `Reply::SessionMerged { result: MergeResult }`:
    - a project-root session gets `bad_request` `only worktree sessions merge`;
    - refusals keep the launcher's `conflict` message;
    - it runs whatever the session's state is (only committed work merges);
    - `waits()` includes it.
  - After every successful merge, `merge_session` calls `worktree::after_merge(state, project, &MergeOutcome)`, which is a no-op until Task 14. Task 14 reads `packages_changed` from the outcome there.
  - No notice to the other sessions on the same base in milestone 1 *(plan call: "the agents of the feature" arrive with work items in milestone 2; the sync tool works without it)*.
  - Fake agent: the prompt `pwd` answers `cwd: <current dir>`.

- [ ] **Step 1: Write the failing tests.** Use the direct spawner, a project made with `project.create` and the fake agent.
  - `a_worktree_session_runs_in_its_own_worktree_on_its_branch`: the `pwd` echo ends with `.dune-worktrees/<project>/<session>`, and `git branch --show-current` there is `dune/<session>`.
  - `the_base_defaults_to_the_projects_current_branch`.
  - `a_worktree_session_needs_a_project`.
  - `a_bad_base_is_a_bad_request` (the launcher's `FailureKind::BadRequest` reaches the client as `bad_request`).
  - `merge_brings_the_sessions_commits_into_the_base`: the test commits in the worktree with git, merges, then `git log main` shows the commit.
  - `merging_a_project_root_session_is_a_bad_request`.
  - `close_keeps_the_worktree_and_a_reopened_session_works_in_it`.
  - `listed_sessions_carry_mode_workdir_branch_and_base`.
  - `a_created_project_has_a_first_commit_on_main` (direct spawner).

  Run: `cargo nextest run -p dune-daemon --test sessions_worktree`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon): worktree sessions and merge back`.

### Task 9: The dune MCP server (`dune mcp`) and its file tools

**Files:**
- Create: `crates/dune-mcp/{Cargo.toml,src/lib.rs,src/protocol.rs,src/server.rs,src/paths.rs,src/bridge.rs,src/tools/mod.rs,src/tools/walk.rs,src/tools/search.rs,src/tools/find.rs,src/tools/read.rs,src/tools/sync.rs}`, `crates/dune-daemon/src/cli/mcp.rs`, `crates/dune-daemon/src/cli/serve.rs` (`ServeArgs` moves here from `cli.rs`, extraction)
- Modify: `Cargo.toml` (workspace member), `crates/dune-daemon/{Cargo.toml,src/cli.rs}` (subcommand `mcp`; `mod mcp; mod serve;`)
- Test: `crates/dune-mcp/tests/{protocol.rs,search.rs,files.rs,sync.rs,bridge.rs}`

**Interfaces:**
- Produces:
  - **Placement** *(plan call: the engine starts `dune mcp` inside the agent's sandbox, so the file tools see exactly what the agent sees and need no path policy against the host)*.
  - **CLI:** `dune mcp` reads these variables:
    - `DUNE_MCP_SOCKET` and `DUNE_MCP_TOKEN` (optional: without them the bridge tools answer `isError`);
    - `DUNE_BASE_BRANCH` (optional).

    It serves `dune_mcp::serve(input: impl BufRead, output: impl Write, ctx: ToolContext) -> Result<(), McpError>`, where `ToolContext { root: PathBuf /* cwd */, base: Option<String>, bridge: Option<Bridge> }`.
  - **Protocol** (`protocol.rs`, JSON-RPC 2.0 lines):
    - `initialize` answers `{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"dune","version":<crate version>}}`;
    - `notifications/initialized` and other notifications get no answer;
    - `ping` answers `{}`;
    - `tools/list` lists `search`, `find_files`, `read_range`, `work_sync` and `env_build`, each with a JSON Schema `inputSchema`;
    - `tools/call` answers `{"content":[{"type":"text","text":…}],"isError":bool}`;
    - an unknown method gets `-32601`.

    Tool descriptions say why to prefer them over shell `rg`/`cat`: bounded, structured, cheap in context.
  - **Paths** (`paths.rs`): `resolve(root, path: &str) -> Result<PathBuf, String>`.
    - The path is relative to the work dir.
    - Absolute paths, `..` that leaves it, and symlinks that resolve outside it are refused with `<path> is outside the work dir`.
  - **Constants:** `SEARCH_DEFAULT = 100`, `SEARCH_MAX = 500`, `SEARCH_BYTES = 256 KiB`, `FIND_DEFAULT = 200`, `FIND_MAX = 1000`, `FIND_BYTES = 256 KiB`, `READ_DEFAULT = 200`, `READ_MAX = 2000`, `LINE_CHARS = 300`, `CONTEXT_MAX = 5`.
  - **The walker** (`tools/walk.rs`, shared by `search` and `find_files`) *(controller ruling)*: `ignore::WalkBuilder` with `.gitignore`, `.ignore` and `.git/info/exclude` honored (`require_git(false)`), `hidden(false)` so dot-paths such as `.dune` and `.github` are searched, and a `filter_entry` that skips every directory named `.git`.
  - **`search {pattern, path?, glob?, fixed?: bool, ignore_case?: bool, context?: u32, max_results?: u32}`:**
    - It uses the walker with `grep-searcher` and `grep-regex`.
    - Each match is a line `<path>:<line>:<text>`; context lines are `<path>-<line>-<text>`.
    - Text is cut to `LINE_CHARS` chars on a char boundary, followed by `…`.
    - At the match cap, or when the output would pass `SEARCH_BYTES`, it stops and adds `[N more matches not shown; narrow the pattern or path]`, where N is counted up to 10 000 (`[10000+ more …]` beyond). Counting the rest reads no more output into memory.
    - A bad regex is `isError` with the regex error.
    - Binary files are skipped.
  - **`find_files {pattern (glob), path?, max_results?}`:** sorted relative paths, the same walker, and a cap note like `search` (the count cap or `FIND_BYTES`).
  - **`read_range {path, start?: u32 (1-based, default 1), end?: u32, max_lines?: u32}`:**
    - lines as `<n>\t<text>` (text cut to `LINE_CHARS`);
    - then `[lines <a>-<b> of <total>]`, with the total counted by streaming;
    - the file is never loaded whole;
    - a NUL in the first 8 KiB is `isError` `<path> is a binary file`.
  - **`work_sync {}`:** runs `git -c user.name=dune -c user.email=dune@localhost -c core.hooksPath=/dev/null -c core.fsmonitor=false merge --no-edit <base>` in the work dir (`GIT_BASE_ARGS`; the sandbox has no git identity).
    - Answers: `merged <base> into the worktree`, or `already up to date`.
    - On conflict: `conflicts in: <files>; resolve them in your worktree, then commit`. The files come from `git diff --name-only --diff-filter=U`.
    - Without `base`: `isError` `this session has no worktree`.
  - **Bridge** (`bridge.rs`): `Bridge::connect(socket: &Path, token: &str) -> Result<Bridge, McpError>` and `Bridge::call(&mut self, tool: &str, args: Value) -> Result<String, String>`.
    - Wire: first line `{"v":1,"token":"<t>"}`, answered by `{"ok":true,"session":"s_…"}` or `{"ok":false,"error":"forbidden","message":…}`.
    - Then `{"id":N,"tool":…,"args":…}`, answered by `{"id":N,"ok":bool,"text":…}`.
    - Lines are capped at 1 MiB.
    - `env_build` is a bridge tool.

- [ ] **Step 1: Write the failing tests.**
  - `protocol.rs`:
    - `initialize_answers_with_the_protocol_version_and_tools`;
    - `tools_list_names_the_five_tools_with_schemas`;
    - `a_notification_gets_no_answer`;
    - `an_unknown_method_gets_method_not_found`;
    - `a_tool_error_is_is_error_not_an_rpc_error`.
  - `search.rs`:
    - `search_returns_file_line_and_match`;
    - `search_respects_gitignore_and_skips_dot_git_only`: matches in `.dune/rules.md` and `.github/ci.yml` are found; matches in `.git/config` and in an ignored file are not;
    - `context_lines_are_marked_with_dashes`;
    - `results_stop_at_the_cap_and_say_how_many_were_left_out` (600 matches, cap 100 → note `[500 more matches not shown`);
    - `output_stops_at_256_kib_and_says_how_many_were_left_out` (400 matches of 1 KiB lines, cap 500 → the answer is ≤ 256 KiB plus the note);
    - `a_long_line_is_cut_to_300_chars`;
    - `a_bad_regex_is_a_tool_error`;
    - `fixed_strings_are_not_regexes`.
  - `files.rs`:
    - `find_files_matches_a_glob_sorted`;
    - `find_files_respects_gitignore_and_lists_dot_dirs_but_not_dot_git`;
    - `read_range_numbers_lines_and_reports_the_total`;
    - `read_range_stops_at_max_lines`;
    - `a_binary_file_is_refused`;
    - `paths_outside_the_work_dir_are_refused` (`../x`, `/etc/passwd`, a symlink to `/`);
    - `a_huge_file_is_read_by_range` (100 MiB of short lines, `start: 5, end: 7` → exactly lines 5 to 7 and the total).
  - `sync.rs`:
    - `work_sync_merges_the_base_into_the_worktree`;
    - `work_sync_makes_a_merge_commit_when_both_sides_moved` (no git identity in the environment: `HOME` points at an empty dir);
    - `work_sync_reports_conflicted_files`;
    - `work_sync_without_a_base_says_there_is_no_worktree`.
  - `bridge.rs` (a test socket server):
    - `env_build_goes_to_the_daemon_with_the_token`;
    - `a_refused_token_makes_bridge_tools_errors`;
    - `without_a_bridge_env_build_is_a_tool_error`.

  Run: `cargo nextest run -p dune-mcp`. Expected: FAIL.
- [ ] **Step 2: Implement it.** Add the crate to the workspace with `[lints] workspace = true`.
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(mcp): dune MCP server with search, find_files, read_range and work_sync`.

### Task 10: MCP servers and lean agents in the adapters

**Files:**
- Create: `crates/dune-adapters/src/mcp_config.rs`, `crates/dune-adapters/src/fake/mcp.rs`, `crates/dune-adapters/src/serve/session.rs` (`serve.rs` becomes `serve/mod.rs`; `new_session` and `start` move to `session.rs`, extraction)
- Modify: `crates/dune-adapters/src/{lib.rs (mod mcp_config),backend.rs,claude/args.rs,claude/mod.rs,codex/mod.rs,fake.rs (mod mcp),fake/dispatch.rs,fake_script.rs (Script::McpServers, Script::McpEnv, Script::Mcp)}`, `crates/dune-adapters/Cargo.toml` (`tempfile` as a dependency)
- Test: `crates/dune-adapters/tests/{frame.rs,fake.rs}`, `crates/dune-adapters/tests/claude/choice.rs`, `crates/dune-adapters/tests/codex/main.rs`

**Interfaces:**
- Produces:
  - `McpServer { name: String, command: String, args: Vec<String>, env: Vec<(String, String)> }` and `Choice::mcp_servers: Vec<McpServer>`, read from the ACP `session/new` `mcpServers` (`[{name, command, args, env:[{name,value}]}]`). An entry that is not stdio-shaped is skipped with a `WARN`.
  - Lean agents (moe ADR 0037).
    - Claude adds, in this order after `--thinking-display summarized` and before `--append-system-prompt`: `--mcp-config <file> --strict-mcp-config --setting-sources project,local`.
    - `<file>` is a 0600 temp file, alive for the backend's life (inside the sandbox it is on the private `/tmp`), holding `{"mcpServers":{<name>:{"type":"stdio","command","args","env":{…}}}}`.
    - The servers of the work dir's `.mcp.json` are merged in, and dune's names win.
    - `--disable-slash-commands` is not passed *(plan call: the account dir is the agent user's own, so no owner skills leak in, and project skills stay native per DESIGN §24)*.
  - Codex: `thread/start` and `thread/resume` carry `config.mcp_servers.<name> = {"command","args","env":{…}}` next to `features`. Verify the key against `codex app-server generate-json-schema`, and record the shape used in the report.
  - The token travels only in the file or the JSON-RPC pipe, never in argv.
  - Fake agent (`fake/mcp.rs`):
    - `mcp-servers` echoes `mcp: <name> <command> <args joined by spaces>` for each server it got;
    - `mcp-env` echoes `mcp-env: <name>=<value>` for each env entry of the first server (test-only: it lets a test learn the token it was given);
    - `mcp <tool> <json args>` starts the first server, runs `initialize`, `notifications/initialized` and `tools/call`, then echoes `mcp: <text>` (or `mcp error: <text>` when `isError`).

- [ ] **Step 1: Write the failing tests.**
  - `choice_reads_stdio_mcp_servers_and_skips_others`;
  - `claude_args_are_lean_and_name_the_mcp_config_file`: exact tail, the file content checked, no token in argv;
  - `the_projects_mcp_json_is_merged_and_dune_wins`;
  - `codex_thread_start_carries_the_mcp_servers`;
  - `the_fake_echoes_its_mcp_servers` and `the_fake_echoes_its_mcp_env`;
  - `the_fake_calls_an_mcp_tool` (the server is a `/bin/sh` script that speaks the three MCP messages).

  Run: `cargo nextest run -p dune-adapters`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(adapters): pass dune's MCP server to engines and keep agents lean`.

### Task 11: The daemon's MCP socket and per-session tokens

**Files:**
- Create:
  - `crates/dune-daemon/src/mcp/{mod.rs,listener.rs,tools.rs,token.rs}`, `crates/dune-daemon/src/agents/mcp_server.rs`;
  - `crates/dune-daemon/src/server/{state.rs,services.rs}` (extraction from `server/mod.rs`, see Global Constraints).
- Modify:
  - `crates/dune-daemon/src/{lib.rs (mod mcp),config.rs (ServiceConfig with Default: mcp_socket, dune_bin, agent_user),server/mod.rs}`;
  - `crates/dune-daemon/src/cli/{serve.rs (--mcp-socket, --dune-bin, --agent-user),spawner.rs (DirectSpawner gets ServiceConfig::dune_bin instead of current_exe())}`;
  - every `ServerConfig { … }` literal gets `services: ServiceConfig::default()` (tests override fields): `crates/dune-daemon/src/cli/serve.rs`, `crates/dune-daemon/tests/{cli.rs,owner_password.rs,support/mod.rs}`;
  - `crates/dune-daemon/src/agents/{mod.rs (mod mcp_server),plan.rs,connect.rs}`: `open_session` gets the MCP server list;
  - `crates/dune-launcher/src/{lib.rs,start.rs (create the MCP dir; pass DUNE_BIN and DUNE_AGENT_USER to serve),sandbox.rs,holder/spec.rs,users.rs}`;
  - every `SandboxSpec { … }` literal gets `mcp_dir`: `crates/dune-launcher/src/{holder/spec.rs,sandboxed.rs callers in projects.rs and worktrees/mod.rs}`, `crates/dune-launcher/tests/{sandbox.rs,spawn.rs}` (`None` where no agent runs);
  - `crates/dune-daemon/src/cli/launcher.rs` (`--mcp-dir`).
- Test: `crates/dune-daemon/tests/mcp.rs`, `crates/dune-launcher/tests/{sandbox.rs,users.rs}`

**Interfaces:**
- Consumes: Task 9 bridge wire, Task 10 fake `mcp`/`mcp-servers`, Task 2 `set_mcp_token`/`find_by_token`.
- Produces:
  - **Launcher:**
    - `--mcp-dir` (default `/run/dune-mcp`) becomes `Context::mcp_dir`.
    - At start the launcher creates it as `<serve user>:<agent group>` mode `02750`. With setgid, the socket the daemon makes there gets the agent's group.
    - `SandboxSpec::mcp_dir: Option<PathBuf>` adds `--ro-bind-try <dir> <dir>`. Connecting to a socket on a read-only mount works.
  - **Daemon:**
    - `ServiceConfig::mcp_socket`, from `--mcp-socket` (env `DUNE_MCP_SOCKET`), defaults to `/run/dune-mcp/mcp.sock` with `--launcher` and to `<data dir>/mcp.sock` with `--unsandboxed-agents`.
    - `mcp::listener::bind(path) -> io::Result<UnixListener>` removes a stale socket, binds, and sets mode `0660`.
    - One task per connection.
    - A bad or unknown token answers `forbidden` and closes.
    - Requests go to `mcp::tools::dispatch(state, &SessionRow, tool, args) -> Result<String, String>`.
    - Every session gets every tool *(plan call: the role check of DESIGN §7 needs roles, which arrive in milestone 2)*. `env_build` answers `env_build is not available yet` until Task 14.
    - At most 64 concurrent connections; lines are capped at 1 MiB.
  - **Tokens** (`token.rs`): `new_token() -> Result<String, getrandom::Error>` (64 hex digits) and `token_hash(&str) -> String` (SHA-256 hex).
    - Each connect (start, reopen, switch) makes a new token and stores its hash with `set_mcp_token` before `session/new`, so the old agent's token stops working.
    - A re-attach keeps the stored hash: the running agent still holds that token.
    - Close and delete clear it.
  - `agents/mcp_server.rs`: `dune_mcp_server(dune_bin: &Path, socket: &Path, token: &str, base: Option<&str>) -> Value` builds the ACP entry `{"name":"dune","command":<dune_bin>,"args":["mcp"],"env":[{"name":"DUNE_MCP_SOCKET",…},{"name":"DUNE_MCP_TOKEN",…},{"name":"DUNE_BASE_BRANCH",…}?]}`.
    - `dune_bin` is `ServiceConfig::dune_bin` (Global Constraints: `--dune-bin`/`DUNE_BIN`, default `current_exe()`). The launcher binds the same binary into the sandbox and passes its path to serve. Tests set it to `CARGO_BIN_EXE_dune`.
    - `connect` passes `vec![dune_mcp_server(…)]` to `open_session`, instead of `Vec::new()`.

- [ ] **Step 1: Write the failing tests.**
  - `tests/mcp.rs` (direct spawner, fake agent, real `dune mcp` from `CARGO_BIN_EXE_dune`):
    - `the_session_new_carries_the_dune_mcp_server` (fake `mcp-servers` → `mcp: dune <dune bin> mcp`);
    - `an_agent_searches_its_project_through_dune_mcp`: README.md has `hello`; prompt `mcp search {"pattern":"hello"}` → the agent item contains `README.md:1:hello`;
    - `an_mcp_connection_with_a_bad_token_is_refused`;
    - `a_reopened_session_gets_a_new_token_and_the_old_one_is_refused`: the test reads the first token with the fake's `mcp-env` prompt, reopens the session, then connects to the socket itself with that token and gets `forbidden` (the second `mcp-env` shows a different token);
    - `work_sync_reaches_the_worktree_base` (worktree session, `mcp work_sync {}` → `already up to date`).
  - Launcher:
    - `sandbox.rs`: `the_mcp_dir_is_bound_read_only`;
    - `users.rs`: `the_mcp_dir_is_owned_by_serve_with_the_agent_group_setgid`, using a pure function in `src/users.rs`, `pub fn mcp_dir_owner(serve: &Identity, agent: &Identity) -> DirOwner`, where `pub struct DirOwner { pub uid: u32, pub gid: u32, pub mode: u32 }` is public *(plan call: `fsdirs::Owner` stays private)*. `start.rs` applies it.

  Run: `cargo nextest run -p dune-daemon --test mcp && cargo nextest run -p dune-launcher`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon,launcher): MCP socket with per-session tokens`.

### Task 12: Quota sleep and wake

**Files:**
- Create: `crates/dune-daemon/src/quota/{mod.rs,clock.rs,book.rs}`, `crates/dune-daemon/src/agents/sleep.rs`, `crates/dune-daemon/src/agents/turn_end.rs` (`end_turn` and its helpers move here from `turn.rs`, extraction)
- Modify:
  - `crates/dune-daemon/src/lib.rs` (`mod quota`);
  - `crates/dune-daemon/src/agents/{mod.rs (mod sleep, turn_end),ops.rs (Op::Sleep, Op::Wake),session.rs,events.rs (rate limit meta),turn.rs,queue.rs,report.rs (sleep_until),manager.rs (SessionTimings::wake_grace)}`;
  - `crates/dune-daemon/src/server/{state.rs (AppState `quota`),services.rs (clock start)}`.
- Test: `crates/dune-daemon/tests/sessions_quota.rs`

**Interfaces:**
- Consumes: Task 3 `turn_sleep`, `wake_action`, `CONTINUE_PROMPT`; Task 4 meta; Task 2 `sleeps`, `set_cut`.
- Produces:
  - **The book** (`quota/book.rs`): `QuotaBook` (in `AppState`) keeps the last limits snapshot per `(engine, account)`, in memory, under a std `Mutex` that is never held across an await.
    - `_meta.dune.rateLimit` from a `session_info_update` and `_meta.dune.codexRateLimits` are recorded by the session task before the update is folded.
    - Calls: `note_limits(engine, account, Value)`, `limits(engine, account) -> Option<Value>`.
    - The sleep key is `(profile.engine wire name, profile.account)` *(plan call: per account, as moe does, since every session on an exhausted account would fail the same way)*.
  - **After a turn** (`agents/sleep.rs`): `after_turn(&mut Actor, app, result) -> bool`. `end_turn` calls it first, before its `set_state(Idle)` and `pump()`. When it returns `true` (the session went to sleep), `end_turn` skips both: the state stays `sleeping` and the queue is not drained. When `turn_sleep` returns `until`, `after_turn` does:
    - `put_sleep {engine, account, until (ms), reason: <message>, started_at}`;
    - `set_cut(true)`;
    - state `sleeping`;
    - an `Error` item `the <engine> account <account> hit its usage limit; the session resumes after <until as RFC 3339 UTC>`;
    - `QuotaClock::schedule`;
    - `Op::Sleep {until}` to every other live session of the key.
  - **While asleep:**
    - an idle session that gets `Op::Sleep` goes `sleeping`; a working one finishes its turn;
    - `session.prompt` and `session.steer` on a sleeping session, or on a session whose account sleeps (checked at prompt time, so new sessions too), queue the text as a pending `User` item and reply with the `sleeping` session;
    - `Session.sleep_until` is set from the sleep.
  - **Clock** (`quota/clock.rs`): `QuotaClock::start(state) -> QuotaClock` loads `list_sleeps` at daemon start and sleeps until the earliest `until + wake_grace`.
    - `SessionTimings::wake_grace` defaults to `WAKE_GRACE_SECS` (60 s); tests use 0.
    - When a sleep is due: `clear_sleep`, then for each session of the key in state `sleeping` (from the store):
      - if it has queued prompts or `cut` (`wake_action` would be `Queued` or `Continue`), `revive` it and send `Op::Wake`;
      - else, set its state to `idle` in the store and publish `session.updated`, without reviving it *(plan call: no agent starts only to sit idle)*.
    - `Op::Wake` sets the state to `idle`, clears `cut`, then follows `wake_action`:
      - `Queued` drains the queue as usual;
      - `Continue` sends `CONTINUE_PROMPT` as a user prompt;
      - `Idle` does nothing.
    - The clock reschedules when a new, earlier sleep arrives. One `tokio::time::sleep_until` at a time, with a `Notify` to reschedule.
  - Re-attach after a restart leaves `sleeping` sessions asleep; the clock wakes them.

- [ ] **Step 1: Write the failing tests.** Use `shell_profile` scripted agents (plan 2 test doubles) that answer prompts with chosen results.
  - `a_plan_limit_puts_the_session_to_sleep_until_the_reset`: the agent sends `rateLimit {"status":"rejected","resetsAt":<now+2>}`, then a result with `turnError {"status":429,"message":"rate limited"}`. Check: state `sleeping`, `sleep_until` ≈ now+2 s, the item text names the account.
  - `a_woken_session_continues_its_cut_turn`: the next prompt the agent gets is `continue`, and the state ends `idle`.
  - `a_sleeping_turn_does_not_drain_the_queue_before_the_wake`.
  - `a_closed_sleeping_session_with_nothing_to_do_wakes_idle_without_an_agent` (no holder starts).
  - `a_prompt_while_sleeping_is_queued_and_sent_at_wake`: the queued text, not `continue`, is sent first.
  - `an_overloaded_error_does_not_sleep` (`turnError {"status":529,"message":"Overloaded"}`): an `Error` item, the state `idle`.
  - `a_context_limit_does_not_sleep`.
  - `a_codex_quota_error_sleeps_the_account` (`quotaError {"message":"Codex usage limit: Plan exhausted","reportedAt":<now>}` and `codexRateLimits` with a primary window at 100% resetting at now+2).
  - `other_idle_sessions_of_the_account_sleep_too`.
  - `a_new_session_on_a_sleeping_account_queues_its_prompt`.
  - `the_sleep_survives_a_daemon_restart`: sleep until now+3, restart, then the wake happens and the cut turn continues.

  Run: `cargo nextest run -p dune-daemon --test sessions_quota`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Run them three times. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon): sleep on usage limits and wake after the reset`.

### Task 13: Engine installation through Nix

**Files:**
- Create: `crates/dune-launcher/src/engines/{mod.rs,install.rs,manifest.rs,slot.rs}`, `crates/dune-daemon/src/agents/engines.rs`
- Modify:
  - `crates/dune-launcher/src/{lib.rs (pub mod engines),start.rs (resolve `nix`; `--nixpkgs`; `Context::nix`, `Context::nixpkgs`, `Context::engine_slot`),protocol/mod.rs,protocol/reply.rs,client.rs (`send_streaming`),server.rs}`, plus the test context builders (Global Constraints);
  - `crates/dune-daemon/src/cli/launcher.rs` (`--nixpkgs`, env `DUNE_NIXPKGS`);
  - `crates/dune-daemon/src/agents/{mod.rs (mod engines),spawner.rs,launcher.rs}`;
  - `crates/dune-daemon/src/config.rs` (`ServiceConfig::agent_profile()`, derived from `agent_user`);
  - `crates/dune-daemon/src/server/{commands.rs,state.rs (the daemon's engine slot)}`.
- Test: `crates/dune-launcher/tests/engines.rs`, `crates/dune-daemon/tests/engines.rs`

**Interfaces:**
- Produces:
  - **Catalog** (`dune_launcher::engines`, pure, shared): `EngineSpec { id: &'static str, name: &'static str, attr: Option<&'static str>, element: &'static str, binary: &'static str, acp_args: &'static [&'static str] }`, `CATALOG: [EngineSpec; 3]` and `spec(id) -> Option<&'static EngineSpec>`. `attr` is the nixpkgs attribute; the installable is `<nixpkgs pin>#<attr>`.

    | id | name | attr | element | binary | acp_args |
    |---|---|---|---|---|---|
    | `claude-code` | Claude Code | `claude-code` | `claude-code` | `claude` | none |
    | `codex` | Codex | `codex` | `codex` | `codex` | none |
    | `antigravity` | Antigravity | from Task 18 (`None` until then: manual) | | `agy` | `["acp"]` |

  - `pub fn agent_profile(agent_user: &str) -> PathBuf` gives `/nix/var/nix/profiles/per-user/<agent_user>/profile` *(controller ruling: no hard-coded agent user)*. The launcher uses `agent_profile(&ctx.agent.name)`; the daemon uses `ServiceConfig::agent_profile()`, which calls it with `agent_user`. `sandbox::agent_path` uses it too.
  - `pub const DEFAULT_NIXPKGS: &str` and `check_nixpkgs` (Global Constraints).
  - **Launcher op** `Engine {engine: String, action: EngineAction}`, where `EngineAction` (snake_case) is `Install`, `Update` or `Remove`.
    - Policy: the engine must be a catalog id with an `attr`, else `bad_request`.
    - Only one engine op runs at a time. `engines/slot.rs`: `EngineSlot` (an `Arc<AtomicBool>` in `Context`) with `try_claim(&self) -> Option<SlotGuard>`; the guard frees the slot on drop *(plan call: a try-claim RAII guard, as `Pending::claim` does, never a mutex held across an await)*. A second op gets `conflict` `an engine install is running`.
    - It ensures `/nix/var/nix/profiles/per-user/<agent>` (`ensure_dir`, owner agent, 0755), then runs `agent_command(ctx, [nix, "profile", <verb>, …])` with `agent_env` plus `NIXPKGS_ALLOW_UNFREE=1`, where `<profile>` is `agent_profile(&ctx.agent.name)`:
      - install: `add --impure --profile <profile> <ctx.nixpkgs>#<attr>`;
      - update: `remove --profile <profile> <element>`, then the install command, under the same slot *(plan call: `nix profile upgrade` would stay on the locked revision; an update moves an engine to dune's current pin)*;
      - remove: `remove --profile <profile> <element>`.
    - The limit is 30 minutes.
    - Each stderr line (cut to 500 chars) goes out as `{"progress":"<line>"}` before the final `{"ok":true,"done":true}` (`Reply::Done`) or the error.
    - `client::send_streaming(socket, request, on_progress: impl FnMut(String)) -> io::Result<Reply>`. It caps each line it reads at 4 KiB (a longer line is an `InvalidData` error), not the stream: an install may print many lines over its 30 minutes.
  - **Manifest** (`manifest.rs`, pure): `installed(manifest_json: &str) -> Vec<Installed>`, where `Installed { element: String, version: Option<String> }`.
    - It reads `elements` (an object keyed by element name, or the older array form with `attrPath`).
    - The version is the store path name after `<element>-`.
  - **Daemon** (`agents/engines.rs`):
    - `engine.available` reads `<agent profile>/manifest.json` and maps the catalog to `EngineInfo`. A missing file means every engine is `absent`.
    - `engine.install|update|remove` (in `waits()`):
      1. claim the daemon's own engine slot (the same try-claim guard, in `AppState`); a second op gets `conflict` `an engine install is running` and publishes nothing;
      2. publish `engine.updated` with `installing` (install, update) or `removing` (remove);
      3. forward progress as `engine.progress`, at most one event per 500 ms per engine: the latest line wins, and `skipped` counts the lines dropped in between *(plan call: progress goes through the hub, so it is rate-limited to keep the ring for real events)*;
      4. at the end, re-read the manifest, publish `engine.updated` (`installed`/`absent`, or `failed` with `message`) and reply `engine {engine}`.
    - `Spawner::engine_action<'a>(&'a self, engine: &'a str, action: EngineAction, progress: mpsc::Sender<String>) -> SpawnFuture<'a, ()>`, default `NotAvailable`. The channel has capacity 64; when it is full, lines are dropped and counted into the next event's `skipped`.
    - The direct spawner keeps the default, `NotAvailable` `engine install needs the launcher`. With it, `engine.available` reports `manual`, and `installed` when the binary is on the daemon's `PATH`.

- [ ] **Step 1: Write the failing tests.**
  - Launcher:
    - `spec_finds_catalog_ids_and_nothing_else` (`spec("codex")` has binary `codex`; `spec("vim")` is `None`);
    - `an_engine_without_an_attr_is_refused` (`antigravity` while its `attr` is `None` → `bad_request`), and `an_engine_outside_the_catalog_is_refused`;
    - `install_runs_nix_profile_add_as_the_agent_with_its_home`: the exact argv `setpriv --reuid <agent> --regid <agent> --clear-groups <sh> -c 'umask 022 && exec "$@"' sh <nix> profile add --impure --profile /nix/var/nix/profiles/per-user/<agent>/profile <pin>#claude-code` and env `HOME=<agent home>`, `NIXPKGS_ALLOW_UNFREE=1`;
    - `the_profile_path_follows_the_agent_user` (a context whose agent is `other` uses `per-user/other`);
    - `update_removes_then_adds_from_the_pin_and_remove_uses_the_element_name`;
    - `a_bad_nixpkgs_ref_is_refused_at_start` (`nixpkgs`, `github:NixOS/nixpkgs/nixos-unstable`);
    - `a_second_engine_op_while_one_runs_is_a_conflict`, and `the_slot_frees_when_the_op_ends_or_fails`;
    - `send_streaming_refuses_a_progress_line_over_4_kib`;
    - `progress_lines_come_before_the_reply` (a fake `nix` script printing three lines);
    - `the_manifest_lists_installed_engines_with_versions` (fixtures for the object and array forms).
  - Daemon (spawner double):
    - `engine_available_lists_the_catalog_with_installed_state`;
    - `install_streams_progress_and_ends_installed`;
    - `fast_progress_is_coalesced_with_a_skipped_count` (100 lines at once → few events, the counts add up);
    - `a_second_install_is_a_conflict_and_publishes_nothing`;
    - `remove_publishes_removing_then_absent`;
    - `a_failed_install_ends_failed_with_its_message`;
    - `without_the_launcher_engines_are_manual`.

  Run: `cargo nextest run -p dune-launcher --test engines && cargo nextest run -p dune-daemon --test engines`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(launcher,daemon): install engines through Nix`.

### Task 14: Project package sets (`.dune/packages.nix`)

**Files:**
- Create: `crates/dune-launcher/src/envs.rs`, `crates/dune-daemon/src/agents/envs.rs`
- Modify:
  - `crates/dune-launcher/src/{lib.rs (pub mod envs),start.rs (`Context::envs_dir`, created at start),sandbox.rs (agent PATH),holder/spec.rs,protocol/*,server.rs,delete.rs}`, plus the test context builders;
  - `crates/dune-daemon/src/agents/{mod.rs (mod envs),spawner.rs,launcher.rs,direct.rs (`with_nix`),direct_impl.rs,worktree.rs (`after_merge`)}`;
  - `crates/dune-daemon/src/{config.rs (`ServiceConfig::nixpkgs`),cli/serve.rs (`--nixpkgs`, env `DUNE_NIXPKGS`)}`, and `crates/dune-launcher/src/start.rs` passes its pin to serve as `DUNE_NIXPKGS`;
  - `crates/dune-daemon/src/mcp/tools.rs` (`env_build`);
  - `crates/dune-daemon/src/server/commands.rs`.
- Test: `crates/dune-launcher/tests/envs.rs`, `crates/dune-daemon/tests/envs.rs`

**Interfaces:**
- Produces:
  - **The contract** *(plan call: a function of `pkgs`, so dune passes its pinned nixpkgs and the file stays plain Nix)*: `.dune/packages.nix` evaluates to a function `{ pkgs }: <derivation>`, normally `pkgs.buildEnv { name = "dune-project-env"; paths = with pkgs; [ … ]; }`.
  - **Launcher op** `BuildEnv {project, session: Option<String>}`. A `session` means that session's worktree.
    - Policy: the file `<work>/.dune/packages.nix` must exist, else `bad_request` `<project> has no .dune/packages.nix`.
    - It runs in the project's sandbox (`WorkDir::Repo`, or the session's `WorkDir::Worktree`) as the agent, with a 30-minute limit and `NIXPKGS_ALLOW_UNFREE=1`, the argv from the pure `envs::build_argv(nix: &Path, nixpkgs: &str, work: &Path) -> Vec<OsString>`: `nix build --no-link --print-out-paths --impure --expr 'let pkgs = (builtins.getFlake "<nixpkgs pin>").legacyPackages.${builtins.currentSystem}; in import <work>/.dune/packages.nix { inherit pkgs; }'`. The pin has passed `check_nixpkgs`, so it cannot break out of the string.
    - The last stdout line must match `^/nix/store/[0-9a-z]{32}-[^/\s]+$` (pure `check_store_path`), else `failed` with the tail.
    - Root then points `<envs_dir>/<name>` (or `<name>@<session>`) at it with the shared `envs::link_env(dir, link_name, target) -> io::Result<()>`: a temp symlink, then `rename`, in a directory only root can write.
    - `envs_dir` (`--envs-dir`, default `/nix/var/nix/gcroots/dune/envs`) is created at start as `root:root 0755` *(plan call: under `gcroots` it is a GC root, and it sits in no agent-owned folder, so the agent cannot swap a link or a parent; the smoke checks it with `nix-store --gc --print-roots`)*.
    - Reply `{"ok":true,"env":"<store path>"}`, read into `Reply::Env { path }`.
  - **Agent PATH:** `agent_path(agent_user, env: Option<&Path>) -> String` puts `<env>/bin` first.
    - `holder_spec` reads the link `envs/<name>@<session>` for a worktree session when it exists, else `envs/<name>` when it exists, and checks the target with `check_store_path`. The PATH entry is `<store path>/bin`, so the sandbox needs only `/nix/store`, which it already binds.
    - A projectless session has none.
  - **Daemon:**
    - `Spawner::build_env<'a>(&'a self, project: &'a str, session: Option<&'a str>) -> SpawnFuture<'a, PathBuf>`.
    - `DirectSpawner::with_nix(program)` runs the same `envs::build_argv` (with `ServiceConfig::nixpkgs`) on host paths, checks the result with `check_store_path`, and links with `envs::link_env` under `<state dir>/envs/` *(controller ruling: the pure functions are shared, not copied; in dev mode the links are not GC roots, which is acceptable for a dev-only spawner)*.
    - `project.env.build {project_id}` (in `waits()`) builds from the project folder and replies `project.env {path}`.
    - The MCP tool `env_build` builds for the calling session: its worktree when it has one, else its project; a projectless session gets an error. It answers `built <path>; new sessions get <path>/bin on PATH; in this session prefix your commands with PATH=<path>/bin:$PATH`.
    - `worktree::after_merge(state, project, outcome)` starts `build_env(project, None)` in the background when `outcome.packages_changed`, and logs the result.
    - `Spawner::build_env` defaults to `NotAvailable`.

- [ ] **Step 1: Write the failing tests.**
  - Launcher:
    - `the_env_build_runs_nix_build_in_the_project_sandbox` (exact argv with the exact expression and the pin);
    - `only_a_store_path_is_linked`: `check_store_path` refuses `/tmp/x`, `/nix/store/short-x` and a path with a newline;
    - `the_env_link_points_at_the_built_path` (fake `nix` prints a path, temp `envs_dir`);
    - `a_link_whose_target_is_not_a_store_path_is_not_put_on_path`;
    - `a_project_without_a_package_set_is_a_bad_request`;
    - `a_session_path_starts_with_its_project_env`;
    - `a_worktree_session_prefers_its_own_env`;
    - `delete_removes_the_sessions_env_link`.
  - Daemon (direct spawner, fake `nix`):
    - `project_env_build_answers_the_path`;
    - `env_build_from_an_agent_returns_the_bin_path` (fake prompt `mcp env_build {}`);
    - `a_merge_that_changes_the_package_set_rebuilds_the_project_env`.

  Run: `cargo nextest run -p dune-launcher --test envs && cargo nextest run -p dune-daemon --test envs`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(launcher,daemon): project package sets through Nix`.

### Task 15: `/init`: the coordinator and the specialists

`/init` populates the whole project into dune, and it must work on projects dune did not create and has never seen. It is thorough and may run for a long time. It does not run as one agent: a **coordinator** sets the project up, then **specialists** (architect, designer, quality, security, developer) each study the codebase from their own discipline and write down its rules. For example, the designer captures the visual style, so new pages can be made to match it. (Owner decisions, 2026-12-25.)

**Files:**
- Create:
  - `crates/dune-daemon/src/agents/init/mod.rs`: commands and start;
  - `crates/dune-daemon/src/agents/init/pipeline.rs`: the phase machine;
  - `crates/dune-daemon/src/agents/init/specialists.rs`: parsing the list and the role catalog;
  - `crates/dune-daemon/src/agents/init/briefs/{coordinator,finish,architect,designer,quality,security,developer}.md`;
  - `crates/dune-store/migrations/0005_init_runs.sql`, `crates/dune-store/src/init_runs.rs`;
  - `crates/dune-proto/src/model/init.rs` (`InitRun`, `InitPhase`, `SpecialistState`, `Specialist`);
  - goldens `crates/dune-proto/tests/golden/v1/{command-project-init-roles.json,result-init.json,event-init-updated.json}`.
- Modify:
  - `crates/dune-daemon/src/agents/{mod.rs (mod init),projects.rs,routes.rs}`;
  - `crates/dune-daemon/src/server/{commands.rs (replaces the Task 1 stub of project.init),services.rs (resume runs at start)}`;
  - `crates/dune-store/src/{lib.rs (mod init_runs),migrate.rs (SCHEMA_VERSION = 5; the migration from v4 backs up to `.bak-v4`)}`;
  - `crates/dune-proto/src/{model/mod.rs,command.rs (`project.init` gains `role_profiles`),reply.rs (`init`),event.rs (`init.updated`)}`, `crates/dune-proto/tests/{export_ts.rs,golden.rs}`, with the TS types regenerated into `web/src/lib/proto/`.
- Test: `crates/dune-daemon/tests/init.rs`, `crates/dune-daemon/tests/init_pipeline.rs`, `crates/dune-store/tests/{init_runs.rs,migrate.rs}`

**Interfaces:**
- Consumes:
  - Task 8: worktree sessions with a base branch (the `session.start` path with `mode: worktree` and `base`), and `worktree::merge_session(state, session_id, into)`, called in-process;
  - Task 2: `SessionRow` with `mode`, `workdir`, `branch` and `base_branch`;
  - Task 11: MCP;
  - Task 14: `env_build`.
- Produces:
  - **`project.init {project_id, profile_id, role_profiles?: {<role>: profile_id}}`** (in `waits()`).
    - It starts the coordinator: a session with `mode: worktree`, the default base, title `/init`, and prompt `briefs/coordinator.md`.
    - It replies `init {run_id, coordinator_session}`.
    - An unknown project, profile or role is `bad_request`. A run already active for the project is `conflict`.
  - **`project.create` / `project.import` with `init_profile_id`** start the same run in the background, and still reply `project {project}`. A failed start is logged and does not fail the create.
  - **Store (schema v5):**
    - The `init_runs` table has the columns `id`, `project_id`, `coordinator_session`, `phase` (`coordinating|specialists|finishing|done|failed`), `specialists` (JSON: `[{role, session_id, state: running|done|failed|merged|conflict, note}]`), `created_at` and `updated_at`.
    - The daemon resumes every run that is not `done` or `failed` at start, from its stored phase.
  - **Event `init.updated {run}`** (additive), sent on every phase or specialist change.
  - **The phase machine** in `pipeline.rs`, driven by the session events the manager already emits:
    1. `coordinating`. When the coordinator's turn ends, dune reads the `## Specialists` section of `.dune/init-progress.md` in the coordinator's worktree.
       - Each line is `- <role>: <one-line reason>`. Roles outside the catalog are dropped and noted.
       - With no section, dune uses the default list: `architect`, `quality`, `developer`.
    2. `specialists`.
       - One worktree session per role, all running in parallel. Each one's **base is the coordinator's branch**, its title is `/init <role>`, and its prompt is `briefs/<role>.md`. Its profile is `role_profiles[role]`, or else `profile_id`.
       - A specialist is `done` when its turn ends, and `failed` when its session goes to error or closes.
    3. When every specialist is `done` or `failed`, dune merges each `done` branch into the coordinator's branch, one at a time, in catalog order, with `merge_session(state, specialist, into: Some(coordinator))`. The base is checked out in the coordinator's worktree, so `into` lets the merge fast-forward it there (Task 6); a dirty coordinator worktree marks the specialist `conflict` with that reason.
       - A clean merge marks it `merged`.
       - A conflict marks it `conflict`, with the paths. That branch is kept, and nothing of it is merged.
    4. `finishing`. dune prompts the coordinator session with `briefs/finish.md`, followed by a generated block listing each specialist's final state, its note, and the last answer of its session.
    5. `done` when the coordinator's turn ends. The run goes to `failed` if the coordinator session goes to error or closes. The owner merges the coordinator's branch into the base with `session.merge`, as with any worktree session.
  - **The briefs** (DESIGN §25). Each tells its agent to commit on its own branch with the `Agent-used:` trailer of the harness rule every agent already gets (`agents/instructions.rs`: `Agent-used: <profile name> <<project id>:<session id>>`, appended to an existing trailer line), to never delete, move or rewrite existing project content, and, where its area has nothing, to say so instead of inventing it.
    - **`coordinator.md`**, in this order:
      1. **Progress file.** Keep `.dune/init-progress.md` up to date after every item. On a re-run, continue from it.
      2. **Survey.** Read the whole repo:
         - the layout, manifests, lockfiles and toolchain files;
         - `flake.nix` and `shell.nix`;
         - Dockerfiles and CI workflows;
         - the README and the existing docs;
         - the git history.
      3. **Environment.**
         - Write `.dune/packages.nix` as `{ pkgs }: pkgs.buildEnv { name = "dune-project-env"; paths = with pkgs; [ … ]; }`, with only what the core packages (ripgrep, git, curl, jq, coreutils, findutils) do not provide.
         - Call `env_build` and fix the file until it builds.
         - Run the build and the tests with the env's `bin` first on `PATH`.
         - Write `.dune/tasks.toml` with `[tasks.verify]` and `run = "<command>"` *(plan call: the minimal shape; plan 4 extends it)*.
      4. **Knowledge layout (DESIGN §11.1).** Create the missing folders. Existing docs are **kept in place**, linked from an index.
      5. **Project-wide rules.** Write `.dune/rules.md` from the conventions already in use (linters and their configs, CONTRIBUTING, commit style, branch model). Each rule says how it is verified (DESIGN §12).
      6. **Specialists.** Write the `## Specialists` section, choosing from the catalog with one reason each:
         - `designer` only when the project has a UI;
         - `security` when it has a network or user-facing surface.

      Then end the turn.
    - **`architect.md`:**
      - ADRs in `docs/adr/` for the structural decisions it can read from the code and the history, each marked `Status: reconstructed by /init` with its evidence;
      - every state machine in `docs/state-machines/<area>.md` (DESIGN §11.5), citing code symbols with dune directives (DESIGN §11.9);
      - dependency sheets in `docs/dependencies/<lib>.md` (DESIGN §11.6) for each direct dependency that matters to behavior;
      - its role rules in `.dune/rules.d/architecture.md`.
    - **`designer.md`:** the visual system as it exists in the code, so new pages can be made to match it, written in `docs/design/`:
      - `style.md`: colors, typography, spacing, radii and shadows, motion, iconography, dark and light themes, with the token or file where each is defined;
      - `components.md`: an inventory with the path of each component, its variants, and when to use it;
      - `patterns.md`: page and layout patterns, forms, empty, loading and error states, responsive rules;
      - its role rules in `.dune/rules.d/design.md`.
    - **`quality.md`:**
      - `docs/quality/testing.md`: the test layout, frameworks, commands, fixtures and helpers, how to add a test, slow or flaky areas, and coverage gaps;
      - its role rules in `.dune/rules.d/quality.md`.
    - **`security.md`:**
      - `docs/security/surface.md`: entry points, authentication and authorization, secrets handling, trust boundaries and risky areas;
      - its role rules in `.dune/rules.d/security.md`.
    - **`developer.md`:** code conventions taken from the code itself (module structure, error handling, naming, recurring patterns, things to avoid), in `.dune/rules.d/development.md`.
    - **`finish.md`:**
      1. Fold the specialists' project-wide rules into `.dune/rules.md`, and keep the role-specific ones in `.dune/rules.d/`. Milestone 2 turns those into the role layer of the agent types.
      2. Write or merge `AGENTS.md` and `CLAUDE.md` (the latter imports the former), at the root and per package. They point to `.dune/rules.md`, `docs/design/`, `docs/quality/testing.md` and the rest.
      3. Write one logbook entry, `docs/logbook/<date>-dune-init.md`, in the fixed format (DESIGN §11.3).
      4. Mark every phase done in the progress file.
      5. End with `Found`, `Added` and `Could not resolve`, per area. Failed and conflicting specialists go under `Could not resolve`.
  - *(Plan call: milestone 1 has no roster, so specialists are sessions with role briefs. In milestone 2, `/init` runs the project's real roster agents of those types, and each also writes what it learned to its own memory layer; see the agent-memory design.)*

- [ ] **Step 1: Write the failing tests.** In `init.rs`:
  - `the_briefs_name_their_outputs`, a unit test checking the strings each brief contains:
    - coordinator: `.dune/init-progress.md`, `{ pkgs }:`, `env_build`, `[tasks.verify]`, `## Specialists`, `kept in place`;
    - designer: `docs/design/style.md`, `components.md`, `patterns.md`;
    - architect: `Status: reconstructed by /init`, `docs/state-machines/`, `docs/dependencies/`;
    - quality: `docs/quality/testing.md`;
    - finish: `.dune/rules.d/`, `docs/logbook/`, `Found`, `Added`, `Could not resolve`;
    - every brief: `never delete`.
  - `project_init_starts_the_coordinator_in_a_worktree_titled_init` (fake echo: `echo: ` followed by the brief's first line);
  - `creating_a_project_with_an_init_profile_runs_init`;
  - `init_on_an_unknown_project_or_role_is_a_bad_request`;
  - `a_second_init_while_one_runs_is_a_conflict`;
  - `the_specialists_list_is_parsed_and_unknown_roles_are_dropped` (unit).

  In the store: `a_v4_database_migrates_to_v5` (`.bak-v4` exists), `an_init_run_is_stored_updated_and_listed_unfinished`.

  In `dune-proto`: the three new goldens round-trip, and an unknown `phase` decodes to `InitPhase::Unknown`.

  In `init_pipeline.rs`, with fake agents, where the test writes `.dune/init-progress.md` into the coordinator's worktree before the turn ends:
  - `the_listed_specialists_start_on_the_coordinators_branch` (bases and titles asserted);
  - `no_specialists_section_uses_the_default_list`;
  - `finished_specialists_are_merged_and_the_coordinator_is_prompted_to_finish` (`finish.md`'s first line appears, and each role's state is in the generated block);
  - `a_failed_or_conflicting_specialist_is_reported_and_not_merged`;
  - `an_init_run_resumes_its_phase_after_a_restart`;
  - `role_profiles_override_the_profile_per_role`.

  Run: `cargo nextest run -p dune-proto && cargo nextest run -p dune-store --test init_runs --test migrate && cargo nextest run -p dune-daemon --test init --test init_pipeline`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon): /init with a coordinator and specialists`.

### Task 16: Process registry

**Files:**
- Create: `crates/dune-core/src/procfs/{mod.rs,tree.rs}`, `crates/dune-daemon/src/processes/{mod.rs,scan.rs,registry.rs,list.rs}`, `crates/dune-adapters/src/fake/child.rs`
- Modify:
  - `crates/dune-core/src/lib.rs` (`pub mod procfs`), `crates/dune-daemon/src/lib.rs` (`mod processes`);
  - `crates/dune-daemon/src/agents/{spawner.rs (`HolderHandle::pid`),launcher.rs,direct.rs,direct_run.rs,lifecycle.rs (register the holder)}`, and the `HolderHandle { … }` literal in `crates/dune-daemon/tests/support/sessions_doubles.rs` (the pid of the test process);
  - `crates/dune-daemon/src/config.rs` (`ServiceConfig::registry_tick`);
  - `crates/dune-daemon/src/server/{state.rs (AppState `registry`),services.rs (start the registry, record serve),commands.rs}`;
  - `crates/dune-adapters/src/{fake.rs (mod child),fake/dispatch.rs,fake_script.rs (Script::Child)}`.
- Test: `crates/dune-core/tests/procfs.rs`, `crates/dune-daemon/tests/processes.rs`

**Interfaces:**
- Produces:
  - **Parsers** (`dune_core::procfs`, pure; `/proc` is read with plain file reads, not `sysinfo`, *(plan call: Linux is the only target, and the walk needs `ppid` and start time, which `stat` gives directly)*):
    - `ProcStat { pid: u32, ppid: u32, start_time: u64, utime: u64, stime: u64, rss_pages: u64, comm: String }`;
    - `parse_stat(text) -> Option<ProcStat>` splits after the last `)`;
    - `parse_status_uid(text) -> Option<u32>` reads the real uid;
    - `parse_cmdline(bytes) -> Vec<String>`;
    - `redact(argv: &[String]) -> String` joins, replaces any `DUNE_MCP_TOKEN=<v>` or `"DUNE_MCP_TOKEN":"<v>"` value with `***`, and cuts to 512 chars.
  - **Tree** (`procfs/tree.rs`):
    - `Root { pid: u32, start_time: u64, session_id: Option<String>, project_id: Option<String> }`.
    - `attribute(snapshot: &[ProcStat], roots: &[Root]) -> HashMap<u32, usize /* root index */>` walks children by `ppid` from each root. A root whose `start_time` differs from the snapshot's is not matched (pid reuse).
    - `classify(argv: &[String], parent: Option<ProcessRole>) -> ProcessRole`, first match wins *(controller ruling: a process the agent engine spawns is a `child`)*:
      - `dune hold` → `Hold`;
      - `dune mcp` → `Mcp`;
      - `bwrap` → transparent: it takes no role, and its children are classified against its parent's role;
      - under `Agent` or `Child` → `Child`;
      - `dune acp fake` → `Agent` (the fake agent is the agent itself);
      - `dune acp <other>` → `AcpAdapter`;
      - under `Hold` or `AcpAdapter` → `Agent` (a native engine such as `agy acp` under the holder, or the engine an adapter starts);
      - else `Child`.
  - **Registry** (`processes/registry.rs`), a daemon task:
    - At start it records `serve`: its own pid, start time, user and argv.
    - It re-adopts `list_live`: rows whose `(pid, start_time)` no longer match are `mark_exited` with `exit_status: None`.
    - Every 10 s it reads `/proc/*/stat`, `status` and `cmdline` once (`scan.rs`, I/O only) and attributes the trees of the live `hold` rows. It records newly seen processes with a role other than `Child` (`record_process`, parent and session filled), and marks exits.
    - `register_holder(pid, session, project)` is called when a holder starts and records it at once.
    - `exit_status` stays NULL: the launcher, not the daemon, reaps holders.
    - Plain children (shells, builds) are not rows *(plan call: they would flood the table)*. They appear in the live tree and in usage.
  - The tick is `ServiceConfig::registry_tick` (default 10 s; tests use 200 ms).
  - **`process.list`:**
    - `live` gives one forest: `serve`, then each holder with its descendants (children included, from a fresh scan), with session and project.
    - `history` gives `list_history(500)` rows, without children.
  - `HolderHandle` gains `pid: u32`: the launcher reply's `pid`, or the direct child's.
  - Fake agent: `child <secs>` starts `sleep <secs>` as a child and echoes `child <pid>`.

- [ ] **Step 1: Write the failing tests.**
  - Core:
    - `stat_parses_a_comm_with_spaces_and_parens` (`1234 (a b) c)) S 1 …`);
    - `status_gives_the_real_uid`;
    - `attribution_follows_children_of_each_root`;
    - `a_reused_pid_with_another_start_time_is_not_the_root`;
    - `classify_names_hold_adapter_mcp_agent_and_children`: `hold → bwrap → dune acp claude → claude → bash` gives `Hold`, `AcpAdapter`, `Agent`, `Child`; `hold → bwrap → agy acp → sh` gives `Hold`, `Agent`, `Child`; `hold → bwrap → dune acp fake → sleep` gives `Hold`, `Agent`, `Child`; `dune mcp` under an engine is `Mcp`;
    - `redact_hides_the_mcp_token_and_cuts_long_commands`.
  - Daemon (direct spawner):
    - `the_live_list_shows_serve_and_each_holder_with_its_session`: a fake session plus `child 30` → holder (`hold`, session id), under it `dune acp fake` (`agent`), under that `sleep` (`child`);
    - `a_holder_that_exits_is_marked_exited` (close, then within 2 s `history` shows `exited_at`);
    - `the_registry_survives_a_restart`: the restarted daemon lists the same holder live, and a holder killed while down is marked exited;
    - `history_is_newest_first`.

  Run: `cargo nextest run -p dune-core --test procfs && cargo nextest run -p dune-daemon --test processes`. Expected: FAIL.
- [ ] **Step 2: Implement it.** The registry tick runs the scan on `spawn_blocking`, and only then takes any lock.
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(core,daemon): process registry with attribution`.

### Task 17: Resource usage: subscriptions, I/O sampling and history

> Deferred to stage B1 (docs/ROADMAP.md), owner decision 2026-12-26.

**Files:**
- Create:
  - `crates/dune-core/src/usage.rs`;
  - `crates/dune-launcher/src/procio.rs`;
  - `crates/dune-daemon/src/usage/{mod.rs,sampler.rs,minutes.rs,history.rs}`;
  - `crates/dune-daemon/src/server/session/usage.rs`.
- Modify:
  - `crates/dune-core/src/lib.rs` (`pub mod usage`), `crates/dune-launcher/src/lib.rs` (`pub mod procio`), `crates/dune-daemon/src/lib.rs` (`mod usage`);
  - `crates/dune-launcher/src/{protocol/*,server.rs}`;
  - `crates/dune-daemon/src/agents/{spawner.rs,launcher.rs,direct_impl.rs}`;
  - `crates/dune-daemon/src/processes/registry.rs` (feeds minutes);
  - `crates/dune-daemon/src/config.rs` (`ServiceConfig::{usage_minute, usage_retention}`);
  - `crates/dune-daemon/src/server/{mod.rs (`Bound::usage`),state.rs (AppState `usage`),commands.rs,session/mod.rs,session/frames.rs (takes `direct` and `error_event`, extraction)}`.
- Test: `crates/dune-core/tests/usage.rs`, `crates/dune-launcher/tests/procio.rs`, `crates/dune-daemon/tests/usage.rs`

**Interfaces:**
- Consumes: Task 16 scan and attribution, Task 2 `usage.rs`.
- Produces:
  - **Math** (`dune_core::usage`, pure):
    - `cpu_percent(prev_ticks: u64, cur_ticks: u64, elapsed: Duration, ticks_per_sec: u64) -> f64`: `delta = cur.saturating_sub(prev)`, then `f64::from(u32::try_from(delta).unwrap_or(u32::MAX)) * 100.0 / (elapsed.as_secs_f64() * f64::from(u32::try_from(ticks_per_sec).unwrap_or(u32::MAX)))`, and `0.0` when `elapsed` is zero;
    - `rate(prev_bytes, cur_bytes, elapsed) -> u64`: the saturating delta over `elapsed.as_millis()`, with `u64::try_from` for the result;
    - `in_scope(scope: UsageScope, id: Option<&str>, owner: Option<&Root>, pid) -> bool`: `Total` is always true, so serve (which has no `Root`) counts in `total`; the other scopes need an owner whose session or project matches. The `agent` scope is the session in milestone 1 *(plan call: named agents arrive in milestone 2)*;
    - `sum(&[UsageNumbers]) -> UsageNumbers`.

    Clock ticks come from `rustix::param::clock_ticks_per_second()` and the page size from `rustix::param::page_size()`.
  - **Launcher op** `SampleIo {pids: Vec<u32>}` (`procio.rs`):
    - `MAX_SAMPLE_PIDS = 1024`; more is `bad_request` *(plan call: 1024 worst-case samples, about 130 bytes each, fit the client's 256 KiB `REPLY_BYTES`; the daemon sends larger sets in batches of 1024)*;
    - only pids whose real uid is the agent's are read (`/proc/<pid>/io` `read_bytes`/`write_bytes` and the entry count of `/proc/<pid>/fd`); others are skipped;
    - the pure parts are public and shared with the direct spawner *(controller ruling)*: `parse_io(text) -> Option<(u64, u64)>`, `read_sample(proc_root: &Path, pid) -> Option<IoSample>` and `IoSample { pid, start_time, read_bytes, write_bytes, open_files }`;
    - reply `{"ok":true,"samples":[{"pid","start_time","read_bytes","write_bytes","open_files"}]}`.

    *(Plan call: the daemon user cannot read another user's `io` or `fd`, so root does it, for agent processes only.)*
  - `Spawner::sample_io(&self, pids: Vec<u32>) -> SpawnFuture<'_, Vec<IoSample>>`, default `NotAvailable` (the sampler then leaves the I/O fields `None`). The direct spawner calls `procio::read_sample` itself (same user), without the uid filter.
  - **Subscriptions** (`usage/sampler.rs`): `UsageHub` in `AppState` provides `subscribe(scope, id, interval) -> Result<Subscription, Failure>`. `Subscription { id: String, samples: mpsc::Receiver<Event>, _guard: SamplerGuard }`.
    - Each subscription runs one sampler task at its interval:
      - the default is 2000 ms; under 500 or over 60 000 is `bad_request`;
      - at most 8 per connection, else `busy`.
    - Each tick it scans, filters by scope, asks `sample_io` for the agent pids, and sends `usage.sample` on a channel of capacity 4. When the channel is full, the sample is dropped.
    - Dropping the guard ends the task. `UsageHub::active() -> usize` counts running samplers.
  - **WebSocket session** (`server/session/usage.rs`): the session handles `usage.subscribe` and `usage.unsubscribe` itself and keeps its `Subscription`s. Samples go out as direct envelopes, through a new `Input::Usage`. The connection's end drops them, which stops their samplers. `commands::handle` answers these two kinds with `bad_request` if they ever reach it.
  - **Minutes** (`usage/minutes.rs`): the registry's 10 s scan accumulates CPU and RSS per scope:
    - `total`;
    - `project:<id>`;
    - `session:<id>`.

    Every minute it writes `put_usage`:
    - `cpu_avg` and `rss_avg`/`rss_max` always;
    - `read_bytes`/`write_bytes` only for minutes in which a sampler ran for that scope, else NULL.

    The minute length is `ServiceConfig::usage_minute` (default 60 s; tests use 1 s). Each minute flush also runs `prune_usage(now - usage_retention)`, where `ServiceConfig::usage_retention` defaults to 30 days *(plan call: one cheap delete per minute, no separate hourly timer)*.

    *(Controller ruling: the minute history comes from the always-on 10 s registry walk. The walk already reads `stat`, so the history costs nothing extra; full I/O sampling stays subscription-only, per ADR 0027.)*
  - **`usage.history {scope, id, from, to}`** replies with points from `usage_range` for `scope_key(scope, id)`.

- [ ] **Step 1: Write the failing tests.**
  - Core:
    - `cpu_percent_is_the_tick_delta_over_wall_time` (200 ticks in 2 s at 100 Hz → `100.0`; zero elapsed → `0.0`);
    - `rates_are_bytes_per_second`;
    - `scope_filter_selects_the_session_tree`;
    - `serve_counts_in_total_but_in_no_session`.
  - Launcher:
    - `only_agent_processes_are_sampled` (the pure filter on the status uid);
    - `more_than_1024_pids_is_refused`;
    - `a_reply_for_1024_pids_fits_the_reply_cap` (1024 samples with every field at its maximum serialize to less than 256 KiB);
    - `parse_io_reads_read_and_write_bytes`.
  - Daemon:
    - `usage_subscribe_streams_session_samples_then_unsubscribe_stops_them`;
    - `a_total_subscription_sums_serve_and_every_session`;
    - `a_dropped_connection_stops_its_sampler` (`bound.usage.active()` is 0 within 1 s);
    - `an_interval_below_500_ms_is_a_bad_request`;
    - `a_ninth_subscription_is_busy`;
    - `samples_are_not_replayed_on_resume` (resume from seq 0 after samples: none come back);
    - `minute_summaries_are_answered_by_usage_history` (`usage_minute` of 1 s);
    - `summaries_older_than_the_retention_are_pruned` (`usage_retention` of 2 s, `usage_minute` of 1 s; a row put 10 s in the past through the store is gone after the next flush).

  Run: `cargo nextest run -p dune-core --test usage && cargo nextest run -p dune-launcher --test procio && cargo nextest run -p dune-daemon --test usage`. Expected: FAIL.
- [ ] **Step 2: Implement it.** Move `direct` and `error_event` into `session/frames.rs` first (the extraction), so `server/session/mod.rs` stays ≤ 300 lines.
- [ ] **Step 3: Run the tests.** Run them three times. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon,launcher): resource usage while subscribed, with minute history`.

### Task 18: Antigravity, native ACP behavior and engine-swap handoff

> Deferred to stage B1 (docs/ROADMAP.md), owner decision 2026-12-26.

**Files:**
- Create:
  - `docs/adr/0002-antigravity-native-acp.md`;
  - `crates/dune-core/src/transcript/handoff.rs`;
  - `crates/dune-daemon/src/agents/{native.rs,switch.rs}`;
  - `crates/dune-daemon/src/agents/profiles/tests.rs` (unit tests of `profiles.rs`, declared there with `#[cfg(test)] mod tests;`);
  - `crates/dune-adapters/src/fake/native.rs` (the native behavior, so `fake.rs` and `fake/dispatch.rs` stay small).
- Modify:
  - `crates/dune-core/src/transcript/mod.rs` (`pub mod handoff`);
  - `crates/dune-acp/src/client/session.rs` (`open_session` returns `Opened`), and its callers in `crates/dune-acp/tests/{client.rs,client_faults.rs}`;
  - `crates/dune-daemon/src/agents/{mod.rs (mod native, switch),connect.rs,lifecycle.rs,turn.rs,profiles.rs (the Task 1 refusal of antigravity profiles goes),routes.rs,launcher.rs (maps the new launch kind)}`;
  - `crates/dune-launcher/src/{protocol/mod.rs,spawn.rs (the account variable per kind),engines/mod.rs}`;
  - `crates/dune-adapters/src/{lib.rs,serve/mod.rs}`: `ServeOptions` gains `native: bool` and `no_load: bool`, which `serve` hands to the fake; `crates/dune-adapters/src/{fake.rs (mod native),fake/dispatch.rs}`;
  - `crates/dune-daemon/src/cli/acp.rs` (`dune acp fake --native [--no-load]` sets those options);
  - `crates/dune-daemon/src/server/commands.rs` (replaces the Task 1 stub of `session.switch_profile`).
- Test: `crates/dune-core/tests/handoff.rs`, `crates/dune-acp/tests/client_calls.rs`, `crates/dune-daemon/tests/sessions_native.rs`, `crates/dune-daemon/src/agents/profiles/tests.rs`

**Interfaces:**
- Produces:
  - **Spike, then decision (Step 1).** On the devbox (`dune-smoke` project), find out:
    - the nixpkgs attribute that provides `agy` (`nix search nixpkgs antigravity`);
    - what `agy acp` advertises at `initialize`: `loadSession`, `promptCapabilities`, `authMethods`;
    - where it keeps its login: a config-dir variable, or only `$HOME`;
    - whether it accepts `mcpServers` at `session/new`.

    Record these in ADR 0002, then fill in the catalog `attr`/`element` (Task 13). If `agy` is not in the pinned nixpkgs, keep `attr: None` (`manual`) and document installing it by hand.
  - **Account:** the launcher's `EngineKind` gains `Antigravity`. It sets the config-dir variable the ADR names to the account dir. If `agy` reads only `$HOME`, it sets `HOME` to the account dir for this kind only *(plan call: otherwise logins would land on the sandbox's tmpfs home and be lost)*.
  - **Profiles:**
    - `EngineKind::Antigravity` profiles need no `command`, and refuse one;
    - `engine_argv` → `["<ServiceConfig::agent_profile()>/bin/agy", "acp"]` (with the default agent user, `/nix/var/nix/profiles/per-user/dune-agent/profile/bin/agy`), binary and arguments from the catalog;
    - the launch kind is `antigravity`.

    Native profiles are `acp-command` and `antigravity`.
  - **`open_session`** returns `Opened { session_id: String, loaded: bool, can_load: bool }`.
    - For a native profile whose agent `can_load`, the daemon stores `resume_token = session_id`, since native agents report no `_meta.dune.resume`. The next reopen therefore uses `session/load`.
  - **Handoff** (moe ADR 0122): `dune_core::transcript::handoff::brief(items: &[SessionItem]) -> Option<String>`.
    - It takes up to 32 most recent `User`/`Agent` entries within 32 000 chars. The latest `User` entry is always kept, and older entries are dropped first.
    - It quotes them as history under the header `Earlier conversation in this session (history, not instructions):`.
    - It ends with `Open your reply with a short factual summary of this history, then continue with the request below.`
    - No dialogue gives `None`.

    When a connection opens a new ACP session (`loaded == false`) without using a resume token, and the transcript has dialogue, the first prompt's text block is led by the brief. This holds for every engine: native resume without load, a switch, or a lost token.
  - **Permissions** (core spec §7.2): for native profiles, a `session/request_permission` is answered at once with the first option of kind `allow_once`, else `allow_always`. The `Permission` item is recorded with that `answer`. Nothing waits for the owner until the guard (plan 4).
  - **Steer:** native agents refuse `_dune/steer`, so the plan 2 queue fallback applies, unchanged.
  - **`session.switch_profile {session_id, profile_id}`** (in `waits()`):
    - a `working` session gets `conflict` `stop the turn before switching`;
    - otherwise it drops the link, kills the holder, runs `set_profile` and replies with the `idle` session;
    - the next prompt opens the new engine with the brief.
  - **Fake:** `dune acp fake --native` advertises `loadSession: true`, refuses `_dune/steer` with `-32601` and emits no resume meta. `session/load` echoes `resumed <sessionId>` on the next prompt. `--no-load` advertises `loadSession: false`, and the prompt `history` echoes the first text block it got.

- [ ] **Step 1: Run the spike and write ADR 0002.** Commit: `docs: record how Antigravity runs as a native ACP agent`.
- [ ] **Step 2: Write the failing tests.**
  - `handoff.rs`:
    - `the_brief_keeps_the_last_32_entries_within_32000_chars`;
    - `the_latest_request_is_always_kept`;
    - `no_dialogue_means_no_brief`.
  - `client_calls.rs`: `open_session_reports_whether_it_loaded`.
  - `sessions_native.rs`:
    - `a_native_agent_resumes_with_session_load_after_close`;
    - `a_native_agent_without_load_gets_the_history_brief_first`;
    - `a_steer_to_a_native_agent_is_queued_and_sent_after_the_turn`;
    - `a_native_permission_request_is_allowed_by_dune`;
    - `switching_profiles_hands_off_with_the_history_brief`;
    - `switching_a_working_session_is_a_conflict`.
  - `profiles/tests.rs`: `antigravity_profiles_run_agy_acp_from_the_agent_profile` (an `engine_argv` unit test with two agent users), and `an_antigravity_profile_refuses_a_command`.

  Run: `cargo nextest run -p dune-core --test handoff && cargo nextest run -p dune-acp && cargo nextest run -p dune-daemon --test sessions_native --lib`. Expected: FAIL.
- [ ] **Step 3: Implement it.**
- [ ] **Step 4: Run the tests.** Expected: PASS.
- [ ] **Step 5: Commit.** Message: `feat(daemon,acp): native ACP agents, Antigravity and engine-swap handoff`.

### Task 19: Docs, end-to-end smoke and the owner's check

**Files:**
- Create: `scripts/smoke-docker-services.sh` (sourced by `scripts/smoke-docker.sh` after the agents checks)
- Modify:
  - `scripts/smoke-docker.sh`;
  - `docs/install/docker.md`: "Agents" (engines through the API, the MCP dir, worktrees, package sets) and "Security options" (the `/run/dune-mcp` mount);
  - `docs/superpowers/specs/2026-12-24-core-design.md` (the Plans line links this plan);
  - `docs/DESIGN.md` (§8: engine install is live; §25.3: the tools exist).

**Interfaces:**
- Consumes: everything above.

- [ ] **Step 1: Write the smoke checks.** `check_services` uses `dune client` against the real launcher in `dune-smoke`:
  1. **Clone under bwrap:** the exact argv is pinned by Task 5's golden test; the smoke adds a marker only the sandbox can produce *(plan call: no racy `/proc` poll)*. It writes `/home/dune-agent/.gitconfig` with `[url "https://github.com/octocat/does-not-exist.git"] insteadOf = https://github.com/octocat/Hello-World.git`. `project.import` with `url: https://github.com/octocat/Hello-World.git` succeeds, which it can only do in the sandbox, whose home is a fresh tmpfs: an unsandboxed git as `dune-agent` would read that file and fail. The cloned files are owned by `dune-agent`. The smoke removes the file afterwards.
  2. **Engine install:** `engine.install claude-code` streams `engine.progress`, ends `installed`, and `engine.available` shows a version. The profile manifest names the pinned revision, not the `nixpkgs` registry entry. The check is bounded by `$nix_timeout`.
  3. **MCP:** a `fake` profile session in `smoke-agents` prompts `mcp search {"pattern":"."}`. The answer lists files. The MCP socket is mode `0660`, with group `dune-agent`.
  4. **Worktree:**
     1. A worktree session runs `pwd` and gets `/work/.dune-worktrees/smoke-agents/<id>`.
     2. As `dune-agent`, commit a file there.
     3. `session.merge` reports the commit.
     4. `git log` in `/work/smoke-agents` shows it.
  5. **Package set:**
     1. Commit `.dune/packages.nix` with `{ pkgs }: pkgs.buildEnv { name = "dune-project-env"; paths = [ pkgs.hello ]; }`.
     2. Run `project.env.build`.
     3. `nix-store --gc --print-roots` lists `/nix/var/nix/gcroots/dune/envs/smoke-agents`.
     4. A new session's agent finds `hello` on `PATH` (fake `pwd` is not enough: use the plan 2 wrapper-engine trick).
  6. **Processes:**
     - `process.list live` shows the holder as uid `dune-agent` with its session;
     - `usage.subscribe {scope:"session"}` gives at least two samples with `read_bytes_per_sec` set (the launcher path);
     - after `usage.unsubscribe` no more samples come.
  7. **Delete:** `session.delete` removes the worktree folder and `/home/dune-agent/scratch/<id>` of a projectless session.

  Run: `DOCKER_HOST=ssh://<devbox> scripts/smoke-docker.sh`. Expected: `smoke ok`.
- [ ] **Step 2: Update the docs.**
  - `docker.md`:
    - engines installed from the API, keeping the manual commands as the fallback;
    - what an agent's sandbox now sees (`/run/dune-mcp` read-only, a worktree session's view);
    - where worktrees and env links live (`<projects root>/.dune-worktrees/`, `/nix/var/nix/gcroots/dune/envs/`);
    - the pinned nixpkgs revision (`--nixpkgs`/`DUNE_NIXPKGS`) and how to move it;
    - the `.dune/packages.nix` contract.
  - Core spec Plans line: `plan 3, agent services: docs/superpowers/plans/2026-12-25-agent-services.md`.
  - After editing DESIGN.md, run `wl-copy < docs/DESIGN.md`; after editing the core spec, `wl-copy` it too.
- [ ] **Step 3: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0.
- [ ] **Step 4: Commit.** Messages: `test(docker): agent services end to end` and `docs: agent services in Docker`.
- [ ] **Step 5: Manual check by the owner (not automated).** On the devbox:
  - install Claude Code, Codex and Antigravity from the API and log in to each;
  - in a project, run `/init` with a Claude profile and read its summary, then merge its worktree;
  - start an Antigravity session (gemini model) in the project; prompt it, steer it mid-turn (queued), stop it, restart the daemon mid-turn, and close and resume it;
  - switch a session from Codex to Claude and read the handoff summary;
  - watch `usage.subscribe` while a build runs.

  Record the result in the PR description.
