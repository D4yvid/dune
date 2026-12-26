# Frontend Integration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every PWA adapter talks to the real daemon, and the daemon implements every endpoint the PWA calls. The owner then works inside dune from the PWA: the "dune usable" exit of stage A.

**Architecture:**
- **New daemon domains** (ROADMAP §3 rule 5), each with its routes and its commands in `dune-proto` first:
  - `docs/`: the docs tree, reads and git history;
  - `code/`: the file tree, source reads, branches and the empty symbol list;
  - `packages/`: the nixpkgs index and search, the global package set, tools and languages;
  - `account/`: onboarding, the owner profile and engine settings;
  - `project_settings/`;
  - `capabilities/`: skills from disk and the empty MCP list;
  - `views/`: the empty views list.

  Logout is an HTTP route beside login, and the empty `limits.list` goes into plan 3's `quota/`.
- **Every project read goes through the sandbox.** A new launcher op runs `dune project-read` as the agent user inside the project's bubblewrap sandbox. New launcher ops run git reads, branch creation, the package file write and the global environment build, each checked by pure policy functions. The daemon never opens a project file itself.
- **The PWA.** Each adapter gets its live version under `web/src/lib/adapters/live/`, on A2's transport. Synchronous reads come from reactive caches filled by `loads` loaders and kept fresh by events. Async sends reject with the daemon's `AppError`. Synchronous writes are optimistic, with a toast on refusal. The local adapters become fixtures.
- **Pages whose engine comes later** answer real, empty reads, and their writes answer `not_available`.

This is plan 6 and the A5 block of `docs/ROADMAP.md`. It follows A2 (`2026-12-27-usable-skeleton.md`), plan 4 (`2026-12-27-machines.md`) and plan 5 (`2026-12-27-agents-conversation.md`). Its last task is the owner's end-to-end check, which ends stage A.

Out of scope *(plan call)*:
- engine logins from the UI (`engine.login.*`, DESIGN §25.2 step 4) and `onboarding.claim`, which get their own plan;
- push notifications;
- an upload route.

**Tech Stack:** what plans 3–5 and A2 use. No new Rust dependencies, except `tower-http` (already in A2). Nothing new in `web/`.

**Spec:** `docs/superpowers/specs/2026-12-27-frontend-integration-design.md`, all of it: the live adapter contract, the adapter-to-wire table, the new endpoints, the pages whose engine comes later, the host picker, ownership and notes, deploy, and the conflicts settled.

Also:
- `docs/ROADMAP.md` §1 (A5) and §3;
- DESIGN §11, §20, §21, §24, §25.1, §25.2 and §25.3, as reworked on `feature/frontend`;
- the specs of plans 4 and 5 (`2026-12-27-machines-design.md` §5, `2026-12-27-agents-conversation-design.md` §11) for the wire this plan only maps;
- the PWA adapters and seams named in the spec's sources, and the gap inventory.

## Global Constraints

- English only: code, identifiers, comments, docs, commit messages, file and folder names.
- License AGPL-3.0-only (`license = "AGPL-3.0-only"` in every crate).
- Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`, `ci:`, `perf:`, `build:`, optional scope, several separated by commas). `scripts/check-commits.sh` enforces it.
- **GitFlow:**
  - work on `feature/frontend-integration`, branched from `master` after A2, plan 4 and plan 5 are merged *(plan call)*;
  - merge into `master` by pull request only, with the owner's permission;
  - never commit to `main` or `master`.
- Every source file ≤ 300 lines. Function cognitive complexity ≤ 15. New behaviour goes into new files, named in each task. Task 1 measures the files below on the branch and splits those this plan grows, into the files named here *(plan call: plans 4 and 5 are still to land, so the counts are not known yet)*:

  | File | Grown by Tasks | Extraction in Task 1 |
  |---|---|---|
  | `dune-proto/src/command/mod.rs` | 2 | the new payloads go into `command/{docs.rs,code.rs,packages.rs,account.rs,project_settings.rs,capabilities.rs}` |
  | `dune-proto/src/reply/mod.rs` | 2 | `reply/<domain>.rs` for the same domains |
  | `dune-proto/src/event/decode/mod.rs` | 2 | `event/decode/<domain>.rs` for the same domains |
  | `dune-launcher/src/protocol/mod.rs` | 4, 7 | `protocol/project.rs` takes the new project ops' request and reply types |
  | `dune-launcher/src/server.rs` | 4, 7 | each new op family dispatches from one line into `project_ops/mod.rs` or `env/mod.rs` |
  | `dune-daemon/src/agents/spawner.rs` | 4, 7 | none: the new seams are traits of their own domains (below) |
  | `dune-daemon/src/machines/host_files.rs` | 6 | the roots move to `machines/key_roots.rs` |
  | `web/src/lib/adapters/live/index.ts` | 11, 12 | `live/compose-work.ts` and `live/compose-settings.ts` build the adapters of each task |
  | `web/src/lib/adapters/index.ts` | 11, 12 | keeps only the exports; the mode choice is `live/mode.ts` |

- **Every commit compiles and passes `scripts/verify.sh`.** A task that changes a shared type updates every user in every crate in the same commit, and its Files list names them. New struct fields that callers need not set get a default. New commands get the `not_available` stub until the task that implements them.
- Every new module is declared in its parent (`lib.rs`, `mod.rs`), and the task's Files list names that parent.
- **Project seams are traits of their own domains** *(plan call, as plan 4 did with `RunSpawner`)*:
  - `code::ProjectOps` holds the sandboxed project reads, git reads, branch creation and the package file write;
  - `packages::GlobalEnvOps` holds the global environment build;
  - `Spawner` gains two default methods, `fn project_ops(&self) -> Option<&dyn ProjectOps> { None }` and `fn global_env(&self) -> Option<&dyn GlobalEnvOps> { None }`;
  - `LauncherSpawner` and `DirectSpawner` return `Some(self)`, and every trait method defaults to `Err(SpawnError::NotAvailable(..))`.
- **Domains reach each other only through exported functions** (ROADMAP §3 rule 5). `project_settings::effective(state, project_id) -> Result<Effective, Failure>` is the one others call (Task 9). Store access goes through `dune-store` functions only.
- New daemon settings go into `ServiceConfig` only; new limits into `Limits`.
- Rust:
  - no `unwrap()`/`expect()` outside tests;
  - lock with `lock().unwrap_or_else(PoisonError::into_inner)`;
  - no `as` casts, no `unsafe`;
  - a blank line before `return`, before and after `if` blocks, and after multi-line `let` statements.
- TDD: every behaviour starts with a failing test. The report shows the RED run.
- **Wire: additive only.**
  - Add new commands, replies, events and fields; never rename, and never change what an existing field means.
  - Unknown kinds decode to `Unknown`; unknown commands get `unknown_command`. Envelope `v = 1`, `PROTOCOL_MIN = 1`, `PROTOCOL_MAX = 1`.
  - A new optional field on an existing type is `#[serde(default)]` and `#[ts(optional)]`.
  - Every new enum has the ts-skipped `#[serde(other)] Unknown` sentinel.
  - TypeScript types are regenerated into `web/src/lib/proto/` and committed. Golden fixtures under `crates/dune-proto/tests/golden/v1/` cover every new message.
- **Store:** `SCHEMA_VERSION = 8` (plan 4 has v6, plan 5 v7).
- **The launcher protocol** stays JSON lines with `"v":1`, unknown fields ignored. Every new op's fields are checked by pure policy functions. Every git command gets plan 3's `GIT_BASE_ARGS` and runs as the agent in the project sandbox.
- **Words the UI shows** come from the spec, verbatim (§3.2, §3.3, §3.6, §5, §6). Every refusal has a readable message.
- **Bounded everything:**
  - a doc body is at most 512 KiB in `doc.list`, the list 8 MiB, and `doc.read` 4 MiB;
  - a file tree has at most 20 000 entries, and a source read is at most 2 MiB;
  - a doc history has at most 100 commits, 512 KiB per snapshot;
  - a search answers at most 50 results;
  - `dune project-read` output is capped at 16 MiB;
  - never hold a lock across an `.await`.
- **`web/` belongs to the frontend track** *(ruling)*. This plan may create and change only:
  - `web/src/lib/adapters/**`;
  - the seams `web/src/lib/settings/global-packages.svelte.ts` and `web/src/lib/settings/agents/engine-prefs.svelte.ts`, keeping their exports;
  - `web/vitest.e2e.config.ts`;
  - the generated `web/src/lib/proto/`.

  Never edit a component (`.svelte`), a route, or any other module. A screen that lacks a state gets a note in `docs/frontend/integration-notes.md` (spec §7).
- **Web TDD** *(ruling)*. Each live adapter behaviour starts with a failing Vitest test against the fake transport (`live/fake-transport.ts`, Task 11). The existing suite stays green, with the local adapters' tests moved along with them into `fixtures/`.
- **Mocks** *(ruling, spec §7)*. When an adapter's live version lands, its local version moves to `web/src/lib/adapters/fixtures/` with `git mv`, cut to what tests and the design kit import. Production builds use only the live adapters.
- Single-user: no tenant columns. Targets: Linux x86-64 and aarch64.
- **Never write the devbox host name or the domain** into committed files. The Docker smoke runs against `DOCKER_HOST=ssh://<devbox>` as the `dune-smoke` compose project only, through `scripts/smoke-docker.sh`.
- After editing DESIGN.md or a spec, run `timeout 5 wl-copy < <file> || true` *(plan call: a bare `wl-copy` hangs without a Wayland seat)*.
- `scripts/verify.sh` passes before every commit (it runs `bun run verify` too). Commit only your own paths (`git commit -- <paths>`).

## Review Focus

1. **Paths that try to leave.** Cases:
   - `file.read` of `../x`, of `/etc/passwd`, or of a symlink to the daemon's database;
   - a doc that is a symlink out of the project;
   - `host.files` of `~/.ssh/../`, or of a symlink in `~/.ssh` that points to `/var/lib/dune`;
   - an SSH key path outside the keys folders.

   Expected: `forbidden` with words for project paths; an empty list for the picker; `bad_request` for the key; and no byte read outside. Tasks 4 and 6: `read_refuses_parent_and_symlink_escapes`, `a_symlinked_doc_outside_the_project_is_not_read`, `a_symlink_out_of_ssh_lists_nothing`, `ssh_add_refuses_a_key_outside_the_roots`.
2. **Big and odd repositories.** Cases:
   - 200 000 files;
   - a 50 MiB log;
   - a binary in `docs/`;
   - 3 000 docs;
   - a file name with a newline in it.

   Expected: every answer is bounded and says what it left out; the PWA's screens stay responsive (raw caches, no deep proxies). Tasks 4, 5 and 11: `tree_lists_folders_first_and_stops_at_the_cap`, `the_list_stops_filling_bodies_at_8_mib`, `read_says_binary_for_a_nul_byte`.
