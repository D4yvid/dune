# Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Rust workspace with the full quality gate, the versioned wire protocol with generated TypeScript types, the SQLite store, a `dune serve` daemon with authentication, an event hub with resume and a fixtures mode the frontend track can build against, packaged as a Nix-based Docker image the owner runs on his devbox.

**Architecture:** Three crates: `dune-proto` (serde types for the wire and the domain shapes the v9 screens need, plus TS generation), `dune-store` (SQLite: one writer thread, read-only readers, migrations gated by `user_version`), `dune-daemon` (the `dune` binary: CLI, HTTP + WebSocket server on axum, auth, event hub, fixtures). This is plan 1 of 3 for milestone 1; plan 2 adds agents (ACP, holders, adapters, sessions, process registry) and plan 3 adds machines (`dune node`, PTY tasks, machine API, environment history, guard).

**Tech Stack:** Rust (edition 2024, stable), tokio, axum (with `ws`), serde / serde_json, ts-rs, rusqlite (`bundled`), argon2, clap, directories, tracing, thiserror, proptest, tokio-tungstenite (tests), cargo-nextest, cargo-machete, jscpd (via bun), bun + TypeScript (type-check of generated bindings).

**Spec:** `docs/superpowers/specs/2026-12-24-core-design.md` (§2, §4, §5, §6, §7.5, §8) and the system design `docs/DESIGN.md` (§5, §12.1, §20, §21, §25.1).

## Global Constraints