3. **Branch names git would refuse.** Cases: `-x`, `a..b`, `a/`, `@{u}`, `refs/heads/x`, `con.lock`, a name that exists only on the daemon (the cache is stale), or an unknown base. Expected: a refusal in the spec's words, and nothing created. Task 6: `bad_names_existing_names_and_unknown_bases_are_refused_in_words`. Task 12: `create_answers_words_from_the_cache_then_sends`.
4. **Optimistic writes the daemon refuses.** Cases:
   - a rename to a name taken in another case;
   - an approval answered twice;
   - an approval-rule toggle (`not_available`);
   - a settings write while offline.

   Expected: the cache returns to the daemon's truth, and a toast shows the daemon's words, calm for `not_available`, with "Try again" for `unreachable`. Tasks 11 and 12: `a_server_conflict_reverts_the_rename`, `approve_is_optimistic_and_reverts_with_a_toast`, `a_not_available_write_reverts_with_a_calm_toast`.
5. **Packages while the index is not there.** Cases:
   - a search on the first start, while the index builds;
   - a machine with `DUNE_NIX_INDEX=off`;
   - an attribute like `foo; rm -rf /` or `a.b.c` in the global set;
   - a build that fails halfway.

   Expected: search answers from the catalog and says why; a bad attribute is refused before any build; a failed build leaves the previous environment on `PATH`. Task 7: `search_answers_the_catalog_while_the_index_builds`, `an_unknown_or_malformed_attr_is_refused_before_any_build`, `a_failed_build_keeps_the_previous_env`.

---

### Task 1: Preparation: splits and domain skeletons

ROADMAP §3 rule 3: the block starts by making room. No behaviour changes, so the existing suites are the tests.

**Files:**
- Create:
  - the extractions of the Global Constraints table;
  - the daemon domain skeletons `crates/dune-daemon/src/{docs,code,packages,account,project_settings,capabilities,views}/{mod.rs,routes.rs}`, each `routes::handles` claiming nothing yet;
  - `web/src/lib/adapters/live/mode.ts`, which takes the mode choice out of `adapters/index.ts`.
- Modify: `crates/dune-daemon/src/{lib.rs,server/commands.rs}`, `web/src/lib/adapters/index.ts`, `web/src/lib/proto/*` (regenerated; expected unchanged)
- Test: the existing suites, plus plan 4's `crates/dune-daemon/tests/router.rs`

**Interfaces:**
- Produces:
  - `<domain>::routes::handles(&Command) -> bool` and `<domain>::routes::execute`, with the router signature of plan 4 Task 1, for the seven new domains;
  - `live/mode.ts`: `adapterMode(env: { DEV: boolean; VITE_DUNE_ADAPTER?: string }): 'live' | 'local'`. It answers `local` only when `DEV` and `VITE_DUNE_ADAPTER === 'local'`. Until Task 12 it keeps today's rule (`local` unless `live`), so no behaviour changes here.

- [ ] **Step 1: Measure.** Run `wc -l` on the files of the Global Constraints table. Record the counts in the report. Any other file this plan's Files lists grow that is above 250 lines gets an extraction named in the report, by the same rule (one responsibility per new file).
- [ ] **Step 2: Extend the guard test.** `every_command_kind_has_exactly_one_domain` lists the seven new domains. Run: `cargo nextest run -p dune-daemon --test router`. Expected: FAIL (the domains do not exist).
- [ ] **Step 3: Extract and add the skeletons.** Move code without changing it.
- [ ] **Step 4: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0, with `scripts/check-ts-golden.sh` reporting no diff.
- [ ] **Step 5: Commit.** `refactor(proto,daemon,launcher,web): make room for the frontend integration`.

### Task 2: Wire types for docs, code, packages, the account, project settings and the later pages

**Files:**
- Create:
  - `crates/dune-proto/src/model/{doc.rs,code.rs,packages.rs,account.rs,project_settings.rs,capabilities.rs,views.rs}`;
  - the `command/`, `reply/` and `event/decode/` files named in Task 1's table.
- Modify: `crates/dune-proto/src/{model/mod.rs,command/mod.rs,reply/mod.rs,event.rs,event/decode/mod.rs}`, `crates/dune-proto/tests/{export_ts.rs,golden.rs,lenient_session.rs,prop.rs}`, `web/src/lib/proto/*` (generated)
- Modify in the daemon, so the commit compiles: the new domains' `routes.rs` claim their commands and answer the `not_available` stub until their task.
- Create goldens in `crates/dune-proto/tests/golden/v1/`, one per new kind, named by the existing rule: `command-<kind>.json`, `result-<kind>.json` and `event-<type>.json`, with `.` and `_` written as `-` (`command-git-branch-create.json`, `result-nix-search.json`, `event-project-files-changed.json`).

**Interfaces:**
- Produces. All types derive `Serialize, Deserialize, TS, Debug, Clone, PartialEq` (`Eq` where no float). Every enum has the ts-skipped `#[serde(other)] Unknown` sentinel.
  - **`model::doc`:**
    - `DocKind`, snake_case: `Doc`, `Logbook`, `Machine`;
    - `DocEntry { id: String /* "<project id>:<path>" */, project_id: String, path: String, title: String, icon: String, folder: Option<String>, kind: DocKind, markdown: String, truncated: bool, approval: Option<String>, updated_at: u64 }`;
    - `DocCommit { sha: String, message: String, agent: String, agent_id: Option<String>, engine: String, at: u64, added: u32, removed: u32, markdown: String }`.
  - **`model::code`:**
    - `FileNode { name: String, path: String, children: Option<Vec<FileNode>> }` (`None` for a file);
    - `SourceFile { project_id: String, path: String, text: Option<String>, binary: bool, truncated: bool, size: u64 }`;
    - `SymbolKind`, snake_case: the PWA's ten kinds (`Module` … `Constant`, with `EnumCase` as `enum_case`);
    - `CodeSymbol { name: String, kind: SymbolKind, signature: Option<String>, namespace: Option<String>, file: String, line: u32 }`.
  - **`model::packages`:**
    - `PackageKind`, snake_case: `Language`, `Tool`, `Library`, `Package`;
    - `NixPackage { id: String, name: String, description: String, kind: PackageKind, attrs: Vec<String>, version: Option<String>, set: Option<String>, logo: Option<String> }`;
    - `PackageSet { id: String, label: String }`;
    - `NixIndexState`, snake_case: `Ready`, `Building`, `CatalogOnly`;
    - `ToolState`, snake_case: `Absent`, `Installing`, `Removing`, `Installed`, `Failed`;
    - `ToolInfo { id: String, name: String, kind: PackageKind, attrs: Vec<String>, state: ToolState, message: Option<String> }`;
    - `EnvState`, snake_case: `Ready`, `Building`, `Failed`;
    - `GlobalPackages { packages: Vec<String> /* the owner's */, from_tools: Vec<String>, state: EnvState, message: Option<String> }`.
  - **`model::account`:**
    - `OnboardingState { step: u8, done: bool, installed: Vec<String>, installing: Vec<String>, tools: Vec<String>, languages: Vec<String>, default_agent: Option<String> }`;
    - `OnboardingChoices { step: u8, done: bool, tools: Vec<String>, languages: Vec<String>, default_agent: Option<String> }`;
    - `OwnerProfile { name: String, picture: Option<String> }`;
    - `EngineSettings { engine: EngineKind, model: Option<String>, auto_update: bool }`.
  - **`model::project_settings`:**
    - `Notify`, snake_case: `Everything`, `Approvals`, `Nothing`;
    - `ApproveDeploys { development: bool, staging: bool, production: bool }`;
    - `AgentOverride { engine: Option<String>, model: Option<String>, machine: Option<String>, paused: Option<bool>, auto_approve: Option<bool>, max_steps: Option<u32>, reviews: Option<bool> }`;
    - `ProjectSettings { description: String, repo_path: String, default_branch: String, orchestrator_branch: String, branch_prefix: String, default_engine: Option<String>, max_working: u32, isolated_worktrees: bool, packages: Vec<String>, packages_editable: bool, notify: Notify, approve_deploys: ApproveDeploys, merge_branches: Vec<String>, permissions: Vec<String>, agents: BTreeMap<String /* agent id */, AgentOverride> }`;
    - `ProjectSettingsPatch`: each field except `repo_path` and `packages_editable` as an `Option`, plus `repo_path: Option<String>` (refused when set, spec §3.6).
  - **`model::capabilities`:**
    - `CapabilityScope`, snake_case: `Global`, `Project`;
    - `McpTransport`, snake_case: `Stdio`, `Http`;
    - `SkillInfo { id: String, name: String, description: String, scope: CapabilityScope, project_id: Option<String>, path: String }`;
    - `McpServer { id: String, name: String, description: String, scope: CapabilityScope, project_id: Option<String>, transport: McpTransport, target: String, tools: Vec<String> }`;
    - `LimitWindow { pct: f64, resets_at: u64 }`, `EngineLimit { engine: EngineKind, session: LimitWindow, week: LimitWindow }`.
  - **`model::views`:**
    - `ViewOptionValue`, untagged: `Bool(bool)`, `Text(String)`;
    - `ViewOption`, tagged `kind`, snake_case: `Toggle { id, label, value: bool }`, `Select { id, label, choices: Vec<String>, value: String }`;
    - `ViewEntry { id: String, project_id: String, title: String, icon: String, html: String, options: Vec<ViewOption> }`.
  - **`Command` additions:**
    - `doc.list {project_id}`, `doc.read {doc_id}`, `doc.history {doc_id, limit: Option<u32>}`;
    - `file.tree {project_id}`, `file.read {project_id, path}`, `symbol.list {project_id}`;
    - `git.branches {project_id}`, `git.branch.create {project_id, name, from}`;
    - `nix.search {text, kind: Option<PackageKind>, set: Option<String>, limit: Option<u32>}`, `nix.sets`;
    - `tool.available`, `tool.install {tool_id}`, `tool.remove {tool_id}`;
    - `packages.global`, `packages.global.set {packages: Vec<String>}`;
    - `onboarding.state`, `onboarding.save {choices: OnboardingChoices}`;
    - `owner.profile`, `owner.profile.set {name: Option<String>, picture: Option<String>}` (`picture: Some("")` clears it);
    - `engine.settings`, `engine.settings.set {engine: EngineKind, model: Option<String>, auto_update: Option<bool>}` (`model: Some("")` clears it);
    - `project.settings {project_id}`, `project.settings.set {project_id, patch: ProjectSettingsPatch}`;
    - `skill.list {project_id: Option<String>}`, `mcp_server.list {project_id: Option<String>}`, `capability.set {id, project_id: Option<String>, enabled: Option<bool>, target: Option<String>}`;
    - `view.list {project_id}`, `view.option.set {view_id, option_id, value: ViewOptionValue}`;
    - `limits.list`.
  - **`Reply` additions:**
    - `doc.list {project_id, docs: Vec<DocEntry>, truncated: bool}`, `doc {doc: DocEntry}`, `doc.history {doc_id, commits: Vec<DocCommit>}`;
    - `file.tree {project_id, nodes: Vec<FileNode>, truncated: bool}`, `file.read {file: SourceFile}`, `symbol.list {project_id, symbols: Vec<CodeSymbol>}`;
    - `git.branches {project_id, branches: Vec<String>, default_branch: String}` (`git.branch.create` answers it too);
    - `nix.search {packages: Vec<NixPackage>, index: NixIndexState}`, `nix.sets {sets: Vec<PackageSet>}`;
    - `tool.available {tools: Vec<ToolInfo>}`, `tool {tool: ToolInfo}`;
    - `packages.global {global: GlobalPackages}`;
    - `onboarding {state: OnboardingState}`;
    - `owner.profile {profile: OwnerProfile}`;
    - `engine.settings {engines: Vec<EngineSettings>}`;
    - `project.settings {project_id, settings: ProjectSettings}`;
    - `skill.list {skills: Vec<SkillInfo>}`, `mcp_server.list {servers: Vec<McpServer>}`;
    - `view.list {project_id, views: Vec<ViewEntry>}`;
    - `limits.list {limits: Vec<EngineLimit>}`.
  - **`Event` additions,** each through the lenient decoder:
    - `project.files.changed {project_id}`;
    - `tool.updated` (payload `ToolInfo`), `tool.progress {tool_id, line, skipped: u32}`;
    - `packages.global.updated` (payload `GlobalPackages`);
    - `onboarding.updated` (payload `OnboardingState`);
    - `owner.profile.updated` (payload `OwnerProfile`);
    - `engine.settings.updated` (payload `EngineSettings`);
    - `project.settings.updated {project_id, settings: ProjectSettings}`.

- [ ] **Step 1: Write the failing tests.**
  - Round-trip every new golden through `decode_server`/`decode_client` and `try_encode_envelope`. `golden.rs` checks that every new kind has a golden.
  - In `lenient_session.rs`:
    - `"kind":"diagram"` in a `DocEntry` decodes to `DocKind::Unknown`;
    - `"state":"melting"` in a `ToolInfo` decodes to `ToolState::Unknown`;
    - a `ProjectSettings` with an extra field decodes;
    - a `ViewOptionValue` of `true` and of `"dark"` both decode.
  - `prop.rs`: `FileNode` (depth ≤ 4) and `ProjectSettings` round-trip.

  Run: `cargo nextest run -p dune-proto`. Expected: FAIL (types missing).
- [ ] **Step 2: Implement the types.** Add the exports to `export_ts.rs`.
- [ ] **Step 3: Regenerate and check the bindings.** Run: `cargo nextest run -p dune-proto && scripts/check-ts-golden.sh`. Expected: PASS. Commit the regenerated `web/src/lib/proto/`.
- [ ] **Step 4: Commit.** `feat(proto): docs, code, packages, account, project settings and the later pages`.

### Task 3: Store schema v8

**Files:**
- Create: `crates/dune-store/migrations/0008_integration.sql`, `crates/dune-store/src/{owner_settings.rs,project_settings.rs,tool_installs.rs}`
- Modify: `crates/dune-store/src/{lib.rs,migrate.rs}`
- Test: `crates/dune-store/tests/{owner_settings.rs,tool_installs.rs}`, `crates/dune-store/tests/migrate.rs`

**Interfaces:**
- Produces:
  - `SCHEMA_VERSION = 8`. The migration from v7 backs up to `.bak-v7`, as before.
  - SQL:
    ```sql
    CREATE TABLE owner_settings (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL);
    CREATE TABLE project_settings (project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
        value TEXT NOT NULL, updated_at INTEGER NOT NULL);
    CREATE TABLE tool_installs (tool_id TEXT PRIMARY KEY, state TEXT NOT NULL, message TEXT,
        updated_at INTEGER NOT NULL);
    ```
    `owner_settings` keys are `onboarding`, `owner_profile`, `engine_settings`, `global_packages` and `auto_update_last`. Values are JSON written by the daemon from its own types; the store never parses them *(plan call: one owner, a handful of keys)*.
  - `owner_settings.rs`: `get(reader, key: &str) -> Result<Option<String>, StoreError>`, `put(tx, key: &str, value: &str, now: u64)`.
  - `project_settings.rs`: `get(reader, project: &str) -> Result<Option<String>, StoreError>`, `put(tx, project: &str, value: &str, now: u64)`.
  - `tool_installs.rs`: `ToolRow { tool_id: String, state: String, message: Option<String>, updated_at: u64 }`; `put(tx, &ToolRow)` (upsert), `list(reader) -> Vec<ToolRow>`, `remove(tx, tool_id)`.

- [ ] **Step 1: Write the failing tests.**
  - `a_v7_database_migrates_to_v8`: `.bak-v7` exists.
  - `owner_settings_upsert_by_key`.
  - `project_settings_go_with_their_project` (deleting the project removes the row).
  - `tool_rows_upsert_list_and_remove`.

  Run: `cargo nextest run -p dune-store`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** `feat(store): owner settings, project settings and tool installs`.

### Task 4: Sandboxed project reads, git reads and project writes

**Files:**
- Create:
  - `crates/dune-mcp/src/project_read/{mod.rs,tree.rs,file.rs,docs.rs,skills.rs}`, reusing plan 3's walker (`crates/dune-mcp/src/tools/walk.rs`) and path guard (`crates/dune-mcp/src/paths.rs`);
  - `crates/dune-daemon/src/cli/project_read.rs` (the `dune project-read` subcommand);
  - `crates/dune-launcher/src/project_ops/{mod.rs,read.rs,git_read.rs,branch.rs,packages_file.rs}`;
  - `crates/dune-launcher/src/protocol/project.rs`;
  - `crates/dune-daemon/src/code/ops.rs` (the `ProjectOps` trait);
  - `crates/dune-daemon/src/agents/{launcher_project.rs,direct_project.rs}` (its two impls).
- Modify:
  - `crates/dune-mcp/src/lib.rs`;
  - `crates/dune-daemon/src/{cli.rs,code/mod.rs,agents/{mod.rs,spawner.rs}}`;
  - `crates/dune-launcher/src/{lib.rs,protocol/mod.rs,server.rs}`;
  - `crates/dune-launcher/src/policy/{mod.rs,git.rs}`.
- Test: `crates/dune-mcp/tests/project_read.rs`, `crates/dune-launcher/tests/{project_ops.rs,policy_git.rs}`, `crates/dune-daemon/tests/project_ops_direct.rs`

**Interfaces:**
- Consumes: plan 3's sandboxed run helper (`sandboxed`), `GitRun` and `GIT_BASE_ARGS`; plan 3 Task 9's walker and path guard; plan 4's `policy/git.rs`.
- Produces:
  - **`dune project-read <request JSON>`** runs inside the sandbox with the project as its working dir. It prints one JSON reply on stdout and exits 0, or prints `{"error": "<words>"}` and exits 1. The request:
    ```rust
    #[serde(tag = "op", rename_all = "snake_case")]
    pub enum ReadRequest {
        Tree { max_entries: u32 },
        File { path: String, max_bytes: u64 },
        Docs { max_doc_bytes: u64, max_total_bytes: u64 },
        Skills,
    }
    ```
    The replies are `TreeReply { nodes: Vec<FileNode>, truncated: bool }`, `SourceFile`, `DocsReply { docs: Vec<RawDoc { path, markdown, truncated, mtime_ms }>, truncated: bool }` and `SkillsReply { skills: Vec<RawSkill { path, text }> }`. They reuse the `dune-proto` types where they exist.
    - `Tree`: the `ignore` walker (`.gitignore` on, hidden files shown, `.git` hidden), folders first, then by name.
    - `File`: a path that is absolute, has `..`, or resolves through a symlink outside the project → `That path is outside the project.`. A NUL byte in the first 8 KiB → `binary: true`, no text.
    - `Docs`: every `*.md` under `docs/`, not following symlinks out of the project, with the caps of the Global Constraints.
    - `Skills`: `.dune/skills/*/SKILL.md`.
  - **Launcher ops** (`protocol/project.rs`), each `{project_id, …}`, checked by `check_project_id` (plan 2) and the new policies:
    - `ProjectRead {project_id, request: ReadRequest}` runs `<dune bin> project-read <json>` with plan 3's `sandboxed` helper as the agent user. Output is capped at 16 MiB.
    - `GitRead {project_id, request: GitReadRequest}`, where `GitReadRequest` is:
      - `Log {path, limit}`: `git log --follow --numstat --format=%x1e%H%x1f%an%x1f%at%x1f%B%x1f -n <limit> -- <path>`;
      - `Show {rev, path}`: `git show <rev>:<path>`, capped at 512 KiB;
      - `Branches`: `git for-each-ref --format=%(refname:short) refs/heads`;
      - `CurrentBranch`: `git symbolic-ref --short -q HEAD`.
    - `GitBranchCreate {project_id, name, from}` checks `check_ref_name(name)` and `check_ref_name(from)` first, then `git rev-parse --verify -q refs/heads/<from>`, then refuses an existing `refs/heads/<name>`, then runs `git branch -- <name> <from>`.
    - `WritePackagesFile {project_id, attrs: Vec<String>}` checks every attribute with `check_attr`. It writes `.dune/packages.nix` as the agent through a temporary file and a rename, with the text from the pure `render_packages_file(attrs: &[String]) -> String`.

      The op takes attributes, not text, so the launcher only ever writes dune's fixed shape:
      ```nix
      # Written by dune; edit the list in the project settings.
      { pkgs }: pkgs.buildEnv { name = "dune-project-env"; paths = with pkgs; [ a b c ]; }
      ```
  - **Policies** (`policy/git.rs`, pure):
    - `check_ref_name(name: &str) -> Result<(), PolicyError>`: the rules of `git check-ref-format --branch`, plus no leading `-` and at most 200 bytes;
    - `check_rel_path(path: &str) -> Result<(), PolicyError>`: relative, no `..`, no NUL, at most 4 096 bytes;
    - `check_attr(attr: &str) -> Result<(), PolicyError>`: `^[A-Za-z0-9_+-]+(\.[A-Za-z0-9_+-]+)?$`, at most 100 bytes.
  - **`code::ProjectOps`**, `Send + Sync`, every method returning `BoxFuture<'_, Result<T, SpawnError>>` with a `NotAvailable` default:
    - `read(&self, project: &ProjectRow, request: ReadRequest) -> Value`;
    - `git_read(&self, project: &ProjectRow, request: GitReadRequest) -> String`;
    - `create_branch(&self, project: &ProjectRow, name: &str, from: &str) -> ()`;
    - `write_packages(&self, project: &ProjectRow, attrs: &[String]) -> ()`.

    The direct spawner runs the same library functions in process and the same git argv through `GitRun`, unsandboxed, for development only, as plan 3 rules.