- English only: code, identifiers, comments, docs, commit messages, file and folder names.
- License: AGPL-3.0-only (`LICENSE` with the full text; `license = "AGPL-3.0-only"` in every crate).
- Conventional Commits for every commit (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`, `ci:`, optional scope).
- GitFlow: work on `feature/foundation` branched from `master`; merge into `master` by pull request only with the owner's permission. Never commit to `main` or `master` directly.
- Every source file ≤ 300 lines. Function cognitive complexity ≤ 15.
- No `unwrap()` / `expect()` outside tests. No `as` casts (use `From`/`TryFrom`). `unsafe` is forbidden.
- Readability rule (reviewer checklist, not machine-checked in Rust): a blank line before `return` and before/after `if` blocks, after multi-line `let` statements.
- TDD: every behavior starts with a failing test.
- Wire: JSON in WebSocket **text** frames for messages; **binary** frames for streams (`0x02`, stream `u32` BE, seq `u32` BE, payload). Additive versioning: unknown fields ignored, unknown event types decode to `Event::Unknown`, unknown commands answered `unknown_command`. Envelope version frozen at `v = 1`. `PROTOCOL_MIN = 1`, `PROTOCOL_MAX = 1`.
- TypeScript types are generated from `dune-proto` into `web/src/lib/proto/` and committed; CI fails if they are out of date.
- Single-user: one owner account; no tenant columns.
- Targets: Linux x86-64 and aarch64 (CI runs both).

## Review Focus

1. A client sends a text frame that is not valid JSON, or a frame over the size limit (1 MiB): invalid JSON gets an `error` envelope `bad_request` and the connection stays open; an oversized frame closes the connection with WebSocket code 1009. (Task 6.)
2. A client resumes from a sequence older than the ring or ahead of the head: it gets `Resync { head_seq }` instead of a silent gap. (Task 5.)
3. A device is revoked while its WebSocket is open: that connection closes at once, not only future logins. (Task 6.)
4. The daemon starts on a database whose `user_version` is newer than it knows: it refuses to start with a clear message and leaves the file untouched. (Task 4.)
5. Repeated wrong passwords: after 5 failed logins within 60 seconds from one IP, further attempts get HTTP 429 with error code `rate_limited` for the rest of that window. (Task 6.)

---

### Task 1: Workspace and quality gate

**Files:**
- Create: `Cargo.toml` (workspace), `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `.cargo/config.toml`
- Create: `crates/dune-proto/Cargo.toml`, `crates/dune-proto/src/lib.rs`
- Create: `crates/dune-store/Cargo.toml`, `crates/dune-store/src/lib.rs`
- Create: `crates/dune-daemon/Cargo.toml`, `crates/dune-daemon/src/main.rs`
- Create: `scripts/verify.sh`, `scripts/check-file-length.sh`, `scripts/check-commits.sh`
- Create: `.github/workflows/ci.yml`, `.jscpd.json`
- Create: `LICENSE`, `NOTICE`, `README.md`, `AGENTS.md`, `CLAUDE.md`
- Modify: `shell.nix`, `.gitignore`

**Interfaces:**
- Produces: `scripts/verify.sh` (the single verification command every later task runs before committing); crates `dune-proto`, `dune-store`, `dune-daemon` (binary name `dune`).

- [ ] **Step 1: Create the branch**

Run: `git switch master && git pull && git switch -c feature/foundation` (if the design branch `feature/core-design` is not merged yet, branch from it instead).
Expected: on `feature/foundation`.

- [ ] **Step 2: Write the workspace config**

- `Cargo.toml`: `[workspace] resolver = "3"`, `members = ["crates/*"]`; `[workspace.package] edition = "2024"`, `license = "AGPL-3.0-only"`, `version = "0.1.0"`; `[workspace.lints.rust] unsafe_code = "forbid"`; `[workspace.lints.clippy] unwrap_used = "deny"`, `expect_used = "deny"`, `as_conversions = "deny"`, `cognitive_complexity = "deny"`, `dbg_macro = "deny"`, `todo = "deny"`; every crate has `[lints] workspace = true`.
- `clippy.toml`: `cognitive-complexity-threshold = 15`, `allow-unwrap-in-tests = true`, `allow-expect-in-tests = true`.
- `rustfmt.toml`: `max_width = 100`, `edition = "2024"`, `newline_style = "Unix"`, `use_field_init_shorthand = true`.
- `rust-toolchain.toml`: `channel = "stable"`, components `rustfmt`, `clippy`.
- `shell.nix`: keep `claude-code`; add `rustup`, `cargo-nextest`, `cargo-machete`, `bun`, `sqlite`, `pkg-config`, `git`.
- `.gitignore`: add `target/`, `web/node_modules/`.

- [ ] **Step 3: Write the check scripts**

- `scripts/check-file-length.sh`: fails (exit 1) listing every tracked `*.rs`, `*.ts`, `*.svelte`, `*.sh` file over 300 lines (`git ls-files` + `wc -l`), excluding `web/src/lib/proto/**` (generated) and `crates/*/tests/golden/**`.
- `scripts/check-commits.sh <base>`: fails listing every commit in `<base>..HEAD` whose subject does not match `^(feat|fix|chore|docs|refactor|test|ci|perf|build)(\([a-z0-9-]+\))?!?: .+`.
- `scripts/verify.sh`: `set -euo pipefail`, runs in order: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `scripts/check-file-length.sh`; `cargo machete`; `bunx jscpd` (config `.jscpd.json`: `minLines 10`, `minTokens 70`, `path ["crates", "web/src"]`, ignore `**/target/**`, `**/proto/**`, `**/golden/**`, threshold 0); `cargo nextest run --workspace`; then, if `web/package.json` exists, `(cd web && bun install --frozen-lockfile && bun run typecheck)`.

- [ ] **Step 4: Prove the gate catches violations**

Temporarily add `fn f() -> u8 { Some(1).unwrap() }` to `crates/dune-proto/src/lib.rs`.
Run: `scripts/verify.sh`
Expected: FAIL at clippy with `unwrap_used`. Remove the line. Temporarily create a 301-line `crates/dune-proto/src/long.rs`; run `scripts/check-file-length.sh`; expected FAIL naming `long.rs`. Delete it.

- [ ] **Step 5: Docs and CI**

- `LICENSE`: full AGPL-3.0 text. `NOTICE`: "dune reuses code from moe (https://github.com/ry-diffusion/moe), AGPL-3.0-only." plus the license line.
- `README.md`: what dune is (two paragraphs from spec Part I §1), how to build (`nix-shell`, `scripts/verify.sh`, `cargo run -p dune-daemon -- serve`), license.
- `AGENTS.md` and `CLAUDE.md` (same content): the Global Constraints above as numbered rules in Simplified Technical English, plus "Run `scripts/verify.sh` before every commit".
- `.github/workflows/ci.yml`: on `pull_request` and push to `main`/`master`; matrix `ubuntu-latest` and `ubuntu-24.04-arm`; steps: checkout (fetch-depth 0), install Rust stable with rustfmt/clippy, install `cargo-nextest` and `cargo-machete` (taiki-e/install-action), setup bun, `scripts/verify.sh`, and on pull requests `scripts/check-commits.sh origin/${{ github.base_ref }}`.

- [ ] **Step 6: Run the gate**

Run: `scripts/verify.sh`
Expected: PASS (empty crates, no tests yet; nextest reports 0 tests).

- [ ] **Step 7: Commit**

```bash
git add -A && git commit -m "chore: set up workspace and quality gate"
```

---

### Task 2: Wire envelope, handshake and lenient decoding

**Files:**
- Create: `crates/dune-proto/src/envelope.rs`, `handshake.rs`, `command.rs`, `reply.rs`, `event.rs`, `error.rs`, `stream.rs`, `wire.rs`
- Modify: `crates/dune-proto/src/lib.rs`
- Test: `crates/dune-proto/tests/lenient.rs`, `crates/dune-proto/tests/golden.rs`, `crates/dune-proto/tests/prop.rs`, `crates/dune-proto/tests/golden/v1/*.json`

**Interfaces:**
- Produces:
  - `pub const PROTOCOL_MIN: u32 = 1; pub const PROTOCOL_MAX: u32 = 1; pub const ENVELOPE_VERSION: u32 = 1;`
  - `pub struct Hello { pub protocol: u32, pub client: String, pub resume_from: Option<u64> }` (JSON `{"type":"hello",...}`)
  - `pub struct Welcome { pub protocol_min: u32, pub protocol_max: u32, pub head_seq: u64, pub server_version: String, pub fixtures: bool }`
  - `pub struct CommandFrame { pub id: String, pub command: Command }` (JSON `{"type":"command","id":"c1","command":{"kind":"device.list"}}`)
  - `pub enum Command` — `#[serde(tag = "kind")]`, variants in this task: `DeviceList` (`"device.list"`), `DeviceRevoke { device_id: String }` (`"device.revoke"`), `Ping` (`"ping"`), plus `#[serde(other)] Unknown`.
  - `pub struct Envelope { pub v: u32, pub seq: u64, pub ts: u64, #[serde(flatten)] pub event: Event }` — `ts` is unix milliseconds.
  - `pub enum Event` — `#[serde(tag = "type", content = "data")]`: `Result(ResultData)` (`"result"`), `Error(ErrorData)` (`"error"`), `Resync { head_seq: u64 }` (`"resync"`), `Unknown` (any other `type`; keeps nothing but must not fail).
  - `pub struct ResultData { pub id: String, pub reply: Reply }`; `pub enum Reply` `#[serde(tag = "kind")]`: `DeviceList { devices: Vec<Device> }`, `Ok` (`"ok"`), `Pong`, `#[serde(other)] Unknown`.
  - `pub struct ErrorData { pub id: Option<String>, pub code: ErrorCode, pub message: String }`; `pub enum ErrorCode` `#[serde(rename_all = "snake_case")]`: `BadRequest, UnknownCommand, Unauthorized, NotAvailable, UnsupportedProtocol, RateLimited, Internal`, `#[serde(other)] Unknown`.
  - `pub enum ClientFrame { Hello(Hello), Command(CommandFrame) }` `#[serde(tag = "type")]`.
  - `pub fn decode_client(text: &str) -> Result<ClientFrame, WireError>`; `pub fn encode_envelope(env: &Envelope) -> String`. (Later replaced by `pub fn try_encode_envelope(env: &Envelope) -> Result<String, WireError>`; `encode_envelope` was removed so encode errors cannot be swallowed.)
  - `pub struct StreamFrame { pub stream: u32, pub seq: u32, pub payload: Vec<u8> }`; `pub fn encode_stream(f: &StreamFrame) -> Vec<u8>`; `pub fn decode_stream(bytes: &[u8]) -> Result<StreamFrame, WireError>` (first byte must be `0x02`; header 9 bytes).
  - `pub enum WireError { InvalidJson(String), UnknownFrameType(String), BadStreamHeader }` (thiserror).
  - `pub struct Device { pub id: String, pub name: String, pub created_at: u64, pub last_seen: Option<u64> }` (in `model/device.rs`, created here).

- [ ] **Step 1: Write the failing lenient-decoding tests** in `tests/lenient.rs`:
  - `unknown_fields_are_ignored`: `decode_client(r#"{"type":"hello","protocol":1,"client":"t","resume_from":null,"extra":5}"#)` is `Ok(ClientFrame::Hello(..))` with `protocol == 1`.
  - `unknown_command_kind_decodes_to_unknown`: a command frame with `"kind":"nope.nope"` decodes with `command == Command::Unknown`.
  - `unknown_event_type_decodes_to_unknown`: `serde_json::from_str::<Envelope>(r#"{"v":1,"seq":3,"ts":1,"type":"future.thing","data":{"a":1}}"#)` is `Ok` with `event == Event::Unknown` and `seq == 3`.
  - `invalid_json_is_an_error`: `decode_client("{nope")` is `Err(WireError::InvalidJson(_))`.
  - `stream_frame_roundtrip`: encode `{stream: 7, seq: 42, payload: b"abc"}` then decode equals the input; encoded bytes start `[0x02, 0,0,0,7, 0,0,0,42]`.
  - `stream_frame_rejects_wrong_kind_and_short_header`: `decode_stream(&[0x01; 9])` and `decode_stream(&[0x02, 0, 0])` are `Err(WireError::BadStreamHeader)`.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo nextest run -p dune-proto`
Expected: FAIL (types not defined).

- [ ] **Step 3: Implement the types listed in Interfaces** across the files named, one concern per file.

- [ ] **Step 4: Golden fixtures** — `tests/golden.rs` with one test per file in `tests/golden/v1/` (`hello.json`, `welcome.json`, `command-device-list.json`, `result-device-list.json`, `error-unknown-command.json`, `resync.json`): each test decodes the file, re-encodes it, and asserts the re-encoded JSON value equals the file's JSON value (compare `serde_json::Value`, not strings).

- [ ] **Step 5: Property tests** in `tests/prop.rs` (proptest):
  - `decode_client_never_panics(s in ".*")`: `let _ = decode_client(&s);`
  - `decode_stream_never_panics(b in proptest::collection::vec(any::<u8>(), 0..64))`.
  - `stream_roundtrip(stream: u32, seq: u32, payload in vec(any::<u8>(), 0..256))`.

- [ ] **Step 6: Run tests and the gate**

Run: `scripts/verify.sh`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add -A && git commit -m "feat(proto): add wire envelope, handshake and lenient decoding"
```

---

### Task 3: Domain shapes for the frontend and TypeScript generation

**Files:**
- Create: `crates/dune-proto/src/model/mod.rs`, `project.rs`, `team.rs`, `channel.rs`, `inbox.rs`, `work_item.rs`, `machine.rs`
- Modify: `crates/dune-proto/src/command.rs`, `reply.rs`, `event.rs`, `lib.rs`
- Create: `web/package.json`, `web/tsconfig.json`, `web/bun.lock`, `web/src/lib/proto/` (generated)
- Test: `crates/dune-proto/tests/export_ts.rs`, `crates/dune-proto/tests/golden/v1/*.json` (new fixtures)

**Interfaces:**
- Consumes: Task 2 types.
- Produces (all `#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]`, `#[ts(export)]`, fields `snake_case`):
  - `Project { id, name, icon: Option<String>, pending_for_owner: u32, agents_working: u32 }`
  - `Team { id, project_id, name, icon: String, lead: String, members: Vec<String> }`
  - `AgentStatus` enum `idle | working | waiting_owner | error`; `Agent { name, team_id, role, engine: String, model: String, status: AgentStatus, activity: Option<String>, machine: Option<String>, picture: Option<String>, memory_lessons: u32 }`
  - `Thread { id, project_id, title, kind: ThreadKind (feature | work_item | direct), parent: Option<String>, participants: Vec<String> }`
  - `MessagePart` enum `#[serde(tag = "kind")]`: `Text { text }`, `Mention { agent }`, `TeamMention { team }`, `ToolCall { name, summary, status: ToolStatus (running | done | failed) }`, `Approval { title, summary, doc: Option<String> }`
  - `Message { id, thread_id, author: String, at: u64, parts: Vec<MessagePart>, seen_by: Vec<String> }`
  - `InboxKind` enum `plan | deploy | merge | question | permission`; `InboxItem { id, project_id, kind, title, summary, thread_id, message_id, created_at }` (no approve/deny fields: approvals happen in the thread)
  - `WorkItemKind` enum `feature | task | bug | finding | chore`; `WorkItemState` enum `backlog | ready | in_progress | review | done | blocked`; `WorkItem { id, project_id, title, kind, state, priority: u8, severity: Option<String>, creator, assignee: Option<String>, team_id: Option<String>, depends_on: Vec<String>, thread_id: Option<String> }`
  - `MachineKind` enum `node | ssh`; `MachineUsage { cpu_pct: f32, mem_pct: f32, disk_pct: f32 }`; `Machine { id, name, kind, online: bool, version: Option<String>, usage: Option<MachineUsage>, used_by: Vec<String> }`
  - New `Command` variants: `ProjectList` (`project.list`), `TeamList { project_id }` (`team.list`, replies teams and agents), `ThreadList { project_id }`, `ThreadMessages { thread_id, before: Option<String>, limit: u32 }`, `InboxList`, `WorkItemList { project_id }`, `MachineList`.
  - Matching `Reply` variants: `ProjectList { projects }`, `TeamList { teams, agents }`, `ThreadList { threads }`, `ThreadMessages { messages, has_more: bool }`, `InboxList { items }`, `WorkItemList { items }`, `MachineList { machines }`.
  - New `Event` variants: `MessagePosted(Message)` (`message.posted`), `MessageSeen { message_id, agent }` (`message.seen`), `AgentUpdated(Agent)` (`agent.updated`), `InboxUpdated { items }` (`inbox.updated`), `WorkItemUpdated(WorkItem)` (`work_item.updated`), `MachineUpdated(Machine)` (`machine.updated`).
  - `web/package.json` script `typecheck` = `tsc --noEmit -p tsconfig.json`.

- [ ] **Step 1: Write failing golden tests** for one fixture per new command, reply and event (`command-team-list.json`, `result-team-list.json`, `event-message-posted.json` with a `Mention` and an `Approval` part, `event-work-item-updated.json`, `event-machine-updated.json`, `result-inbox-list.json`), same decode → encode → equal-value assertion as Task 2.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo nextest run -p dune-proto`
Expected: FAIL.

- [ ] **Step 3: Implement the shapes and variants** listed in Interfaces, one file per domain area under `model/`.

- [ ] **Step 4: TS export test** in `tests/export_ts.rs`: `export_bindings` calls ts-rs export for every exported type into `web/src/lib/proto/` (set `TS_RS_EXPORT_DIR` via `.cargo/config.toml` `[env]` to `{ value = "web/src/lib/proto", relative = true }`) and writes `web/src/lib/proto/index.ts` re-exporting all of them.

- [ ] **Step 5: Type-check the bindings**

Create `web/package.json` (`"private": true`, devDependency `typescript`) and `web/tsconfig.json` (`strict: true`, `noEmit`, `include: ["src/lib/proto/**/*.ts"]`); run `cd web && bun install`.
Run: `cargo nextest run -p dune-proto -E 'test(export_bindings)' && cd web && bun run typecheck`
Expected: PASS.

- [ ] **Step 6: Stale-bindings check in the gate**

Add to `scripts/verify.sh`, after the tests: `git diff --exit-code -- web/src/lib/proto` (fails if generated bindings were not committed).
Run: `scripts/verify.sh`
Expected: PASS after `git add web/src/lib/proto`.

- [ ] **Step 7: Commit**

```bash
git add -A && git commit -m "feat(proto): add frontend domain shapes and generate TypeScript types"
```

---

### Task 4: SQLite store

**Files:**
- Create: `crates/dune-store/src/writer.rs`, `reader.rs`, `migrate.rs`, `devices.rs`, `owner.rs`, `error.rs`, `migrations/0001_init.sql`
- Modify: `crates/dune-store/src/lib.rs`
- Test: `crates/dune-store/tests/migrate.rs`, `crates/dune-store/tests/devices.rs`

**Interfaces:**
- Produces:
  - `pub struct Store` with `pub fn open(path: &Path) -> Result<Store, StoreError>` (creates the file, takes an exclusive lock file `<path>.lock` held for the Store's life, runs migrations, starts the writer thread), `pub fn reader(&self) -> Result<Reader, StoreError>` (read-only connection), `pub async fn write<T, F>(&self, f: F) -> Result<T, StoreError> where F: FnOnce(&rusqlite::Transaction) -> Result<T, StoreError> + Send + 'static, T: Send + 'static` (runs `f` on the writer thread inside one transaction).
  - `pub const SCHEMA_VERSION: u32 = 1;`
  - `pub enum StoreError { Sqlite(rusqlite::Error), Io(std::io::Error), SchemaTooNew { found: u32, supported: u32 }, Locked, WriterGone, NotFound }`.
  - Schema `0001_init.sql`: `owner(id INTEGER PRIMARY KEY CHECK (id = 1), password_hash TEXT NOT NULL, updated_at INTEGER NOT NULL)`; `devices(id TEXT PRIMARY KEY, name TEXT NOT NULL, token_hash TEXT NOT NULL UNIQUE, created_at INTEGER NOT NULL, last_seen INTEGER, revoked_at INTEGER)`.
  - `owner.rs`: `pub fn set_password_hash(tx, hash: &str, now: u64)`, `pub fn password_hash(conn) -> Result<Option<String>, StoreError>`.
  - `devices.rs`: `pub fn insert_device(tx, id, name, token_hash, now)`, `pub fn device_by_token_hash(conn, token_hash) -> Result<Option<DeviceRow>, StoreError>` (ignores revoked), `pub fn list_devices(conn) -> Result<Vec<DeviceRow>, StoreError>` (not revoked), `pub fn revoke_device(tx, id, now) -> Result<(), StoreError>` (`NotFound` if missing), `pub fn touch_device(tx, id, now)`; `pub struct DeviceRow { id, name, created_at, last_seen: Option<u64> }`.

- [ ] **Step 1: Write the failing migration tests** in `tests/migrate.rs` (use `tempfile`):
  - `fresh_database_reaches_schema_version`: after `Store::open`, `PRAGMA user_version` equals `SCHEMA_VERSION`.
  - `reopen_is_idempotent`: open, drop, open again succeeds and the version is unchanged.
  - `newer_schema_refuses_to_open_and_leaves_file_untouched`: create a DB with `PRAGMA user_version = 99`; record its bytes; `Store::open` returns `Err(StoreError::SchemaTooNew { found: 99, supported: 1 })`; file bytes unchanged.
  - `second_open_on_same_path_is_locked`: while one `Store` is alive, a second `Store::open` returns `Err(StoreError::Locked)`.
  - `backup_taken_before_migrating_existing_db`: open a DB at version 0 that has a dummy table; after `Store::open`, `<path>.bak-v0` exists.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo nextest run -p dune-store`
Expected: FAIL.

- [ ] **Step 3: Implement `Store`, `migrate.rs` and `writer.rs`**: migrations are `include_str!` SQL files applied in order inside one transaction each, `user_version` bumped per file; before migrating a non-empty DB, copy it to `<path>.bak-v<old>`; WAL mode; the writer thread owns the only read-write connection and receives boxed closures over a `std::sync::mpsc` channel, replying through `tokio::sync::oneshot`; lock file via `fs4` `try_lock_exclusive`.

- [ ] **Step 4: Write the failing device tests** in `tests/devices.rs`: insert → `device_by_token_hash` finds it; revoke → lookup returns `None` and `list_devices` excludes it; `revoke_device` on a missing id → `Err(StoreError::NotFound)`; `set_password_hash` twice keeps one row with the last hash.

- [ ] **Step 5: Implement `devices.rs` and `owner.rs`**, then run:

Run: `scripts/verify.sh`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "feat(store): add sqlite store with gated migrations and devices"
```

---

### Task 5: Event hub with resume

**Files:**
- Create: `crates/dune-daemon/src/hub.rs`
- Create: `crates/dune-daemon/src/lib.rs` (library target exposing `hub`, so integration tests can use it)
- Test: `crates/dune-daemon/tests/hub.rs`

**Interfaces:**
- Consumes: `dune_proto::{Envelope, Event}`.
- Produces:
  - `pub struct Hub` (cheap `Clone`, `Arc` inside) with `pub fn new(capacity: usize) -> Hub` (default capacity constant `pub const DEFAULT_RING: usize = 4096`), `pub fn publish(&self, event: Event) -> Envelope` (assigns the next `seq` starting at 1, `ts` = now ms, stores in the ring, broadcasts), `pub fn head_seq(&self) -> u64`, `pub fn subscribe(&self, resume_from: Option<u64>) -> Subscription`.
  - `pub struct Subscription { pub backlog: Backlog, pub live: tokio::sync::broadcast::Receiver<Envelope> }`; `pub enum Backlog { Replay(Vec<Envelope>), Resync { head_seq: u64 } }`.
  - Rule: `resume_from = None` → `Replay(vec![])`; `Some(s)` with `s == head` → empty replay; `oldest_in_ring - 1 <= s < head` → replay of every envelope with `seq > s`; `s > head` or `s < oldest_in_ring - 1` → `Resync { head_seq }`. The broadcast receiver is created before the backlog is read so no event falls between them; callers drop live envelopes with `seq <=` the last replayed one.

- [ ] **Step 1: Write the failing tests** in `tests/hub.rs`:
  - `seq_starts_at_one_and_increments`: three publishes return seq 1, 2, 3; `head_seq() == 3`.
  - `resume_replays_missed_events`: publish 5; `subscribe(Some(2))` backlog is `Replay` with seqs `[3, 4, 5]`.
  - `resume_at_head_replays_nothing`.
  - `resume_older_than_ring_resyncs`: capacity 4, publish 10, `subscribe(Some(2))` → `Resync { head_seq: 10 }`.
  - `resume_ahead_of_head_resyncs`: publish 3, `subscribe(Some(50))` → `Resync { head_seq: 3 }`.
  - `live_receives_after_subscribe`: subscribe, publish, `live.recv().await` yields that seq.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo nextest run -p dune-daemon`
Expected: FAIL.

- [ ] **Step 3: Implement `Hub`** with a `Mutex<VecDeque<Envelope>>` ring and a `tokio::sync::broadcast` channel (capacity = ring capacity).

- [ ] **Step 4: Run the gate**

Run: `scripts/verify.sh`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "feat(daemon): add event hub with sequence resume"
```

---

### Task 6: `dune serve` with authentication and the WebSocket API

**Files:**
- Create: `crates/dune-daemon/src/cli.rs`, `config.rs`, `auth.rs`, `rate_limit.rs`, `server/mod.rs`, `server/http.rs`, `server/ws.rs`, `server/commands.rs`, `server/connections.rs`
- Modify: `crates/dune-daemon/src/main.rs`, `lib.rs`
- Test: `crates/dune-daemon/tests/auth.rs`, `crates/dune-daemon/tests/ws.rs`, `crates/dune-daemon/tests/support/mod.rs`

**Interfaces:**
- Consumes: `Store` (Task 4), `Hub` (Task 5), `dune_proto` wire (Tasks 2–3).
- Produces:
  - CLI (`clap`): `dune serve [--listen <addr>] [--data-dir <path>] [--fixtures] [--allowed-origin <origin>...]`; `dune owner set-password` (reads the password twice from the terminal, stores an Argon2id hash). Defaults: listen `127.0.0.1:7420`; data dir `directories::ProjectDirs::from("", "", "dune").data_dir()`; database `<data-dir>/dune.db`.
  - `pub struct ServerConfig { pub listen: SocketAddr, pub data_dir: PathBuf, pub fixtures: bool, pub allowed_origins: Vec<String> }`; `pub async fn run(config: ServerConfig, shutdown: impl Future<Output = ()>) -> anyhow::Result<()>` (in `server/mod.rs`; tests start it on port 0 and read the bound address from `pub async fn bind(config) -> anyhow::Result<(SocketAddr, impl Future)>`).
  - HTTP: `POST /v1/auth/login` body `{"password": "...", "device_name": "..."}` → 200, sets cookie `dune_device=<token>; HttpOnly; Secure; SameSite=Strict; Path=/`, body `{"device_id": "..."}`; wrong password → 401 `{"code":"unauthorized"}`; rate limited → 429 `{"code":"rate_limited"}`. Tokens: 32 random bytes, base64url; the store keeps `sha256(token)` hex.
  - WebSocket `GET /v1/ws`: requires a valid device token from cookie `dune_device` or header `Authorization: Bearer <token>` (else 401 before upgrade); if an `Origin` header is present it must be in `allowed_origins` (else 403). First client frame must be `Hello`; protocol outside `[PROTOCOL_MIN, PROTOCOL_MAX]` → `error` envelope `unsupported_protocol` then close (code 1008). Otherwise `Welcome`, then the backlog (`Replay` envelopes or one `Resync` event), then live envelopes.
  - Commands handled: `ping` → `pong`; `device.list` → `DeviceList`; `device.revoke` → `ok`, and every open connection authenticated with that device closes (code 1008) immediately; unknown → `error unknown_command` with the command id. Outside fixtures mode, `project.list`, `team.list`, `thread.list`, `thread.messages`, `inbox.list`, `work_item.list`, `machine.list` → `error not_available` (the real behavior comes in later milestones).
  - Replies and errors go only to the requesting connection, with `seq = 0`; they are not published through the hub. Only broadcast events carry hub sequence numbers and are resumable.
  - Cookies: `Secure` by default; `dune serve --insecure-http` drops the `Secure` attribute for plain-HTTP testing on a private network (browsers ignore `Secure` cookies over plain HTTP except on localhost) and logs a warning.
  - Limits: max text frame 1 MiB (larger closes with 1009); invalid JSON → `error bad_request` and the connection stays open.
  - Rate limit: `pub struct LoginLimiter` — 5 failures per IP per 60 s window → 429 until the window ends; a success does not reset other IPs.

- [ ] **Step 1: Test support** in `tests/support/mod.rs`: `pub async fn start(fixtures: bool) -> TestServer` (temp data dir, owner password `"correct horse"`, server on `127.0.0.1:0`); `TestServer::login(&self, device_name) -> String` (token); `TestServer::ws(&self, token) -> WsClient` (tokio-tungstenite with `Authorization` header); `WsClient::hello(resume_from) -> Welcome`, `send_command(id, command)`, `next_envelope() -> Envelope` (5 s timeout).

- [ ] **Step 2: Write the failing auth tests** in `tests/auth.rs`:
  - `login_with_correct_password_sets_device_cookie` (200, `set-cookie` contains `dune_device=`, `HttpOnly`, `SameSite=Strict`).
  - `login_with_wrong_password_is_401`.
  - `sixth_failed_login_within_a_minute_is_429_rate_limited` (5 × 401, then 429 with body code `rate_limited`, and a correct password in the same window also gets 429).
  - `ws_without_token_is_401` and `ws_with_disallowed_origin_is_403`.

- [ ] **Step 3: Write the failing WebSocket tests** in `tests/ws.rs`:
  - `hello_gets_welcome_with_protocol_range` (`protocol_min == 1`, `protocol_max == 1`, `fixtures == false`).
  - `unsupported_protocol_gets_error_and_close` (hello with `protocol: 9` → error code `unsupported_protocol`, then close 1008).
  - `ping_gets_pong_with_same_id`.
  - `unknown_command_gets_unknown_command_error_with_id`.
  - `invalid_json_gets_bad_request_and_stays_open` (then a `ping` still gets `pong`).
  - `oversized_frame_closes_with_1009` (send 1 MiB + 1 byte).
  - `revoking_a_device_closes_its_open_socket` (device A and B logged in; B's socket open; A sends `device.revoke { device_id: B }`; B's socket closes with 1008 within 1 s; B's token then gets 401).
  - `not_yet_implemented_commands_are_not_available` (`inbox.list` outside fixtures → `not_available`).

- [ ] **Step 4: Run to verify they fail**

Run: `cargo nextest run -p dune-daemon`
Expected: FAIL.

- [ ] **Step 5: Implement** `cli.rs`, `config.rs`, `auth.rs` (Argon2id hash/verify, token generation and hashing), `rate_limit.rs`, `server/http.rs` (login route), `server/ws.rs` (upgrade, handshake, frame loop), `server/commands.rs` (command dispatch → `Reply`/`ErrorData`), `server/connections.rs` (registry `device_id → Vec<close handle>` used by revoke). Touch `last_seen` on each successful WebSocket authentication.

- [ ] **Step 6: Run the gate**

Run: `scripts/verify.sh`
Expected: PASS.

- [ ] **Step 7: Manual smoke test**

Run: `cargo run -p dune-daemon -- owner set-password` (enter a password), then `cargo run -p dune-daemon -- serve`, then `curl -i -X POST localhost:7420/v1/auth/login -H 'content-type: application/json' -d '{"password":"<pw>","device_name":"curl"}'`.
Expected: `200` with a `set-cookie: dune_device=` header.

- [ ] **Step 8: Commit**

```bash
git add -A && git commit -m "feat(daemon): add dune serve with device auth and websocket api"
```

---

### Task 7: Fixtures mode for the frontend track

**Files:**
- Create: `crates/dune-daemon/src/fixtures/mod.rs`, `fixtures/data.rs`, `fixtures/script.rs`
- Modify: `crates/dune-daemon/src/server/commands.rs`, `server/mod.rs`
- Test: `crates/dune-daemon/tests/fixtures.rs`
- Create: `docs/frontend/fixtures.md`

**Interfaces:**
- Consumes: `Hub`, the Task 3 shapes, the Task 6 server.
- Produces:
  - `pub struct Fixtures` with `pub fn v9() -> Fixtures` (the scenario of `docs/design/reference/main-screen-v9.html`): projects `club-device` (pending 1), `dune` (agents working 1), `infra` (pending 1); `club-device` teams Leadership (Pearl lead, CEO), Architecture (CTO lead, Saul), Development (Mark lead, Leo, Owen, Hugo), Quality (John lead), Reverse Engineering (Tony), Security (4 pentesters, queued); agents with the v9 statuses and activities (Tony "explore LoginManager" on `devbox`, Mark "build" on `build-box`, Leo "fuzz 3/12" on `build-box`, Pearl `waiting_owner`); thread "WA login flow" (feature) with the v9 messages in order, including mention parts and Pearl's approval part; inbox items plan (club-device), deploy (infra), merge (dune), each pointing to a thread and message; work items for the WA login flow (at least one per state); machines `build-box` (node, cpu 72, mem 32, disk 28, used by Mark and Leo), `devbox` (node, cpu 18, mem 47, disk 61, used by Tony), `mac` (node, idle), `prod` (ssh, idle). Data uses only invented content.
  - `pub fn reply(&self, command: &Command) -> Option<Reply>` for every list/messages command of Task 3.
  - `pub fn spawn_script(hub: Hub, fixtures: Fixtures, tick: Duration) -> JoinHandle<()>`: publishes a looping sequence of live events every `tick` (default 2 s): `machine.updated` with jittered usage for build-box and devbox; `agent.updated` cycling Leo's activity `fuzz 3/12` → `fuzz 4/12` …; every 5th tick a new `message.posted` from a Development agent in the WA login thread followed by `message.seen` for two agents; `work_item.updated` moving one item `ready` → `in_progress` → `review` → `done` then reset.
  - In fixtures mode, `Welcome.fixtures == true` and the server logs a warning at start that it serves fake data.

- [ ] **Step 1: Write the failing tests** in `tests/fixtures.rs` (server from Task 6 support with `fixtures = true`, script tick 50 ms):
  - `welcome_flags_fixtures_mode`.
  - `project_list_returns_the_three_v9_projects` (names in order `club-device`, `dune`, `infra`).
  - `team_list_groups_agents_by_team_with_leads` (Development lead `Mark`, members include `Leo`; Tony's `machine == Some("devbox")`).
  - `thread_messages_include_mentions_and_an_approval_part`.
  - `inbox_items_point_to_a_thread_and_message` (every item's `thread_id` exists in `thread.list`).
  - `script_emits_live_machine_and_agent_updates` (within 1 s the client receives at least one `machine.updated` and one `agent.updated`).
  - `resume_replays_script_events` (read 3 envelopes, reconnect with `resume_from` = second seq, the first replayed seq is the third).

- [ ] **Step 2: Run to verify they fail**

Run: `cargo nextest run -p dune-daemon -E 'binary(fixtures)'`
Expected: FAIL.

- [ ] **Step 3: Implement `fixtures/`** (`data.rs` builds the static data, `script.rs` the loop, `mod.rs` `Fixtures` and `reply`), and route list commands to `Fixtures::reply` when `config.fixtures` is set.

- [ ] **Step 4: Frontend notes** — `docs/frontend/fixtures.md`: how to run `dune owner set-password` and `dune serve --fixtures --allowed-origin http://localhost:5173`, log in via `POST /v1/auth/login`, connect to `/v1/ws`, the commands and events available, and where the generated types live (`web/src/lib/proto/`).

- [ ] **Step 5: Run the gate**

Run: `scripts/verify.sh`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "feat(daemon): add fixtures mode serving the v9 scenario"
```

---

### Task 8: Docker image and compose, deployed on the owner's devbox

**Files:**
- Create: `docker/Dockerfile`, `docker/entrypoint.sh`, `compose.yaml`, `.dockerignore`, `scripts/smoke-docker.sh`, `docs/install/docker.md`
- Modify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: the `dune` binary (Tasks 1–7).
- Produces: image `ghcr.io/<owner>/dune` (tag per commit and `latest` on `master`), `compose.yaml` service `dune`.

- [ ] **Step 1: Dockerfile** (multi-stage): stage 1 builds `dune` with the stable Rust image (`cargo build --release -p dune-daemon`); stage 2 is based on the official `nixos/nix` image, enables flakes and `nix-command`, allows unfree packages for every user (`/etc/nix/nix.conf` plus `NIXPKGS_ALLOW_UNFREE=1` and `allowUnfree = true` in `/etc/nixpkgs/config.nix`, so harnesses such as `claude-code` install with `nix profile add`; checked by the smoke test with `docker compose exec -T dune nix eval --impure --expr '(import <nixpkgs> {}).config.allowUnfree'` printing `true`), creates users `dune` and `dune-agent` (no login shell for `dune-agent`, no ssh keys), copies the binary to `/usr/local/bin/dune`, sets `DUNE_DATA_DIR=/var/lib/dune`. `docker/entrypoint.sh` starts the Nix daemon (multi-user, so the agent user can have its own Nix profile for engine installs later), then execs `dune serve --listen 0.0.0.0:7420 --data-dir /var/lib/dune "$@"` as user `dune`. Healthcheck: `GET /v1/health` (add this route in this task: returns `200 {"status":"ok","version":"<crate version>"}`, no auth; test `health_needs_no_auth_and_reports_version` in `tests/auth.rs`).

- [ ] **Step 2: compose.yaml**: service `dune` with the image (or `build: { context: ., dockerfile: docker/Dockerfile }`), `ports: ["7420:7420"]`, `restart: unless-stopped`, named volumes `dune-data:/var/lib/dune`, `dune-projects:/srv/projects`, `dune-agent-home:/home/dune-agent`, `dune-nix:/nix` (keeps installed engines across upgrades), optional `environment: DUNE_ARGS` passed to `dune serve` (e.g. `--insecure-http --fixtures`).

- [ ] **Step 3: Smoke test script** `scripts/smoke-docker.sh`: `docker compose up -d --build`, wait for health, `docker compose exec -T dune dune owner set-password --stdin <<< 'smoke-test-pw'` (add `--stdin` to `owner set-password` in this task, with test `set_password_from_stdin` in `crates/dune-daemon/tests/cli.rs`), log in with curl, assert 200 and a `dune_device` cookie, `docker compose down`. Expected output ends with `smoke ok`.

Run: `scripts/smoke-docker.sh`
Expected: `smoke ok`.

- [ ] **Step 4: CI**: a `docker` job building the image for `linux/amd64` and `linux/arm64` (buildx) on every pull request, and pushing to GHCR on pushes to `master`.

- [ ] **Step 5: Install docs** `docs/install/docker.md`: requirements (Docker with compose), `docker compose up -d`, setting the owner password, reaching it from devices (recommended: HTTPS through Tailscale Serve or a reverse proxy; `--insecure-http` only for testing on a private network), volumes and what each keeps, upgrading (`docker compose pull && docker compose up -d`).

- [ ] **Step 6: Run the gate, commit**

Run: `scripts/verify.sh`
Expected: PASS.

```bash
git add -A && git commit -m "build: add nix-based docker image and compose setup"
```

- [ ] **Step 7: Push and open the pull request**

```bash
git push -u origin feature/foundation
```

Open a pull request `feature/foundation` → `master` (body ends with the Claude Code attribution line). Wait for the owner's permission before merging.

- [ ] **Step 8: Deploy on the owner's devbox (only after the owner confirms)**

On the owner's devbox over ssh (host given by the owner): clone the repo, `docker compose up -d --build` with `DUNE_ARGS=--fixtures` (and `--insecure-http` unless HTTPS is set up), set the owner password, and check `/v1/health` from the owner's machine. Report the URL to the owner so the frontend track can connect.