- [ ] **Step 1: Write the failing tests.**
  - `dune-mcp/tests/project_read.rs`:
    - `tree_respects_gitignore_and_hides_git`;
    - `tree_lists_folders_first_and_stops_at_the_cap` (cap 10 over 30 files → 10 entries, `truncated`);
    - `read_refuses_parent_and_symlink_escapes` (`../x`, `/etc/passwd`, `link -> /tmp/outside`);
    - `read_says_binary_for_a_nul_byte`;
    - `read_cuts_at_the_cap_and_says_so`;
    - `docs_reads_every_markdown_under_docs_with_caps`;
    - `a_file_name_with_a_newline_round_trips`;
    - `skills_reads_every_skill_md`.
  - `dune-launcher/tests/policy_git.rs`:
    - `check_ref_name_follows_git`: accepts `feature/x` and `a-b.c`; refuses `-x`, `a..b`, `a/`, `/a`, `a//b`, `@{u}`, `a.lock`, `a b`, `a~1`, `a^`, `a:b`, `a?`, `a*`, `a[`, `a\b`, `@`, an empty name and 201 bytes;
    - `check_rel_path_refuses_absolute_parent_and_nul`;
    - `check_attr_allows_one_set_level` (accepts `ripgrep` and `python3Packages.requests`; refuses `a.b.c`, `foo; rm`, `$(x)` and an empty one).
  - `dune-launcher/tests/project_ops.rs`, with argv goldens as plan 3's:
    - `project_read_runs_the_dune_binary_as_the_agent_in_the_sandbox`;
    - `git_read_argv_is_pinned_with_the_base_args`;
    - `branch_create_checks_names_before_running_git`;
    - `write_packages_renders_only_dunes_shape` (`render_packages_file(["git","python3Packages.requests"])` equals the golden text);
    - `a_project_read_over_16_mib_is_cut`.
  - `dune-daemon/tests/project_ops_direct.rs`: `the_direct_spawner_reads_trees_files_and_branches`.

  Run: `cargo nextest run -p dune-mcp --test project_read && cargo nextest run -p dune-launcher --test policy_git --test project_ops && cargo nextest run -p dune-daemon --test project_ops_direct`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** `feat(mcp,launcher,daemon): sandboxed project reads, git reads and project writes`.

### Task 5: Docs: the tree, reads and history

**Files:**
- Create: `crates/dune-core/src/{docs_meta.rs,trailer.rs}`, `crates/dune-daemon/src/docs/{entries.rs,history.rs,changed.rs}`
- Modify:
  - `crates/dune-core/src/lib.rs`, `crates/dune-daemon/src/docs/{mod.rs,routes.rs}`;
  - plan 3's merge path, plan 3's `/init` completion and the turn end of project-root sessions (`crates/dune-daemon/src/agents/{worktree.rs,turn_end.rs}` and the init module), each with one call to `docs::changed::publish`.
- Test: `crates/dune-core/tests/{docs_meta.rs,trailer.rs}`, `crates/dune-daemon/tests/docs.rs`

**Interfaces:**
- Consumes: Task 4 `ProjectOps::read(Docs)` and `git_read(Log, Show)`; plan 5's `requests` store (`doc` column) and roster (`agents` by slug).
- Produces:
  - **`dune_core::docs_meta`:**
    - `doc_meta(path: &str, markdown: &str) -> DocMeta { title: String, folder: Option<String>, kind: DocKind, icon: &'static str }`, by spec §3.1's rules and icon table;
    - `doc_id(project: &str, path: &str) -> String` and `split_doc_id(id: &str) -> Option<(&str, &str)>`.
  - **`dune_core::trailer::agent_used(message: &str) -> Option<AgentUsed { name: String, project: String, slug: String }>`:** the first entry of the last `Agent-used:` line.
  - **`doc.list`** builds `DocEntry`s from `DocsReply`. `approval` is the newest owner request whose `doc` equals the path. `updated_at` is the file's mtime.
  - **`doc.read`** reads one doc whole: `ProjectOps::read(File {max_bytes: 4 MiB})`, then `doc_meta`.
  - **`doc.history`** parses the `Log` output (records split by `\x1e`, fields by `\x1f`, numstat lines after), newest first, then one `Show` per commit for the snapshot. `limit` defaults to 30 and is capped at 100.
    - `agent` and `agent_id` come from `agent_used`, else the author's name and `None`.
    - `engine` is the profile engine of the roster agent with that project and slug, else `""`.
  - **`docs::changed::publish(state, project_id)`** publishes `project.files.changed`. It is called after a merge into the project's base, after an `/init` run ends, and at the end of each turn of a project-root session.
  - An unknown `doc_id` is `bad_request` "There is no doc called <path>.".

- [ ] **Step 1: Write the failing tests.**
  - `docs_meta.rs`:
    - `the_title_is_the_first_heading_else_the_file_name`;
    - `kind_and_icon_come_from_the_folder` (every row of the spec's table);
    - `a_doc_id_round_trips`.
  - `trailer.rs`:
    - `the_first_agent_used_entry_is_parsed` (`Agent-used: Pearl <club-device:pearl>, Mark <club-device:mark>`);
    - `a_message_without_a_trailer_has_no_agent`.
  - `tests/docs.rs` (direct spawner, a git project with commits that carry trailers, a fake roster agent):
    - `doc_list_returns_every_doc_with_its_body`;
    - `a_big_doc_is_cut_and_doc_read_gives_it_whole`;
    - `the_list_stops_filling_bodies_at_8_mib`;
    - `a_doc_links_its_newest_approval`;
    - `doc_history_lists_commits_newest_first_with_line_counts_and_snapshots`;
    - `doc_history_names_the_agent_and_its_engine_from_the_roster`;
    - `a_merge_publishes_project_files_changed`;
    - `a_symlinked_doc_outside_the_project_is_not_read`;
    - `an_unknown_doc_is_refused_in_words`.

  Run: `cargo nextest run -p dune-core --test docs_meta --test trailer && cargo nextest run -p dune-daemon --test docs`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** `feat(core,daemon): docs tree, reads and history from git`.

### Task 6: The codebase, branches and the host key picker

**Files:**
- Create: `crates/dune-daemon/src/code/{tree.rs,branches.rs,symbols.rs}`, `crates/dune-daemon/src/machines/key_roots.rs`
- Modify:
  - `crates/dune-daemon/src/code/{mod.rs,routes.rs}`;
  - `crates/dune-daemon/src/machines/{host_files.rs,mod.rs}`, and plan 4's SSH handlers (`machines/ssh*.rs`);
  - `crates/dune-daemon/src/config.rs` (`ServiceConfig::keys_dir`), `crates/dune-daemon/src/cli/serve.rs` (`--keys-dir`);
  - `compose.yaml` (a commented `/run/dune-keys` mount);
  - `docs/install/docker.md` ("SSH keys for machines").
- Test: `crates/dune-daemon/tests/{code.rs,git_branches.rs,host_files_roots.rs}`

**Interfaces:**
- Consumes: Task 4 `ProjectOps`; Task 9's `project_settings::effective(..).default_branch` (until Task 9 lands, `CurrentBranch`; Task 9 switches the call); plan 4's `host.files` and SSH handlers.
- Produces:
  - `file.tree`, through `ProjectOps::read(Tree {max_entries: 20_000})`;
  - `file.read`, through `ProjectOps::read(File {path, max_bytes: 2 MiB})`. The guard's words become `forbidden` "That path is outside the project.";
  - `symbol.list` → `[]`;
  - `git.branches`: the default branch first, then the rest by name;
  - `git.branch.create`: the daemon first runs `check_ref_name` for the same words, then the launcher op. Its refusals map to `bad_request` with spec §3.3's words, and it answers the new branch list;
  - **`KeyRoots`:**
    - `KeyRoots::from_config(home: Option<PathBuf>, keys_dir: Option<PathBuf>) -> KeyRoots`;
    - `roots(&self) -> Vec<PathBuf>` (the existing, canonical ones);
    - `contains(&self, path: &Path) -> bool` (after canonicalizing; `false` when that fails);
  - **`host.files` (spec §6):** no path → `{path: <home>, entries: [the roots as dirs]}`; a path → its entries when `contains`, else `[]`;
  - **`machine.ssh.test` and `machine.ssh.add`:** a key path outside the roots → `bad_request` "Pick the key from your SSH keys folder.";
  - `ServiceConfig::keys_dir: Option<PathBuf>`, from `--keys-dir` (env `DUNE_KEYS_DIR`).

- [ ] **Step 1: Write the failing tests.**
  - `code.rs`:
    - `file_tree_answers_the_project_folder`;
    - `file_read_answers_text_binary_and_truncated`;
    - `file_read_outside_the_project_is_forbidden`;
    - `symbol_list_is_empty`.
  - `git_branches.rs`:
    - `branches_list_the_default_first`;
    - `a_branch_is_created_from_another`;
    - `bad_names_existing_names_and_unknown_bases_are_refused_in_words` (each word of spec §3.3);
    - `nothing_is_created_on_a_refusal`.
  - `host_files_roots.rs` (a temp home with `.ssh/id_ed25519`, a keys dir, and a `.ssh/escape -> <data dir>` symlink):
    - `host_files_without_a_path_lists_only_the_roots`;
    - `a_path_outside_the_roots_lists_nothing` (the home itself, `/`, `.ssh/..`);
    - `a_symlink_out_of_ssh_lists_nothing`;
    - `the_keys_dir_is_a_root`;
    - `ssh_add_refuses_a_key_outside_the_roots`.

  Run: `cargo nextest run -p dune-daemon --test code --test git_branches --test host_files_roots`. Expected: FAIL.
- [ ] **Step 2: Implement it.** Write the Docker section: mount the host's `~/.ssh` read-only at `/run/dune-keys` and set `DUNE_KEYS_DIR`.
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** `feat(daemon): file tree, source reads, branches and a narrow key picker`.

### Task 7: Packages: the nixpkgs index, the global set, tools and languages

**Files:**
- Create:
  - `crates/dune-core/src/catalog.rs`, `crates/dune-core/tests/fixtures/catalog.json`;
  - `crates/dune-daemon/src/packages/{index.rs,index_build.rs,search.rs,global.rs,tools.rs,ops.rs}`;
  - `crates/dune-launcher/src/env/{mod.rs,global.rs}`;
  - `crates/dune-daemon/src/agents/{launcher_env.rs,direct_env.rs}`.
- Modify:
  - `crates/dune-core/src/lib.rs`, `crates/dune-daemon/src/packages/{mod.rs,routes.rs}`;
  - `crates/dune-daemon/src/{config.rs (`nix_index`),server/services.rs (start the index build)}`, `crates/dune-daemon/src/cli/serve.rs` (`--nix-index`);
  - `crates/dune-launcher/src/{lib.rs,protocol/project.rs,server.rs}`.
- Test: `crates/dune-core/tests/catalog.rs`, `crates/dune-daemon/tests/{packages_search.rs,packages_global.rs,tools.rs}`, `crates/dune-launcher/tests/global_env.rs`

**Interfaces:**
- Consumes: plan 3's pinned nixpkgs (`ServiceConfig::nixpkgs`, `check_nixpkgs`), its build expression, `send_streaming` and the agent profile path; Task 3 `tool_installs` and `owner_settings`.
- Produces:
  - **`dune_core::catalog`:**
    - `CatalogItem { id: &'static str, name: &'static str, kind: CatalogKind, attrs: &'static [&'static str], logo: &'static str }` with `CatalogKind::{Language, Tool}`;
    - `LANGUAGES` and `TOOLS`, the PWA's 14 and 9 ids with its `ATTRS`;
    - `SETS: &[(&str, &str)]`, the PWA's eight package sets;
    - `catalog_item(id: &str) -> Option<&'static CatalogItem>`.

    `catalog.json` is the PWA's table as JSON. The test compares the two *(plan call: a fixture copied from the PWA, so a drift fails here)*.
  - **The index** (`index.rs`, `index_build.rs`):
    - `IndexEntry { attr: String, name: String, version: String, description: String, set: Option<String> }`;
    - `parse_search_json(text: &str, set: Option<&str>) -> Vec<IndexEntry>` reads `nix search --json` (keys `legacyPackages.<system>.<attr>`, values `pname`, `version`, `description`);
    - `NixIndex` in `AppState` holds `state: NixIndexState` and the entries;
    - `index_build::run(state)`:
      - runs `nice -n 19 nix search --json <pin> ^` and `nix search --json <pin>#<set> ^` for each set, with a 15-minute timeout each;
      - writes `<data dir>/nix-index/<40-hex revision>.jsonl` through a temporary file and a rename;
      - loads an existing file of the current revision without running nix.

      The `nix` binary is found on `PATH`, so tests put a fake script first.
  - **Search** (`search.rs`): `search(index: &NixIndex, query: &Query, limit: usize) -> Vec<NixPackage>`.
    - Catalog items come first when they match, with `kind` `language` or `tool`, their `attrs` and their logo.
    - Then index entries: `library` when `set` is some, else `package`. `id` is the full attribute (`python3Packages.requests`), and `attrs` is `[id]`.
    - Ranking: exact attribute or name, then prefix, then substring, then description substring, then by attribute.
    - `limit` is capped at 50. While the index is not ready, only the catalog answers.
  - **The global set** (`global.rs`):
    - the owner's attributes are stored under `owner_settings` key `global_packages`;
    - `effective_attrs` is the sorted, deduplicated union of the owner's attributes and the attributes of every installed tool;
    - `packages.global.set` checks each attribute with `check_attr` and, when the index is ready, its existence (`bad_request` "`<attr>` is not in nixpkgs."). It stores the list, then builds.
    - A build runs one at a time; a request during a build waits for it, then builds once with the newest list.
    - It publishes `packages.global.updated` at each state.
  - **`packages::GlobalEnvOps`:** `build(&self, attrs: &[String], progress: ProgressSink) -> BoxFuture<'_, Result<(), SpawnError>>`.
  - **The launcher op `BuildGlobalEnv {attrs}`** (`env/global.rs`):
    - `global_env_expr(pin: &str, attrs: &[String]) -> String`, pure, is plan 3's build expression with `name = "dune-global-env"`;
    - `nix build --impure --no-link --print-out-paths --expr <expr>` runs as the agent;
    - then `nix profile add --profile <agent profile> <out path>` runs, then `nix profile remove --profile <agent profile> <the previous dune-global-env element>`.

      The new one is added before the old one is removed, so a failure leaves the old one.
    - Output lines stream back as progress.
  - **Tools** (`tools.rs`):
    - `tool.available` lists the catalog with the `tool_installs` states (`absent` when no row);
    - `tool.install {tool_id}` sets `installing`, rebuilds the global set, then sets `installed` or `failed` with the last error line;
    - `tool.remove` sets `removing`, rebuilds without the tool's attributes (those another installed tool needs stay), then removes the row;
    - each step publishes `tool.updated`, with `tool.progress {tool_id, line, skipped}` lines bounded as plan 3's `engine.progress`;
    - an unknown id is `bad_request` "There is no tool called <id>.".
  - `ServiceConfig::nix_index: bool`, from `--nix-index` (env `DUNE_NIX_INDEX`, default `true`).

- [ ] **Step 1: Write the failing tests.**
  - `catalog.rs`: `the_catalog_matches_the_pwas_ids_and_attrs`.
  - `packages_search.rs`:
    - `search_parses_nix_search_json` (a fixture of three packages and one set member);
    - `search_ranks_exact_then_prefix_then_substring_then_description`;
    - `search_filters_by_kind_and_set`;
    - `search_answers_the_catalog_while_the_index_builds` (`index: building`);
    - `nix_index_off_answers_catalog_only`;
    - `the_index_is_kept_per_revision_and_reused` (the fake `nix` counts its calls: one run per revision, none after a restart);
    - `sets_answer_the_eight_sets`.
  - `packages_global.rs` (a fake `GlobalEnvOps` that records the attributes and can fail):
    - `setting_the_global_set_builds_and_publishes`;
    - `an_unknown_or_malformed_attr_is_refused_before_any_build`;
    - `a_failed_build_keeps_the_previous_env` (state `failed`, message set, the previous attribute list still reported as built);
    - `requests_during_a_build_coalesce_into_one_more_build`.
  - `tools.rs`:
    - `tools_list_their_states`;
    - `tool_install_adds_its_attrs_and_streams_progress`;
    - `tool_remove_keeps_attrs_another_tool_needs`;
    - `an_unknown_tool_is_refused_in_words`.
  - `global_env.rs`:
    - `global_env_expr_is_pinned_and_quoted` (golden);
    - `build_global_env_adds_before_it_removes` (argv goldens in order).

  Run: `cargo nextest run -p dune-core --test catalog && cargo nextest run -p dune-daemon --test packages_search --test packages_global --test tools && cargo nextest run -p dune-launcher --test global_env`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** `feat(core,daemon,launcher): nixpkgs search, the global package set, tools and languages`.

### Task 8: The account: onboarding, logout, the owner profile and engine settings

**Files:**
- Create: `crates/dune-daemon/src/account/{onboarding.rs,profile.rs,engine_settings.rs,auto_update.rs}`, `crates/dune-daemon/src/server/logout.rs`
- Modify:
  - `crates/dune-daemon/src/account/{mod.rs,routes.rs}`;
  - `crates/dune-daemon/src/server/router.rs` (`POST /v1/auth/logout`);
  - `crates/dune-daemon/src/server/services.rs` (start `auto_update`);
  - `crates/dune-daemon/src/agents/connect.rs`: a profile without a model starts with the engine's `model` setting.
- Test: `crates/dune-daemon/tests/{account.rs,logout.rs,engine_settings.rs}`

**Interfaces:**
- Consumes: Task 3 `owner_settings`; plan 3's `engine.available` states and `engine.update`; plan 2's device revoke path and the `dune_device` cookie.
- Produces:
  - **`onboarding.state`** answers `OnboardingState`: the stored choices (default step 0, not done, empty lists), with `installed` = engines in `installed` or `manual` and `installing` = engines in `installing`, by their wire names.
    - `onboarding.save {choices}` validates `step ≤ 3`, catalog ids for tools and languages, and an engine wire name for `default_agent` (`bad_request` with the field named).
    - It stores the choices and publishes `onboarding.updated`. An engine state change publishes it too.
  - **`POST /v1/auth/logout`** takes the token like `/v1/auth/session`. It revokes the device (its sessions close with 1008) and answers 204 with `Set-Cookie: dune_device=; HttpOnly[; Secure]; SameSite=Strict; Path=/; Max-Age=0`. Without a valid token it answers 401.
  - **`owner.profile`** defaults to `{name: "You", picture: None}`, the PWA's default.
    - `owner.profile.set` refuses a name that is empty, over 64 chars or has control chars: `bad_request` "Give yourself a name of up to 64 characters.".
    - It refuses a picture that is not `data:image/(png|jpeg|webp);base64,…` or is over 512 KiB: `bad_request` "Use a PNG, JPEG or WebP picture of up to 512 KiB.".
    - It publishes `owner.profile.updated`.
  - **`engine.settings`** answers one entry per engine kind the PWA offers (`claude-code`, `codex`, `antigravity`), with the defaults `model: None` and `auto_update: true`. `engine.settings.set` stores and publishes `engine.settings.updated`.
  - **`auto_update`:**
    - a task wakes each hour;
    - after 04:00 local time, when `auto_update_last` is not today and no session of that engine is `working`, it runs `engine.update` for each installed engine with `auto_update`, then stores today;
    - the clock is a `Clock` trait in `ServiceConfig`, so tests drive it;
    - local time comes from `jiff` with the bundled tzdb and `TZ` (UTC when unset).

- [ ] **Step 1: Write the failing tests.**
  - `account.rs`:
    - `onboarding_state_computes_installed_from_the_engines`;
    - `onboarding_save_keeps_only_the_choices_and_publishes`;
    - `onboarding_save_refuses_unknown_ids`;
    - `two_connections_see_the_same_onboarding`;
    - `owner_profile_round_trips_and_publishes`;
    - `a_bad_name_or_picture_is_refused_in_words`.
  - `logout.rs`:
    - `logout_revokes_the_device_and_clears_the_cookie`;
    - `after_logout_the_socket_closes_1008_and_the_token_is_refused`;
    - `logout_without_a_token_is_401`.
  - `engine_settings.rs`:
    - `engine_settings_default_to_auto_update_on_and_no_model`;
    - `a_model_setting_reaches_profiles_without_one` (the fake engine's `model` prompt reports it);
    - `auto_update_runs_once_a_day_after_four_for_engines_that_want_it` (a fake clock and a fake engine slot);
    - `auto_update_waits_while_the_engine_works`.

  Run: `cargo nextest run -p dune-daemon --test account --test logout --test engine_settings`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** `feat(daemon): onboarding state, logout, owner profile and engine settings`.

### Task 9: Project settings

**Files:**
- Create: `crates/dune-daemon/src/project_settings/{model.rs,effective.rs,packages.rs,patch.rs}`, `crates/dune-daemon/src/threads/hold.rs`
- Modify:
  - `crates/dune-daemon/src/project_settings/{mod.rs,routes.rs}`;
  - one call each to `project_settings::effective` from:
    - `crates/dune-daemon/src/agents/{seed.rs,for_agent.rs}`: the base, the branch prefix and the mode;
    - `crates/dune-daemon/src/roster/` (the default profile choice, and the profile for an override);
    - `crates/dune-daemon/src/threads/` (`deliver` goes through `hold`);
    - `crates/dune-daemon/src/inbox/` (the pending count);
    - `crates/dune-daemon/src/tasks/` (`run_task`'s default machine);
    - `crates/dune-daemon/src/code/branches.rs` (the default branch).
  - `crates/dune-launcher/src/policy/git.rs`: the worktree branch name takes a prefix, checked as `check_ref_name(prefix + "x")`.
- Test: `crates/dune-daemon/tests/{project_settings.rs,project_settings_effects.rs,project_packages.rs}`

**Interfaces:**
- Consumes: Task 3 `project_settings` store; Task 4 `write_packages` and `read(File)`; plan 3's `project.env.build`; plan 4's `project.machines`; plan 5's roster, `deliver`, `pending_count`.
- Produces:
  - `project_settings::effective(state, project_id) -> Result<Effective, Failure>`. `Effective` is the `ProjectSettings` with the defaults filled:
    - `default_branch`: the stored value, else `CurrentBranch`, else `master`;
    - `branch_prefix`: `dune/`;
    - `max_working`: 6;
    - `isolated_worktrees`: true;
    - `notify`: `approvals`;
    - the effective policy of spec §3.6 for the three B2 fields;
    - `repo_path`: the project folder as the agent sees it (`/work/<name>`).
  - **`project.settings.set {patch}`** validates every field before storing any (`patch.rs`). The words, all `bad_request` unless named:
    - `description` ≤ 2 000 chars;
    - `default_branch` and `orchestrator_branch` must exist (empty allowed for the second): "There is no branch called <b>.";
    - `branch_prefix` must pass the prefix check: "`<p>` cannot start a branch name.";
    - `max_working` 1–64: "Use a whole number from 1 to 64.";
    - `default_engine` must be an engine wire name;
    - `agents` keys must be live agents of the project;
    - `repo_path`: spec §3.6's words;
    - `approve_deploys`, `merge_branches` and `permissions` differing from the effective value: `not_available` "Approval rules are not available yet.";
    - an override setting `auto_approve`, `max_steps` or `reviews`: `not_available` "These agent settings are not available yet.".

    It publishes `project.settings.updated`.
  - **`packages`** (`packages.rs`):
    - `parse_packages_file(text: &str) -> ParsedPackages { attrs: Vec<String>, generated: bool }`: `generated` when the first line is the marker; `attrs` from the first `with pkgs; [ … ]` list, else empty;
    - the read reports `packages_editable = generated || the file is missing`;
    - a write with `packages_editable` false is `conflict` "`.dune/packages.nix` was written by hand; edit it in the repo.";
    - else it calls `write_packages`, then runs `project.env.build`, then publishes `project.files.changed`.
  - **Effects** (spec §3.6, "Behaviour now"):
    - a new worktree branch is `<branch_prefix><session id>`;
    - an agent session's base is `orchestrator_branch` for the orchestrator (when set), else `default_branch`;
    - `isolated_worktrees: false` starts agent sessions in `project-root` mode;
    - the default profile prefers the oldest profile of `default_engine`;
    - `hold.rs`: a per-project FIFO of deliveries in memory. A delivery waits when its agent is `paused`, or when it would start a turn while `max_working` agents of the project are working. A waiting delivery goes out, oldest first, when a turn of that project ends or an agent is unpaused. Seen receipts are written when it goes out *(plan call: a daemon restart drops the waiting deliveries, whose messages stay in their threads)*;
    - `pending_for_owner` counts by `notify`;
    - override `machine` is `run_task`'s machine when the call names none;
    - override `engine` and `model` pick the profile at the agent's next session start. When the model differs from the base profile's, it uses, or creates once, a copy named `<profile> · <model>`.

- [ ] **Step 1: Write the failing tests.**
  - `project_settings.rs`:
    - `settings_read_the_defaults_and_the_checked_out_branch`;
    - `a_patch_validates_each_field_in_words` (one case per word above);
    - `a_refused_patch_changes_nothing`;
    - `repo_path_is_read_only`;
    - `approval_fields_answer_not_available`;
    - `b2_override_fields_answer_not_available`;
    - `the_patch_publishes_project_settings_updated`.
  - `project_settings_effects.rs` (fake engine agents, plan 5's roster):
    - `new_worktrees_branch_from_the_default_branch_with_the_prefix`;
    - `the_orchestrator_works_on_its_branch`;
    - `isolated_worktrees_off_starts_agents_in_the_project_root`;
    - `the_default_engine_picks_the_default_profile`;
    - `deliveries_over_max_working_wait_their_turn` (cap 1, two agents mentioned: the second prompt goes out after the first turn ends);
    - `a_paused_agent_gets_its_deliveries_when_unpaused`;
    - `notify_decides_the_pending_count`;
    - `an_engine_and_model_override_picks_or_makes_the_profile`;
    - `a_machine_override_is_run_tasks_default`.
  - `project_packages.rs`:
    - `packages_written_by_dune_are_editable_and_rebuild_the_env`;
    - `a_hand_written_packages_file_is_read_only_and_a_write_is_a_conflict`;
    - `a_missing_packages_file_is_editable`;
    - `render_and_parse_round_trip`.

  Run: `cargo nextest run -p dune-daemon --test project_settings --test project_settings_effects --test project_packages`. Expected: FAIL.
- [ ] **Step 2: Implement it.** Switch Task 6's default branch call to `effective`.
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** `feat(daemon,launcher): project settings with their effects`.

### Task 10: Pages whose engine comes later

**Files:**
- Create: `crates/dune-core/src/skills.rs`, `crates/dune-daemon/src/capabilities/skills.rs`, `crates/dune-daemon/src/quota/limits_list.rs`
- Modify:
  - `crates/dune-core/src/lib.rs`;
  - `crates/dune-daemon/src/capabilities/{mod.rs,routes.rs}`, `crates/dune-daemon/src/views/{mod.rs,routes.rs}`, `crates/dune-daemon/src/quota/{mod.rs,routes.rs}`;
  - `crates/dune-daemon/src/config.rs` (`ServiceConfig::skills_dir`), `crates/dune-daemon/src/cli/serve.rs` (`--skills-dir`).
- Test: `crates/dune-core/tests/skills.rs`, `crates/dune-daemon/tests/{capabilities.rs,later_pages.rs}`

**Interfaces:**
- Consumes: Task 4 `ProjectOps::read(Skills)`.
- Produces:
  - `dune_core::skills::parse_skill_md(folder: &str, text: &str) -> (String, String)`: `name` and `description` from the YAML frontmatter, else the folder name and the first non-heading line, cut at 200 chars.
  - **`skill.list {project_id}`:**
    - global skills come from `ServiceConfig::skills_dir` (`--skills-dir`, env `DUNE_SKILLS_DIR`, default `$HOME/.dune/skills`), read by the daemon itself since that folder is the daemon's own, not following symlinks;
    - project skills come through the sandbox;
    - `id` is `<name>` for a global skill and `<project>:<name>` for a project one;
    - `path` is `~/.dune/skills/<name>/SKILL.md` or `.dune/skills/<name>/SKILL.md`;
    - with a project, a project skill hides a global one of the same name (DESIGN §24).
  - `mcp_server.list` → `[]`.
  - `capability.set` → `not_available`: "Skill settings are not available yet." for a skill id, "MCP servers are not available yet." otherwise.
  - `view.list` → `[]`; `view.option.set` → `not_available` "Views are not available yet."
  - `limits.list` → `[]`.

- [ ] **Step 1: Write the failing tests.**
  - `skills.rs`:
    - `skill_frontmatter_gives_name_and_description`;
    - `a_skill_without_frontmatter_takes_its_folder_name`.
  - `capabilities.rs`:
    - `global_skills_come_from_the_skills_dir`;
    - `project_skills_come_through_the_sandbox`;
    - `a_project_skill_hides_a_global_one_of_the_same_name`;
    - `mcp_servers_are_empty`;
    - `capability_writes_answer_not_available_in_words`.
  - `later_pages.rs`:
    - `views_symbols_and_limits_are_empty`;
    - `view_option_writes_answer_not_available`.

  Run: `cargo nextest run -p dune-core --test skills && cargo nextest run -p dune-daemon --test capabilities --test later_pages`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** `feat(core,daemon): skills from disk and the empty pages of later engines`.

### Task 11: Live adapters for the project, its people and its work

**Files:**
- Create, under `web/src/lib/adapters/live/`:
  - `fake-transport.ts`: the test double for every adapter test;
  - `optimistic.ts`: optimistic writes with a toast;
  - `workspace/{index.svelte.ts,projects.ts,threads.ts,messages.ts,inbox.ts,docs.ts,code.ts,later.ts,overview.ts}`;
  - `agent-admin.ts`;
  - `agent-sessions.svelte.ts`, `session-steps.ts`;
  - `work-items.svelte.ts`;
  - `agent-notes.svelte.ts`;
  - `commands.ts`;
  - `compose-work.ts`.
- Move with `git mv` into `web/src/lib/adapters/fixtures/`, with their tests and seeds:
  - `workspace.ts` and its `workspace-seed*.ts`;
  - `agent-changes.ts`, `agent-sessions.ts`, `agent-sessions-seed.ts`;
  - `work-items.ts`, `work-items-seed.ts`, `work-items-details.ts`;
  - `agent-notes.ts`;
  - `conversations.ts` (A2's live version already exists);
  - `demo-replies.ts`, `state-machines-seed.ts`.

  Keep the types the screens import where they are: move each exported type to a `types/` module that the fixture and the live version both import, so no component import changes *(plan call)*.
- Modify:
  - `web/src/lib/adapters/{index.ts,commands.ts,agent-ids.ts}`;
  - `web/src/lib/adapters/live/index.ts`;
  - `docs/frontend/integration-notes.md`.
- Test, under `web/src/lib/adapters/live/`: `workspace/*.test.ts`, `agent-admin.test.ts`, `agent-sessions.test.ts`, `work-items.test.ts`, `agent-notes.test.ts`, `commands.test.ts`, `optimistic.test.ts`

**Interfaces:**
- Consumes: A2's `Transport`, `KeyedCache`, `fromErrorData`; the generated types of plans 4 and 5 and of Task 2; the PWA's `toastError` (`notices/toasts.svelte.ts`) and `parseMachines` (`machine-format.ts`).
- Produces:
  - **`fake-transport.ts`:** `fakeTransport(answers: Partial<{ [K in Command['kind']]: (command: Extract<Command, { kind: K }>) => Reply | AppError }>): Transport & { sent: Command[]; emit(event: Event): void; resync(): void; setStatus(status: ConnectionStatus): void }`. An unanswered kind rejects with `appError('not_available', '<kind>')`.
  - **`optimistic.ts`:** `optimistic<T>(cache: { get(): T; set(value: T): void }, next: T, send: () => Promise<unknown>, what: string): void`. It sets `next` at once, sends, and on rejection restores the value it replaced and calls `toastError(error, retry)` with a retry that runs the same write again.
  - **`workspace/index.svelte.ts`:** `liveWorkspace(deps: { transport: Transport; loads: LoadRegistry }): WorkspaceAdapter`, assembled from the files of its folder, one per group of spec §2's rows:
    - `projects.ts`: `projects`;
    - `threads.ts`: `threads`, `closedCount`;
    - `messages.ts`: `messages`, `post`, `approvalState`, `approve`;
    - `inbox.ts`: `inbox`;
    - `docs.ts`: `docs`, `docHistory`, `stateMachines`;
    - `code.ts`: `files`, `worktrees`, `machines`;
    - `later.ts`: `views`, `viewOptions`, `setViewOption`, `skills`, `symbols`, `limits`;
    - `overview.ts`: the composite `overview:{p}` loader.

    It registers the loaders of every key in those rows. It maps the wire to the PWA's types:
    - `DocEntry` → the PWA's `DocEntry` (`projectId`, `folder`, `kind`, `approval`);
    - `DocCommit` → `DocCommit`;
    - `FileNode` → `FileNode`;
    - `Worktree` is derived as spec §2 says, with `agent` the agent's name and `machine` the running run's machine id, else `null`.

    `project.files.changed` reloads `docs:{p}` and `files:{p}` when they are loaded, at most once per 500 ms.
  - **`agent-admin.ts`:** `liveAgentAdmin(deps): AgentAdminAdapter`.
    - `rename` returns "Give it a name." or "`<to>` is taken in this project." from the cached roster, ignoring case, without sending; else it renames optimistically with `agent.update {agent_id, patch: {name}}`.
    - `remove` sends `agent.remove`.
    - `idOf` is the cached `Agent.id`.
  - **`session-steps.ts`:** `stepsOf(items: SessionItem[]): SessionStep[]`:
    - `user` → `prompt`, with `who` parsed from `[dune] <who> in …` (the rest after the first line is the text), else `owner`;
    - `thought` → `thinking`;
    - `agent` → `text`;
    - `tool` → `tool`, with `name` = title, `summary` = command or title, `status`, `output`, and `machine` = `task.machine_id`;
    - `error` → `text` `Error: <text>`;
    - other kinds are skipped.

    Each step takes the `at` of the nearest user item before it.
  - **`agent-sessions.svelte.ts`:** `liveAgentSessions(deps): AgentSessionsAdapter`. Its key is `session:{p}/{agent name}`, resolved to `Agent.session_id`. `send` is `session.steer` on that session, and rejects with "<name> has no session yet." when there is none.
  - **`work-items.svelte.ts`:** `liveWorkItems(deps): WorkItemsAdapter` on plan 5's `work_item.*`. `update` and `react` are optimistic; `comment` is async.
  - **`agent-notes.svelte.ts`:** `liveAgentNotes(deps): AgentNotesAdapter`, keyed `notes:{p}/{agent}`, with names mapped to ids through the roster of `p`. `add`, `edit` and `remove` are optimistic, through `memory.save` and `memory.delete`.
  - **Seam modules** keep their exports and gain `bindLive(source)`, which `startLive` calls in live mode:
    - `commands.ts`: `duneCommands()` reads the cached `command.list`;
    - `agent-ids.ts`: ids come from the roster.
  - **`compose-work.ts`:** `composeWork(deps): { workspace; agentAdmin; agentSessions; workItems; agentNotes }`. `startLive` returns these too, and `index.ts` exports them in live mode.

- [ ] **Step 1: Write the failing tests.** Each against `fakeTransport`:
  - `optimistic.test.ts`: `a_refusal_restores_the_value_and_toasts_the_daemons_words`, `try_again_repeats_the_write`.
  - `workspace/*.test.ts`:
    - `projects_load_from_project_list_and_follow_project_updated`;
    - `threads_carry_closed_counts`;
    - `messages_load_the_newest_page_and_append_posts`;
    - `post_sends_parts_and_rejects_with_the_daemons_error`;
    - `approve_is_optimistic_and_reverts_with_a_toast`;
    - `inbox_filters_by_project_on_the_client`;
    - `docs_map_to_doc_entries_and_reload_on_files_changed`;
    - `doc_history_maps_commits`;
    - `files_map_to_file_nodes`;
    - `worktrees_are_derived_from_sessions_agents_and_runs`;
    - `state_machines_come_from_machine_docs`;
    - `later_pages_read_empty_and_writes_toast_not_available`;
    - `a_resync_clears_every_cache`.
  - `agent-admin.test.ts`:
    - `rename_answers_words_from_the_cache_first`;
    - `a_server_conflict_reverts_the_rename`;
    - `id_of_is_the_real_agent_id`.
  - `agent-sessions.test.ts`:
    - `steps_map_transcript_items`;
    - `a_delivered_prompt_names_its_author`;
    - `send_steers_the_agents_session`;
    - `an_agent_without_a_session_has_no_steps_and_send_rejects_in_words`.
  - `work-items.test.ts`:
    - `list_has_labels_and_updated_at`;
    - `description_and_activity_come_from_work_item_get`;
    - `update_is_optimistic`;
    - `comment_rejects_with_words`;
    - `react_toggles`.
  - `agent-notes.test.ts`:
    - `notes_list_by_agent_name_and_kind`;
    - `add_edit_and_remove_send_memory_commands`.
  - `commands.test.ts`: `dune_commands_come_from_command_list`.

  Run: `cd web && bunx vitest run src/lib/adapters/live`. Expected: FAIL.
- [ ] **Step 2: Implement the live adapters.** Then move the local ones into `fixtures/` with their tests. Run: `cd web && bunx vitest run`. Expected: PASS, the whole suite.
- [ ] **Step 3: File the frontend notes** in `docs/frontend/integration-notes.md`:
  - the docs screen has no state for a doc cut at 512 KiB (`truncated`); the adapter loads it whole with `doc.read` when it is opened;
  - the file tree has no "more files not shown" state (`truncated`);
  - "seen by" and participants stay names, as plan 5 rules.
- [ ] **Step 4: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0 (knip finds no dead fixture).
- [ ] **Step 5: Commit.** `feat(web): live workspace, roster, agent sessions, work items and notes`.

### Task 12: Live adapters for machines, setup, settings and the rest

**Files:**
- Create, under `web/src/lib/adapters/live/`:
  - `machine-settings.svelte.ts`, `machine-join.svelte.ts`, `machine-usage.ts`, `host-files.svelte.ts`;
  - `terminals.svelte.ts`;
  - `setup.svelte.ts`, `install-progress.ts`;
  - `project-settings.svelte.ts`;
  - `source-files.svelte.ts`, `git.svelte.ts`, `nix-packages.svelte.ts`, `capabilities.svelte.ts`;
  - `account.svelte.ts` (owner profile, global packages, engine settings);
  - `compose-settings.ts`.
- Create: `web/src/lib/adapters/terminals.ts`: the new seam, with the interface and a local version over the PWA's `DemoShell`.
- Move with `git mv` into `web/src/lib/adapters/fixtures/`, with their tests:
  - `machine-settings.ts`, `machine-join.ts`, `host-files.ts`;
  - `setup.ts`, `project-settings.ts`;
  - `source-files.ts` and its `source-seed-*.ts`;
  - `git.ts`, `nix-packages.ts`, `nix-packages-seed.ts`;
  - `capabilities.ts`.

  Their exported types stay importable from the same paths (Task 11's `types/` rule).
- Modify:
  - `web/src/lib/adapters/{index.ts,auth.ts,machine-usage.ts,owner-profile.svelte.ts,live/mode.ts,live/index.ts,live/session.ts}`;
  - `web/src/lib/settings/global-packages.svelte.ts`, `web/src/lib/settings/agents/engine-prefs.svelte.ts`;
  - `docs/frontend/integration-notes.md`.
- Test, under `web/src/lib/adapters/live/`: one `*.test.ts` beside each new file, plus `mode.test.ts` and `compose.test.ts`

**Interfaces:**
- Consumes: Task 11's `fakeTransport`, `optimistic` and `bindLive` pattern; plan 4's machine and terminal wire; Tasks 2–10.
- Produces:
  - **`machine-settings.svelte.ts`:** `liveMachineSettings(deps): MachineSettingsAdapter`.
    - `get` reads `Machine.settings` and `name` from the `machines` cache.
    - `set` sends `machine.update {machine_id, patch}` optimistically.
    - `history(id)` comes from `machine.history`, mapped to the PWA's `MachineUse`.
    - `machineUse[:{p}]` loads `machine.history` for every machine and filters by `project_id` on the client.
  - **`machine-usage.ts`:** `usageHistory(machine, now)` reads the cached `machine.usage.history` of the last 24 h, loaded once per machine and kept fresh by `machine.updated`. The demo synthesis stays only in `fixtures/`.
  - **`machine-join.svelte.ts`:**
    - `command(platform)` returns the cached command while `expires_at` is ahead, else `''` and fetches `machine.join.command` (the cache is reactive);
    - `watch(onnode)` follows `machine.join.pending`;
    - `approve` is optimistic;
    - `test` is async, answering `error` or `null`;
    - `addSsh` is optimistic.
  - **`host-files.svelte.ts`:** it fetches `host.files {}` at connect, so `home()` is ready before a screen asks; `home()` returns `''` until then. `list(path)` answers per-path cached entries and loads the rest.
  - **`terminals.ts` (seam):**
    ```ts
    export type TerminalLink = { runId: string; write(data: Uint8Array): void; resize(cols: number, rows: number): void; close(): void };
    export type TerminalsAdapter = {
      tabs(projectId: string): TaskRun[];
      open(projectId: string, machineId: string, cols: number, rows: number, onData: (data: Uint8Array) => void): Promise<TerminalLink>;
      attach(runId: string, control: boolean, onData: (data: Uint8Array) => void): Promise<TerminalLink>;
      cancel(runId: string): void;
    };
    ```
    - `terminals.svelte.ts` builds it on `terminal.open`, `terminal.attach` (replaying from 0 for a new view), `terminal.resize`, `terminal.detach`, `task.cancel`, `task.list` (key `terminals:{p}`) and the binary frames of the stream that `terminal.attached` names.
    - `terminal.lagged` re-attaches from its offset.
    - The local version wraps `DemoShell`.
  - **`install-progress.ts`:** `nextPercent(pct: number): number` = `pct + (95 - pct) * 0.08`, rounded down, never above 95.
  - **`setup.svelte.ts`:**
    - `state()` answers the cached `onboarding.state`, mirrored in local storage under `dune.onboarding-mirror` for a cold start;
    - `save` is optimistic through `onboarding.save`, with `installed` and `installing` left out;
    - `install(id, onProgress)` sends `engine.install`, feeds `nextPercent` on each `engine.progress` of that engine, and resolves `installed` (after `onProgress(100)`) or `failed` on `engine.updated`.
  - **`session.ts` (from A2):** a successful login waits up to 5 s for `onboarding.state` before it resolves (spec §3.5). `signOut` posts `/v1/auth/logout`, then clears the marker and stops the transport.
  - **`project-settings.svelte.ts`:**
    - `get(p)` merges `project.settings`, the orchestrator's name from the roster, and the `off` machines of `project.machines` into the PWA's `ProjectSettings`, with `agents` keyed by name and `maxWorking` as a string;
    - `set(p, key, value)` routes by key, optimistically:
      - `orchestrator` → `agent.update {orchestrator: true}`;
      - `blockedMachines` → one `project.machines.set` per change (unblock to the kind default);
      - any other key → `project.settings.set {patch}`.

      A `not_available` refusal reverts with a calm toast.
  - **`source-files.svelte.ts`:** `read(p, path)` answers the cached text, or `undefined` while loading, for a binary file, or for a refusal. The cache is reactive, so the screen fills in.
  - **`git.svelte.ts`:**
    - `branches` comes from the cached `git.branches`;
    - `create` returns `branchError(name, cached)` words without sending, else adds the branch optimistically, sends `git.branch.create`, and returns `null`.
  - **`nix-packages.svelte.ts`:**
    - `search(query)` answers the exact query's cached result, else the last result while one request for the newest query is in flight, the newest winning;
    - `sets()` comes from `nix.sets`, fetched at connect;
    - `icon` stays the PWA's choice for entries without a logo.
  - **`capabilities.svelte.ts`:**
    - `skills` comes from `skill.list` (`skills[:{p}]`), and `mcpServers` from `mcp_server.list`;
    - `enabled` is `true`;
    - `setEnabled` and `setTarget` send `capability.set` and toast its `not_available`.
  - **`account.svelte.ts`:** the three seams' `bindLive` sources. `owner.profile`, `packages.global` and `engine.settings` load at connect and follow their events. `setOwnerProfile`, `setGlobalPackages` and `setEnginePref` send optimistically.
  - **`live/mode.ts`:** `local` only in `vite dev` with `VITE_DUNE_ADAPTER=local` (Task 1's final rule).
  - **`compose-settings.ts`** returns the adapters above, and `index.ts` exports every adapter from `startLive` in live mode.

- [ ] **Step 1: Write the failing tests.** Each against `fakeTransport`:
  - `machine-settings.test.ts`:
    - `get_reads_machine_settings_and_set_sends_a_patch`;
    - `history_maps_machine_uses`;
    - `machine_use_for_a_project_filters_on_the_client`.
  - `machine-usage.test.ts`: `usage_history_comes_from_machine_usage_history`.
  - `machine-join.test.ts`:
    - `command_is_cached_until_it_expires`;
    - `watch_hears_pending_nodes`;
    - `test_answers_words_or_null`;
    - `add_ssh_reverts_and_toasts_on_refusal`.
  - `host-files.test.ts`:
    - `home_is_ready_before_a_screen_asks`;
    - `list_caches_per_path`.
  - `terminals.test.ts`:
    - `open_attaches_a_stream_and_bytes_flow_both_ways`;
    - `resize_sends_terminal_resize`;
    - `a_lagged_viewer_reattaches_from_its_offset`.
  - `setup.test.ts`:
    - `state_mirrors_the_daemon_and_survives_a_cold_start`;
    - `install_turns_progress_lines_into_a_rising_percentage`;
    - `a_failed_install_resolves_failed`.
  - `session.test.ts`:
    - `login_waits_for_the_onboarding_state`;
    - `sign_out_posts_logout_then_clears_the_marker`.
  - `project-settings.test.ts`:
    - `get_merges_settings_roster_and_machine_access`;
    - `set_routes_each_key`;
    - `max_working_maps_between_string_and_number`;
    - `a_not_available_write_reverts_with_a_calm_toast`.
  - `source-files.test.ts`:
    - `read_is_undefined_until_loaded_then_reactive`;
    - `binary_files_read_as_undefined`.
  - `git.test.ts`:
    - `branches_come_from_git_branches`;
    - `create_answers_words_from_the_cache_then_sends`.
  - `nix-packages.test.ts`:
    - `search_answers_the_exact_query_or_the_last_result_while_loading`;
    - `only_the_newest_query_is_in_flight`;
    - `sets_come_from_nix_sets`.
  - `capabilities.test.ts`:
    - `skills_come_from_skill_list`;
    - `mcp_is_empty`;
    - `set_enabled_toasts_not_available`.
  - `account.test.ts`:
    - `owner_profile_follows_the_daemon`;
    - `global_packages_set_sends_and_follows`;
    - `engine_prefs_follow_engine_settings`.
  - `mode.test.ts`: `production_is_always_live_and_local_needs_dev`.
  - `compose.test.ts`: `start_live_returns_every_adapter_index_exports`.

  Run: `cd web && bunx vitest run src/lib/adapters/live`. Expected: FAIL.
- [ ] **Step 2: Implement the live adapters, the seam and the bindings.** Then move the local ones into `fixtures/`. Run: `cd web && bunx vitest run`. Expected: PASS.
- [ ] **Step 3: File the frontend notes** in `docs/frontend/integration-notes.md`:
  - **terminals:** switch `project/terminal/sessions.svelte.ts` and `tasks.svelte.ts` from `DemoShell` to `adapters/terminals.ts`; until then terminals stay the demo;
  - the project settings' repository-folder picker should show a read-only path (spec §3.6);
  - the packages list has no read-only state for a hand-written `.dune/packages.nix` (`packages_editable`);
  - the approval-rule rows answer "not available yet" on change, and could show that before a change;
  - the packages search has no "index building" hint (`index`);
  - the source view shows nothing for a binary file;
  - `AddSsh` computes its start folder once, from `hostFiles.home()`;
  - the service worker is still off (`register: false`), and a content security policy waits for SvelteKit's CSP mode.
- [ ] **Step 4: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0.
- [ ] **Step 5: Commit.** `feat(web): live machines, terminals, setup, settings, packages and capabilities`.

### Task 13: End to end, docs, the Docker smoke and the owner's check

**Files:**
- Create:
  - `web/src/lib/adapters/live/e2e/{project.e2e.ts,settings.e2e.ts}`;
  - `scripts/smoke-docker-integration.sh`, sourced by `scripts/smoke-docker.sh` after the agents checks.
- Modify:
  - `scripts/{e2e-web.sh,smoke-docker.sh}`;
  - `docs/install/{docker.md,devbox.md}`;
  - `docs/DESIGN.md`:
    - §20: the PWA is wired; the fixtures are dev-only;
    - §24: stage A lists skills only;
    - §25.2: the onboarding API is live, logins still manual;
    - §25.3: the global package set;
  - `docs/superpowers/specs/2026-12-27-frontend-integration-design.md` (the plan links);
  - `docs/ROADMAP.md` (the A5 row links this plan and the spec).

**Interfaces:**
- Consumes: everything above, and A2's `scripts/e2e-web.sh`.

- [ ] **Step 1: Write the real-daemon tests.** They run with `scripts/e2e-web.sh`, against `dune serve --unsandboxed-agents` and the fake engine, through `startLive`'s adapters only:
  - `project.e2e.ts`:
    - `a_project_shows_its_docs_files_branches_and_history`: create a project, commit `docs/specs/a.md` with an `Agent-used` trailer, then read `docs`, `files`, `docHistory`, `git.branches` and create a branch;
    - `the_owner_posts_in_the_chat_and_an_agent_answers` (plan 5's fake `thread_post`);
    - `approving_a_merge_from_the_thread_clears_the_inbox`;
    - `a_reconnect_resumes_every_open_key`.
  - `settings.e2e.ts`:
    - `project_settings_round_trip_and_refuse_in_words`;
    - `owner_profile_and_engine_prefs_round_trip`;
    - `nix_search_answers_the_catalog_without_an_index` (`DUNE_NIX_INDEX=off`);
    - `skills_list_the_skills_dir`;
    - `logout_signs_the_device_out`.

  Run: `scripts/e2e-web.sh`. Expected: PASS. Commit with `test(web): the live adapters against a real daemon`.
- [ ] **Step 2: Write the smoke checks.** `check_integration` uses `dune client` against the real launcher, in the `smoke-agents` project of the earlier checks:
  1. `doc.list` shows a doc committed by the smoke. `doc.history` names the trailer's agent.
  2. `file.read` of `README.md` answers its text. `file.read` of a symlink to `/var/lib/dune/dune.db` is `forbidden`, and the holder's sandbox never had that file.
  3. `git.branch.create` of `smoke/x` from the default branch works. `-x` is refused in words.
  4. `packages.global.set ["hello"]` ends `ready`, and a new session's agent finds `hello` on `PATH` (the plan 3 wrapper-engine trick).
  5. `tool.install gh` ends `installed`, and `tool.remove gh` ends `absent`.
  6. `host.files` without a path lists only the roots.
  7. `POST /v1/auth/logout` with the cookie answers 204, then `GET /v1/auth/session` answers 401.
  8. The PWA build answers `/` with `no-cache` (A2's check still passes).

  Run: `DOCKER_HOST=ssh://<devbox> scripts/smoke-docker.sh`. Expected: `smoke ok`.
- [ ] **Step 3: Update the docs** as listed in Files:
  - `docker.md`: the new settings (`DUNE_KEYS_DIR`, `DUNE_SKILLS_DIR`, `DUNE_NIX_INDEX`), the nix index's disk and first-start cost, and the global package set;
  - `devbox.md`: everything is live now, and what stays manual: engine logins, and profiles until onboarding creates them.

  Run `timeout 5 wl-copy < <file> || true` after each DESIGN or spec edit.
- [ ] **Step 4: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0.
- [ ] **Step 5: Commit.** `test(docker): the frontend integration end to end` and `docs: dune is usable from the PWA`.
- [ ] **Step 6: The owner's end-to-end check (manual, not automated).** This is the "dune usable" exit of stage A (ROADMAP §1). On the devbox, at `https://<domain>`, from the PWA only, except for engine logins:
  1. **Onboarding:** sign in on a fresh browser. Onboarding shows the instance's real state; install a language and a tool and watch the progress; finish.
  2. **Conversations:** a Home conversation with Claude, then with Codex.
  3. **A project:**
     - import a real project;
     - run `/init` from the Chat, and read the team it made and the package set;
     - ask Pearl for a small feature, watch the thread and the agents' sessions, and answer a question in the thread;
     - approve the merge from the thread, and see the Inbox clear and the commit on the base.
  4. **Knowledge:**
     - browse the docs and open one's history, with the agent named;
     - browse the code tree and open a file;
     - create a branch in the project settings;
     - change the default branch and the worktree setting.
  5. **Machines:**
     - add an SSH target with a key picked from the keys folder;
     - open a terminal on the devbox (after the frontend's terminal switch; until then, record it as pending on that note);
     - see a `run_task` tab of an agent.
  6. **Settings:**
     - set the owner's name and picture;
     - add a package to the global set and see it on an agent's `PATH`;
     - set an engine's default model;
     - see Skills list the files in `~/.dune/skills`;
     - see MCP servers, Views and limits show their calm empty or "not available yet" states.
  7. **Sign out**, and see the device gone from another device's list.

  Record the result in the PR description. From here on, problems go into dune as work items (ROADMAP §3 rule 2).
