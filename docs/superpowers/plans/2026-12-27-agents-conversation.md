# Agents and Conversation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give dune its named agents and let the owner talk to them. This plan adds:
- a real roster per project, with stable agent ids, an orchestrator and one default team that `/init` creates;
- agents that run as sessions, one each, in their own worktrees;
- threads where the owner posts, routed to the orchestrator or to the mentioned agents, and where agents reply through dune's MCP tools;
- markdown with directives as the source of every message;
- the Inbox, with `ask_owner`, `notify_owner` and the plan, merge and deploy approvals;
- work items with update, labels, threaded comments, reactions and an activity timeline;
- agent notes, in a project and a global layer;
- `tool_info`, `tool_search`, `tool_enable` and the core and extended tool tiers;
- the first cut of the session preamble.

**Architecture:**
- **Five new daemon domains** (ROADMAP §3 rule 5):
  - `roster/`: agents, teams, the orchestrator and status;
  - `threads/`: threads, posts, routing, delivery and replies;
  - `inbox/`: owner requests and approvals;
  - `work/`: work items and their activity;
  - `notes/`: agent notes as files.

  `agents/` keeps sessions, and gains only "the session of an agent" and the preamble.
- **The body is the source.** A message is markdown with directives. The parser lives in `dune-core`, with JSON fixtures the frontend's parser can share. `MessagePart`s are derived when a message is read.
- **Delivery reuses plan 4.** Routed messages, answers and approvals reach agents through plan 4's `agents::deliver`, which steers, prompts, revives or queues.
- **Agent tools live in `dune-mcp`**, one module per family with a manual beside each tool. They reach the daemon through plan 3's MCP bridge. The daemon's `mcp::tools::dispatch` routes them by domain.
- **The roster is in the store** in stage A, so the owner's renames and removals never need a commit. Files under `.dune/teams/` come in B2 without changing the wire.

This is plan 5 and the A4 block of `docs/ROADMAP.md`. It follows plan 3 (`2026-12-25-agent-services.md`, Tasks 1–16 and 19) and plan 4 (`2026-12-27-machines.md`). B2 keeps leases and dependencies, delivery levels, the loop guard, presence and the merged view, the full memory system with the Memory page, and the approval policy engine *(coordinator ruling)*.

**Tech Stack:** what plans 3 and 4 use. No new dependencies.

**Spec:**
- `docs/superpowers/specs/2026-12-27-agents-conversation-design.md`, the contract this plan argues from: messages, the roster, agents as sessions, conversation, the inbox, work items, notes, tools, the preamble, the shapes the PWA expects, and the conflicts settled.
- `docs/DESIGN.md` §9, §9.1, §10, §11.9, §12, §22, §22.1 and §23, as reworked on `feature/frontend` (merged before this plan starts).
- `docs/superpowers/specs/2026-12-26-agent-tools-design.md` §2.0, §2.8 and §2.17.
- `docs/superpowers/specs/2026-12-25-agent-memory-design.md` §3.1 (the slug) and §3.4 (the file shape).
- The PWA adapters on `feature/project-screen`: `web/src/lib/adapters/{workspace.ts,agent-ids.ts,agent-changes.ts,agent-notes.ts,agent-sessions.ts,work-items.ts,work-items-details.ts,commands.ts}` and `web/src/lib/components/directives.ts`.

## Global Constraints

- English only: code, identifiers, comments, docs, commit messages, file and folder names.
- License AGPL-3.0-only: `license = "AGPL-3.0-only"` in every crate.
- Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`, `ci:`, `perf:`, `build:`, optional scope, several separated by commas). `scripts/check-commits.sh` enforces it.
- GitFlow:
  - work on `feature/agents-conversation`, branched from `master` after plan 4 and the frontend's DESIGN rework are merged *(plan call)*;
  - merge into `master` by pull request only, with the owner's permission;
  - never commit to `main` or `master`.
- Every source file ≤ 300 lines. Function cognitive complexity ≤ 15. New behavior goes into new files, named in each task. Task 1 measures the files below on the branch and splits those this plan grows, into the files named here *(plan call: plans 3 and 4 are still to land, so the counts are today's on `feature/agent-services`)*:

  | File (lines today) | Grown by Tasks | Extraction in Task 1 |
  |---|---|---|
  | `dune-proto/src/reply.rs` (88, plus plans 3 and 4) | 3 | becomes `reply/mod.rs`; variants with more than one field become newtypes over structs in `reply/<domain>.rs`, as plan 4 did for commands |
  | `dune-proto/src/event/decode.rs` (119, plus plans 3 and 4) | 3 | becomes `event/decode/mod.rs`; each domain's arms move to `event/decode/<domain>.rs` |
  | `dune-daemon/src/agents/projects.rs` (245) | 7, 8 | `agents/project_rows.rs` takes `insert_row`, `set_path` and `release` |
  | `dune-daemon/src/agents/manager.rs` (281) | 7 | the start path for an agent is a new file, `agents/for_agent.rs`; `manager.rs` gains one arm |
  | `dune-daemon/src/agents/ids.rs` | 6–12 | moves to `crate::ids`, so every domain uses one id helper |
  | `dune-daemon/src/mcp/tools.rs` (plans 3 and 4) | 9–12 | keeps only the router: each domain exports `mcp::handles(tool) -> bool` and `mcp::dispatch`; the task arms move to `tasks/mcp.rs`, which plan 4 already has, and plan 3's `env_build` arm moves to `agents/mcp.rs` |
  | `dune-mcp/src/tools/mod.rs` (plans 3 and 4) | 5, 9–12 | `tools/registry.rs` takes the tool table |
  | `dune-daemon/src/server/commands.rs` (router after plan 4) | 6, 8, 10–12 | the fixture arms of `team.list`, `thread.list`, `thread.messages`, `inbox.list` and `work_item.list` move into the new domains' `routes.rs` |

- **Every commit compiles and passes `scripts/verify.sh`.** A task that changes a shared type (an enum variant, a struct field, a trait method) updates every user in every crate in the same commit, and its Files list names them. New struct fields that callers need not set get a default. New commands and tools get the `not_available` stub until the task that implements them.
- Every new module is declared in its parent (`lib.rs`, `mod.rs`), and the task's Files list names that parent.
- **Domains reach each other only through exported functions** (ROADMAP §3 rule 5). The ones this plan relies on are named in each task's Interfaces. Store access goes through `dune-store` functions only.
- New daemon settings go into `ServiceConfig` (plan 3 Task 11) only.
- No `unwrap()`/`expect()` outside tests. Lock with `lock().unwrap_or_else(PoisonError::into_inner)`. No `as` casts. `unsafe` is forbidden.
- Readability: a blank line before `return`, before and after `if` blocks, and after multi-line `let` statements.
- TDD: every behavior starts with a failing test. The report shows the RED run.
- **Wire: additive only.**
  - Add new commands, replies, events and fields; never rename, and never change what an existing field means. Unknown kinds decode to `Unknown`; unknown commands get `unknown_command`. Envelope `v = 1`, `PROTOCOL_MIN = 1`, `PROTOCOL_MAX = 1`.
  - A new optional field on an existing type is `#[serde(default)]` and `#[ts(optional)]`.
  - Every new enum has the ts-skipped `#[serde(other)] Unknown` sentinel.
  - TypeScript types are regenerated into `web/src/lib/proto/` and committed. Golden fixtures under `crates/dune-proto/tests/golden/v1/` cover every new message.
  - Never touch `web/` except the generated types. The PWA adapters change on the frontend track.
- **Words the UI shows** come from the spec, verbatim: §2 ("Write something first."), §3 (the rename and remove refusals), §5 (the dune notices), §6 ("This was already answered.") and §8 ("A note is at most 4 KiB."). Every refusal has a readable message.
- **Ids:** every new row id is `crate::ids::new_id(prefix)`, a prefix and 16 hex digits: `ag_` agents, `tm_` teams, `th_` threads, `m_` messages, `wa_` activity entries, `n_` notes. Work items use `<PREFIX>-<n>` (spec §7).
- **Bounded everything:**
  - a body is at most 64 KiB, a comment 16 KiB, a note 4 KiB, a title 200 chars;
  - `thread.messages` pages hold at most 500 messages;
  - an owner request has at most 8 options of 200 chars each;
  - an agent's mentions are delivered for at most 8 hops;
  - `ask_owner` waits at most `ServiceConfig::ask_wait` (default 50 min);
  - lists the daemon sends to agents through MCP cap their lines and say what they left out;
  - never hold a lock across an `.await`.
- **Agent tools** (ROADMAP §3 rule 8):
  - each tool has its manual at `crates/dune-mcp/src/tools/<family>/<tool>.md`, embedded with `include_str!`;
  - the manual's first line is the one-line description `tools/list` shows;
  - the schemas carry names, types and required flags only;
  - every tool is in `tools::registry::REGISTRY` with its tier (Task 5).
- Plans 2–4 conventions, unchanged:
  - the launcher is the only root process;
  - agents run as the configured agent user in bwrap;
  - one tokio task per session;
  - git on projects runs as the agent inside the project sandbox, with `GIT_BASE_ARGS`.
- Single-user: no tenant columns. Targets: Linux x86-64 and aarch64.
- `scripts/verify.sh` passes before every commit. Commit only your own paths (`git commit -- <paths>`).
- Never write the devbox host name into committed files. The Docker smoke runs against `DOCKER_HOST=ssh://<devbox>` as the `dune-smoke` compose project only.

## Review Focus

1. **Renames and mentions.** Cases:
   - an agent is renamed after it was mentioned;
   - a hand-typed `{!@agent(name: "tony")!}` arrives after the rename, in another case;
   - two agents would differ only by case;
   - a removed agent is mentioned.

   Expected: old messages still show and route to the same agent with its new name; the name-only directive resolves by the current name and is stored with the id; the second name is refused with "`<name>` is taken in this project."; the removed agent gets nothing and the post still succeeds. Tasks 6 and 8: `a_rename_keeps_every_mention`, `names_are_unique_ignoring_case`, `a_name_only_directive_resolves_by_the_current_name`, `a_removed_agent_is_not_delivered`.
2. **Agents that keep talking to each other.** Two agents whose replies always mention the other. Expected: deliveries stop after 8 hops, with one dune notice; the owner's next post starts a new count. Task 9: `mentions_stop_after_eight_hand_offs`.
3. **A post that meets an agent in any state.** The agent is working, idle, closed, asleep on its quota, or its session was deleted; or the project has no roster yet. Expected: nothing is lost. A working agent is steered, an idle one prompted, a closed one revived, a sleeping one queued, and a deleted session is replaced. The project without a roster gets the dune notice. Task 8: `a_post_meets_every_session_state`, `a_post_without_a_team_gets_the_notice`.
4. **Answers that come twice or late.** Cases:
   - an approval answered twice;
   - an approval answered after the agent's session was deleted;
   - a merge approval whose base is dirty or conflicts;
   - an `ask_owner` whose wait ran out before the owner posts.

   Expected: the second answer is `conflict` "This was already answered."; the answer is recorded, and a new session gets it; the merge changes nothing and posts the conflicting paths or the reason; the late answer wakes the agent. Task 10: `a_second_answer_is_a_conflict`, `an_answer_reaches_a_replaced_session`, `a_conflicting_merge_approval_changes_nothing`, `a_late_answer_wakes_the_agent`.
5. **Directives in odd places.** Cases:
   - a directive inside a code span or a fenced block;
   - an escaped `\{!`;
   - a malformed directive;
   - `@Tony` inside `mail@Tony.com`;
   - a 64 KiB body.

   Expected: code stays untouched and routes nothing; the escape stays literal; the malformed one stays text; only real mentions are delivered; the largest body is accepted and one byte more is refused. Task 2 fixtures and Task 8: `a_64_kib_body_is_accepted_and_one_more_byte_is_not`.

---
### Task 1: Preparation: splits and domain skeletons

ROADMAP §3 rule 3: the block starts by making room. No behavior changes, so the existing suites are the tests.

**Files:**
- Create:
  - `crates/dune-proto/src/reply/{mod.rs (from reply.rs),sessions.rs,machines.rs}` (the payload structs plans 3 and 4 added), `crates/dune-proto/src/event/decode/{mod.rs (from decode.rs),sessions.rs,machines.rs}`;
  - `crates/dune-daemon/src/ids.rs` (from `agents/ids.rs`), `crates/dune-daemon/src/agents/project_rows.rs`, `crates/dune-mcp/src/tools/registry.rs`;
  - the domain skeletons `crates/dune-daemon/src/{roster,threads,inbox,work,notes}/{mod.rs,routes.rs,mcp.rs}`. Each `routes::handles` and `mcp::handles` claims nothing yet.
- Modify: `crates/dune-proto/src/lib.rs`, `crates/dune-daemon/src/{lib.rs,server/commands.rs,mcp/tools.rs,agents/{mod.rs,projects.rs}}`, every `use crate::agents::ids` (now `crate::ids`), `crates/dune-mcp/src/tools/mod.rs`, `web/src/lib/proto/*` (regenerated; expected unchanged)
- Test: the existing suites, plus plan 4's `crates/dune-daemon/tests/router.rs`

**Interfaces:**
- Produces:
  - `roster::routes`, `threads::routes`, `inbox::routes`, `work::routes` and `notes::routes`, each with `handles(&Command) -> bool` and `execute`, with the router signature plan 4 Task 1 set. In `--fixtures` mode they answer from the fixtures, as `commands.rs` did.
  - `mcp::tools::dispatch` routes by `<domain>::mcp::handles(tool: &str) -> bool`, then `<domain>::mcp::dispatch(state, &SessionRow, tool, args: Value) -> Result<ToolReply, String>` (`ToolReply` is plan 4 Task 10's).
  - `tools::registry::REGISTRY: &[ToolDef]` holds plan 3's and plan 4's tools, with `ToolDef { name: &'static str, manual: &'static str, schema: fn() -> Value, bridged: bool }`. Task 5 adds the tier.
  - `crate::ids::new_id(prefix: &str) -> Result<String, getrandom::Error>`, unchanged.

- [ ] **Step 1: Measure.** Run `wc -l` on the files of the Global Constraints table. Record the counts in the report. Any other file this plan's Files lists grow that is above 250 lines gets an extraction named in the report, by the same rule (one responsibility per new file).
- [ ] **Step 2: Extend the guard test.** Plan 4's `every_command_kind_has_exactly_one_domain` lists the five new domains. Add `every_bridged_tool_has_exactly_one_domain` to `router.rs`: every `REGISTRY` entry with `bridged: true` is claimed by exactly one `mcp::handles`. Run: `cargo nextest run -p dune-daemon --test router`. Expected: FAIL (the new domains do not exist).
- [ ] **Step 3: Extract.** Move the code without changing it.
- [ ] **Step 4: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0, with `scripts/check-ts-golden.sh` reporting no diff.
- [ ] **Step 5: Commit.** Message: `refactor(proto,daemon,mcp): make room for agents and conversation`.

### Task 2: Directives, message bodies and agent names (`dune-core`)

**Files:**
- Create: `crates/dune-core/src/directives/{mod.rs,parse.rs,markdown.rs,format.rs}`, `crates/dune-core/src/{message.rs,names.rs}`, `crates/dune-core/tests/fixtures/directives.json`
- Modify: `crates/dune-core/src/lib.rs`
- Test: `crates/dune-core/tests/{directives.rs,message.rs,names.rs}`

**Interfaces:**
- Produces:
  - **Directives** (`dune_core::directives`, pure):
    - `DirValue` is `Str(String)`, `Num(String)` (the literal as written, so formatting round-trips) or `Bool(bool)`;
    - `Directive { name: String, args: Vec<(String, DirValue)> }`, in written order, with `arg(&self, key: &str) -> Option<&DirValue>` and `DirValue::as_str() -> Option<&str>`;
    - `Segment` is `Text(String)` or `Dir { directive: Directive, raw: String }`;
    - `parse(text: &str) -> Vec<Segment>`, the grammar of the spec §2. `markdown.rs` finds code spans (a backtick run closed by a run of the same length) and fenced blocks (lines that open with three or more backticks or tildes, closed by a fence of the same character, at least as long). Text inside them is never parsed. `\{!` becomes a literal `{!`, outside code only;
    - `format(&Directive) -> String`: `{!@name(key: "value", n: 12, ok: true)!}`, strings quoted with `\\` and `\"` escapes, the same output as the frontend's `formatDirective`.
  - **The fixtures** (`directives.json`): an array of `{ "name", "text", "segments" }`, where each segment is `{ "text": … }` or `{ "directive": { "name", "args": { … } }, "raw": … }`. It holds at least 30 cases, among them:
    - every directive of DESIGN §11.9 (`code-reference` with `file_name` and `kind`, `agent` with and without `id`, `work-item`, `adr` with a number, `file`, `state`, `terminal`, `skill`, `channel`, `team` with `all: true`);
    - escapes inside strings, `\{!`, a malformed one (no `)!}`), a bad key, a value that is not quoted;
    - a directive in a code span, in a fenced block, and right after a fence closes;
    - non-ASCII text around a directive.

    *(Plan call: the frontend's parser does not skip code yet. The fixtures follow DESIGN, and the frontend track aligns its parser to them.)*
  - **Message bodies** (`dune_core::message`):
    - `MentionRef<'a>` is `Id(&'a str)` or `Name(&'a str)`; `AgentRef { id: String, name: String }`; `TeamRef { name: String, all: bool }`;
    - `normalize(body: &str, resolve: &dyn Fn(MentionRef<'_>) -> Option<AgentRef>) -> Normalized`, where `Normalized { body: String, agents: Vec<String>, teams: Vec<TeamRef> }`:
      - an `agent` directive with an `id` resolves by id; one with only a `name` resolves by name;
      - a resolved one is rewritten as `format` of `agent(id: <id>, name: <current name>)`;
      - a bare `@Name`, outside code, preceded by the start or whitespace and followed by the end, whitespace or one of `.,;:!?)`, is rewritten the same way when it resolves;
      - an unresolved one stays as written;
      - `agents` lists the resolved ids once each, in order, and `teams` lists the `team` directives;
    - `body_from_parts(parts: &[MessagePart]) -> String`: `Text` verbatim, `Mention {agent}` as `{!@agent(id: "<agent>")!}` when it starts with `ag_`, else `{!@agent(name: "<agent>")!}`, `TeamMention {team}` as `{!@team(name: "<team>")!}`, other parts dropped;
    - `parts_from_body(body: &str) -> Vec<MessagePart>`: `agent` directives with an id become `Mention {agent: id}`, `team` directives become `TeamMention`, and the rest is merged into `Text` parts verbatim;
    - `command_of(body: &str) -> Option<&'static str>`: the dune command a body starts with (`^\s*/([a-z-]+)(\s|$)`), from `COMMANDS: &[(&str, &str)] = &[("init", "Set up the project environment: packages, build and test, the verify task.")]`.
  - **Names** (`dune_core::names`):
    - `GREEK: &[&str]`, at least 60 ancient Greek first names, ASCII (`Ajax`, `Castor`, `Leander`, `Nikias`, …), none equal to `Pearl`;
    - `ORCHESTRATOR_NAME = "Pearl"`;
    - `pick_name(taken: &[String], seed: u64) -> String`: the first name not taken (case-insensitive), starting at `seed % GREEK.len()` and wrapping; when all are taken, `<name> 2`, `<name> 3`, …;
    - `slug(name: &str, taken: &[String]) -> String`: the first word, lowercase ASCII letters and digits only (`agent` when nothing is left), then `-2`, `-3`, … when it is taken;
    - `AGENT_TYPES: &[AgentType]`, where `AgentType { id: &'static str, role: &'static str, description: &'static str }`: `orchestrator` (Orchestrator), `architect` (Architect), `designer` (Designer), `quality` (Quality), `security` (Security), `developer` (Developer). The ids match plan 3's `/init` specialist catalog.

- [ ] **Step 1: Write the failing tests.**
  - `directives.rs`:
    - `every_fixture_parses_to_its_segments` (reads `directives.json`);
    - `format_round_trips_every_fixture_directive` (`parse(format(d))` gives `d` back);
    - `format_quotes_like_the_frontend` (`work-item(id: "CLUB-28")` → `{!@work-item(id: "CLUB-28")!}`; a value with `"` and `\` escapes both).
  - `message.rs`:
    - `a_directive_by_id_gets_the_current_name`;
    - `a_name_only_directive_resolves_case_insensitively`;
    - `a_bare_at_name_becomes_a_directive_but_not_inside_an_address` (`ping @Tony.` rewrites; `mail@Tony.com` does not);
    - `code_is_never_rewritten` (a span and a fence holding `@Tony` and an `agent` directive);
    - `an_unknown_mention_stays_as_written`;
    - `mentions_are_listed_once_in_order`;
    - `team_directives_are_listed_with_their_all_flag`;
    - `composer_parts_become_a_body` (the PWA's `toParts` output with a name mention, and the seeds' id mention);
    - `a_body_derives_mention_and_text_parts` (`code-reference` stays inside the text);
    - `init_is_a_command_and_initial_is_not` (`/init`, `/init now` → `init`; `/initial`, ` text /init` → `None`).
  - `names.rs`:
    - `pick_name_skips_taken_names_ignoring_case`;
    - `pick_name_numbers_names_when_all_are_taken`;
    - `slugs_are_ascii_and_unique` (`Ünal Kaya` → `nal`; `Tony` twice → `tony`, `tony-2`);
    - `the_types_match_the_init_catalog`.

  Run: `cargo nextest run -p dune-core`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(core): directives, message bodies and agent names`.

### Task 3: Wire types for the roster, threads, the inbox, work items and notes

**Files:**
- Create: `crates/dune-proto/src/model/note.rs`, `crates/dune-proto/src/command/{roster.rs,threads.rs,work.rs,notes.rs}`, `crates/dune-proto/src/reply/{roster.rs,threads.rs,work.rs,notes.rs}`, `crates/dune-proto/src/event/decode/{roster.rs,threads.rs,work.rs}`
- Modify: `crates/dune-proto/src/model/{mod.rs,team.rs,channel.rs,inbox.rs,work_item.rs,session.rs}`, `crates/dune-proto/src/{command/mod.rs,reply/mod.rs,event.rs,event/decode/mod.rs}`, `crates/dune-proto/tests/{export_ts.rs,golden.rs,lenient_session.rs,prop.rs}`, `web/src/lib/proto/*` (generated)
- Modify in the daemon, so the commit compiles:
  - `crates/dune-daemon/src/server/commands.rs` and the domain `routes.rs`: every new command reaches the `not_available` stub until its task;
  - `crates/dune-daemon/src/fixtures/data/{teams.rs,threads.rs,work.rs}`, `crates/dune-daemon/src/agents/report.rs`: the new fields get their defaults, and the fixture agents get ids (`ag_` followed by 16 hex digits made from the name).
- Create goldens `crates/dune-proto/tests/golden/v1/`:
  - commands: `command-agent-create.json`, `command-agent-update.json`, `command-agent-remove.json`, `command-thread-create.json`, `command-thread-update.json`, `command-thread-post.json`, `command-thread-post-parts.json`, `command-command-list.json`, `command-approval-answer.json`, `command-inbox-dismiss.json`, `command-work-item-create.json`, `command-work-item-get.json`, `command-work-item-update.json`, `command-work-item-comment.json`, `command-work-item-react.json`, `command-memory-list.json`, `command-memory-get.json`, `command-memory-save.json`, `command-memory-delete.json`;
  - replies: `result-agent.json`, `result-thread.json`, `result-message.json`, `result-command-list.json`, `result-work-item.json`, `result-work-item-detail.json`, `result-work-activity.json`, `result-memory-list.json`, `result-note.json`;
  - events: `event-message-updated.json`, `event-agent-removed.json`, `event-team-updated.json`, `event-thread-updated.json`, `event-project-updated.json`, `event-work-item-activity.json`, `event-memory-changed.json`.

  Existing goldens that carry an `Agent`, a `Team`, a `Thread`, a `Message`, an `InboxItem`, a `WorkItem`, a `Session` or a `message.seen` gain the new fields.

**Interfaces:**
- Produces. All types derive `Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq`. Every field added to an existing type is `#[serde(default)]` and `#[ts(optional)]`.
  - `model::team`:
    - `Agent` gains `id: String`, `project_id: String`, `session_id: Option<String>`, `orchestrator: bool`, `description: Option<String>`, `profile_id: Option<String>`;
    - `Team` gains `lead_id: Option<String>`, `member_ids: Vec<String>`;
    - `AgentPatch { name: Option<String>, role: Option<String>, description: Option<String>, team_id: Option<String>, profile_id: Option<String>, orchestrator: Option<bool> }`. `description: Some("")` clears it, and `orchestrator` accepts only `true`;
    - `AgentRemoved { project_id: String, agent_id: String }`.
  - `model::channel`:
    - `Thread` gains `closed: bool`, `closed_count: u32`, `participant_ids: Vec<String>`, `updated_at: u64`;
    - `ApprovalKind`, snake_case: `Plan`, `Merge`, `Deploy`;
    - `ApprovalState`, snake_case: `Pending` (the default), `Approved`, `Rejected`;
    - `MessagePart::Approval` gains `kind: Option<ApprovalKind>` and `state: ApprovalState`;
    - `Message` gains `body: String`, `author_id: Option<String>`, `seen_by_ids: Vec<String>`;
    - `DuneCommand { name: String, description: String }`.
  - `model::inbox`: `InboxKind` gains `Notice`; `InboxItem` gains `agent_id: Option<String>`.
  - `model::work_item`:
    - `WorkItem` gains `labels: Vec<String>`, `created_at: u64`, `updated_at: u64`, `assignee_id: Option<String>`;
    - `WorkItemPatch { title, description, kind, state, priority, severity, assignee, team_id, labels }`, each an `Option` of its field type. For `severity`, `assignee` and `team_id`, `Some("")` clears; `assignee` takes an agent id or a current name;
    - `Reaction`, kebab-case: `ThumbsUp`, `Heart`, `Fire`, `Check`, `Eye`, `Smile`;
    - `WorkReply { id: String, who: String, who_id: Option<String>, at: u64, body: String, reactions: BTreeMap<String, Vec<String>> }`;
    - `WorkActivity`, tagged `kind`, snake_case: `Event { id, who, who_id: Option<String>, at, text }` and `Comment { id, who, who_id: Option<String>, at, body, replies: Vec<WorkReply>, reactions: BTreeMap<String, Vec<String>> }`;
    - `WorkItemDetail { item: WorkItem, description: String, activity: Vec<WorkActivity> }`.
  - `model::note`:
    - `NoteKind`, snake_case: `Memory`, `Instruction`;
    - `NoteScope`, snake_case: `Project`, `Global`;
    - `AgentNote { id: String, agent_id: String, kind: NoteKind, scope: NoteScope, project_id: Option<String>, text: String, at: u64 }`.
  - `model::session`: `Session` gains `agent_id: Option<String>`.
  - `Command` additions. Variants with more than one field are newtypes over structs in `command/<domain>.rs`:
    - `agent.create {project_id, name: Option<String>, role: Option<String>, agent_type: String, team_id: Option<String>, profile_id: Option<String>, description: Option<String>}`;
    - `agent.update {agent_id, patch: AgentPatch}` and `agent.remove {agent_id}`;
    - `thread.list` gains `include_closed: Option<bool>`;
    - `thread.create {project_id, title, parent: Option<String>}`;
    - `thread.update {thread_id, title: Option<String>, closed: Option<bool>}`;
    - `thread.post {thread_id, body: Option<String>, parts: Option<Vec<MessagePart>>}`;
    - `command.list {project_id: Option<String>}`;
    - `approval.answer {message_id, approve: bool, note: Option<String>}`;
    - `inbox.dismiss {item_id}`;
    - `work_item.create {project_id, title, kind: WorkItemKind, description: Option<String>, priority: Option<u8>, assignee: Option<String>, team_id: Option<String>, labels: Option<Vec<String>>}`;
    - `work_item.get {item_id}`, `work_item.update {item_id, patch: WorkItemPatch}`;
    - `work_item.comment {item_id, body, reply_to: Option<String>}`;
    - `work_item.react {entry_id, reaction: Reaction}`;
    - `memory.list {agent_id, kind: Option<NoteKind>}`, `memory.get {note_id}`;
    - `memory.save {agent_id, note_id: Option<String>, kind: NoteKind, scope: NoteScope, text}` (no `note_id` creates);
    - `memory.delete {note_id}`.
  - `Reply` additions:
    - `agent {agent: Agent}`, `thread {thread: Thread}`, `message {message: Message}`;
    - `command.list {commands: Vec<DuneCommand>}`;
    - `work_item {item: WorkItem}`, `work_item.detail {detail: WorkItemDetail}`, `work_activity {item_id, entry: WorkActivity}`;
    - `memory.list {notes: Vec<AgentNote>}`, `note {note: AgentNote}`.
  - `Event` additions, each through the lenient decoder:
    - `message.updated` (payload `Message`);
    - `message.seen` gains `agent_id: Option<String>`;
    - `agent.removed` (payload `AgentRemoved`);
    - `team.updated` (payload `Team`);
    - `thread.updated` (payload `Thread`);
    - `project.updated` (payload `Project`);
    - `work_item.activity {item_id, entry: WorkActivity}`;
    - `memory.changed {agent_id, note_id, note: Option<AgentNote>}` (`None`: deleted).

- [ ] **Step 1: Write the failing tests.**
  - Round-trip every new golden through `decode_server`/`decode_client` and `try_encode_envelope`. `golden.rs` checks that every new kind has a golden.
  - In `lenient_session.rs`:
    - an `Agent` JSON without the new fields decodes with `id == ""` and `orchestrator == false`;
    - an `Approval` part without `state` decodes as `Pending`;
    - a `Message` without `body` decodes with `""`;
    - `"reaction":"rocket"` decodes to `Reaction::Unknown`, and `"kind":"poll"` in `InboxItem` to `InboxKind::Unknown`;
    - a `message.seen` without `agent_id` decodes with `None`.
  - `prop.rs`: `WorkActivity` and `AgentNote` round-trip.

  Run: `cargo nextest run -p dune-proto`. Expected: FAIL (types missing).
- [ ] **Step 2: Implement the types.** Add the exports to `export_ts.rs`.
- [ ] **Step 3: Regenerate and check the bindings.** Run: `cargo nextest run -p dune-proto && scripts/check-ts-golden.sh`. Expected: PASS. Commit the regenerated `web/src/lib/proto/`.
- [ ] **Step 4: Commit.** Message: `feat(proto): roster, threads, owner requests, work items and notes`.

### Task 4: Store schema v7

**Files:**
- Create: `crates/dune-store/migrations/0007_agents_conversation.sql`, `crates/dune-store/src/{roster.rs,threads.rs,messages.rs,requests.rs,work_items.rs,work_activity.rs,projects_more.rs}`
- Modify: `crates/dune-store/src/{lib.rs,migrate.rs,sessions.rs,sessions_more.rs}`, and every `SessionRow { … }` literal (`agent_id: None`) in `crates/dune-daemon/src/agents/**` and `crates/dune-store/tests/*`
- Test: `crates/dune-store/tests/{roster.rs,threads.rs,requests.rs,work_items.rs}`, `crates/dune-store/tests/migrate.rs`

**Interfaces:**
- Produces:
  - `SCHEMA_VERSION = 7`. The migration from v6 backs up to `.bak-v6`, as before.
  - SQL:
    ```sql
    ALTER TABLE projects ADD COLUMN item_prefix TEXT;
    ALTER TABLE projects ADD COLUMN next_item INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE projects ADD COLUMN default_profile_id TEXT;
    CREATE UNIQUE INDEX projects_by_prefix ON projects(item_prefix) WHERE item_prefix IS NOT NULL;
    ALTER TABLE sessions ADD COLUMN agent_id TEXT;
    CREATE TABLE teams (id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        name TEXT NOT NULL, icon TEXT NOT NULL, lead_id TEXT, position INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL, UNIQUE (project_id, name));
    CREATE TABLE agents (id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        slug TEXT NOT NULL, name TEXT NOT NULL, role TEXT NOT NULL, agent_type TEXT NOT NULL,
        team_id TEXT REFERENCES teams(id) ON DELETE SET NULL, profile_id TEXT, description TEXT,
        orchestrator INTEGER NOT NULL DEFAULT 0, session_id TEXT, reply_thread_id TEXT,
        created_at INTEGER NOT NULL, removed_at INTEGER, UNIQUE (project_id, slug));
    CREATE UNIQUE INDEX agents_live_name ON agents(project_id, name COLLATE NOCASE) WHERE removed_at IS NULL;
    CREATE UNIQUE INDEX agents_one_orchestrator ON agents(project_id) WHERE orchestrator = 1 AND removed_at IS NULL;
    CREATE INDEX agents_by_session ON agents(session_id) WHERE session_id IS NOT NULL;
    CREATE TABLE threads (id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        kind TEXT NOT NULL, title TEXT NOT NULL, parent TEXT REFERENCES threads(id) ON DELETE CASCADE,
        created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, closed_at INTEGER);
    CREATE UNIQUE INDEX threads_one_chat ON threads(project_id) WHERE kind = 'direct';
    CREATE TABLE thread_participants (thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
        agent_id TEXT NOT NULL, PRIMARY KEY (thread_id, agent_id));
    CREATE TABLE messages (seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE,
        thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE, author_kind TEXT NOT NULL,
        author_id TEXT, author_name TEXT NOT NULL, at INTEGER NOT NULL, body TEXT NOT NULL,
        hops INTEGER NOT NULL DEFAULT 0);
    CREATE INDEX messages_by_thread ON messages(thread_id, seq);
    CREATE TABLE message_seen (message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        agent_id TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (message_id, agent_id));
    CREATE TABLE owner_requests (message_id TEXT PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
        project_id TEXT NOT NULL, kind TEXT NOT NULL, agent_id TEXT, session_id TEXT, title TEXT NOT NULL,
        summary TEXT NOT NULL, doc TEXT, options TEXT NOT NULL DEFAULT '[]',
        state TEXT NOT NULL DEFAULT 'pending', answer TEXT, created_at INTEGER NOT NULL, answered_at INTEGER);
    CREATE INDEX owner_requests_pending ON owner_requests(project_id, created_at) WHERE state = 'pending';
    CREATE TABLE work_items (id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        number INTEGER NOT NULL, title TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL,
        state TEXT NOT NULL, priority INTEGER NOT NULL DEFAULT 3, severity TEXT, creator TEXT NOT NULL,
        creator_id TEXT, assignee_id TEXT, team_id TEXT, labels TEXT NOT NULL DEFAULT '[]',
        depends_on TEXT NOT NULL DEFAULT '[]', thread_id TEXT, created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL, UNIQUE (project_id, number));
    CREATE TABLE work_activity (id TEXT PRIMARY KEY, item_id TEXT NOT NULL REFERENCES work_items(id) ON DELETE CASCADE,
        kind TEXT NOT NULL, parent_id TEXT REFERENCES work_activity(id) ON DELETE CASCADE, who TEXT NOT NULL,
        who_id TEXT, at INTEGER NOT NULL, text TEXT NOT NULL);
    CREATE INDEX work_activity_by_item ON work_activity(item_id, at);
    CREATE TABLE work_reactions (entry_id TEXT NOT NULL REFERENCES work_activity(id) ON DELETE CASCADE,
        reaction TEXT NOT NULL, who TEXT NOT NULL, PRIMARY KEY (entry_id, reaction, who));
    ```
    `sessions.agent_id`, `messages.author_id` and the request and activity agent columns have no foreign key, so history outlives removed agents and deleted sessions.
  - `SessionRow` gains `agent_id: Option<String>`; `sessions_more::set_agent(tx, session, agent: Option<&str>)`.
  - `roster.rs`:
    - `TeamRow { id, project_id, name, icon, lead_id: Option<String>, position: u32, created_at: u64 }`; `insert_team` (`Conflict` on a taken name), `list_teams(reader, project)` by position, `set_team_lead(tx, team, agent: Option<&str>)`;
    - `AgentRow` mirrors the table, with `orchestrator: bool` and `removed_at: Option<u64>`;
    - `insert_agent(tx, &AgentRow)`: `Conflict` on a taken live name (case-insensitive), a taken slug, or a second orchestrator;
    - `get_agent(reader, id)`, `list_agents(reader, project, include_removed: bool)` by `created_at`, `agent_by_session(reader, session) -> Option<AgentRow>`, `taken_slugs(reader, project) -> Vec<String>`;
    - `update_agent(tx, &AgentRow)`, with the same `Conflict`s;
    - `set_orchestrator(tx, project, agent)`: clears the flag on every other agent of the project, then sets it, in one transaction;
    - `remove_agent(tx, id, at)`, which also clears `orchestrator` and `session_id`;
    - `set_agent_session(tx, id, session: Option<&str>)`, `set_reply_thread(tx, id, thread: &str)`.
  - `threads.rs`:
    - `ThreadRow` mirrors the table; `insert_thread` (`Conflict` on a second `direct` thread), `get_thread`;
    - `list_threads(reader, project, include_closed: bool)`: the `direct` thread first, then threads without a parent, then the rest, each by `created_at`;
    - `closed_counts(reader, project) -> Vec<(String, u32)>`, closed children per parent;
    - `update_thread(tx, id, title: Option<&str>, closed: Option<bool>, at)`;
    - `add_participant(tx, thread, agent) -> bool` (`false` when it was one), `participants(reader, thread) -> Vec<String>`;
    - `chat_of(reader, project)`, `channel_of(reader, project)` (the parentless `feature` thread titled `agents`).
  - `messages.rs`:
    - `MessageRow { id, thread_id, author_kind: String, author_id: Option<String>, author_name: String, at: u64, body: String, hops: u32 }`, where `author_kind` is `owner`, `agent` or `dune`;
    - `insert_message(tx, &MessageRow)`, which also sets the thread's `updated_at` and clears its `closed_at`;
    - `get_message(reader, id)`;
    - `page(reader, thread, before: Option<&str>, limit: u32) -> (Vec<MessageRow>, bool)`: up to `limit` messages before `before` (by `seq`), oldest first, and whether older ones exist;
    - `mark_seen(tx, message, agent, at) -> bool`, `seen(reader, messages: &[String]) -> Vec<(String, String)>`.
  - `requests.rs`:
    - `RequestRow` mirrors `owner_requests`, with `options: Vec<String>`;
    - `insert_request`, `get_request`;
    - `pending(reader, project: Option<&str>) -> Vec<(RequestRow, String /* thread id */)>`, newest first;
    - `answer(tx, message_id, state: &str, answer: Option<&str>, at)`: `Conflict` when the row is not `pending`, `NotFound` when it is missing;
    - `oldest_question(reader, thread) -> Option<RequestRow>`, `notices_in(reader, thread) -> Vec<String>`, `pending_count(reader, project) -> u32`, `pending_for_agent(reader, agent) -> u32`.
  - `work_items.rs`:
    - `WorkItemRow` mirrors the table, with `labels` and `depends_on` as `Vec<String>`;
    - `next_item_id(tx, project, prefix_if_new: &str) -> Result<String, StoreError>`: sets `item_prefix` on first use, takes `next_item` and increments it, and answers `<prefix>-<n>`;
    - `taken_prefixes(reader) -> Vec<String>`;
    - `insert_item`, `get_item`, `list_items(reader, project)` (newest `updated_at` first), `update_item`.
  - `work_activity.rs`:
    - `ActivityRow { id, item_id, kind: String /* event | comment | reply */, parent_id: Option<String>, who, who_id: Option<String>, at, text }`;
    - `insert_activity`, `get_activity`, `activity(reader, item)` by `at`;
    - `toggle_reaction(tx, entry, reaction, who) -> bool` (`true`: now on);
    - `reactions(reader, item) -> Vec<(String, String, String)>` (entry, reaction, who).
  - `projects_more.rs`: `set_default_profile(tx, project, profile)` and `default_profile(reader, project) -> Option<String>`.

- [ ] **Step 1: Write the failing tests.**
  - `a_v6_database_migrates_to_v7`: `.bak-v6` exists, and sessions keep their rows with `agent_id = None`.
  - `names_are_unique_per_project_ignoring_case_among_live_agents`: `Tony` then `tony` is `Conflict`; after `remove_agent`, `tony` is accepted.
  - `a_project_has_one_orchestrator_and_set_orchestrator_moves_it`.
  - `a_project_has_one_chat`.
  - `threads_list_the_chat_first_and_skip_closed_ones`, `closed_counts_count_closed_children`.
  - `a_post_reopens_its_thread_and_bumps_updated_at`.
  - `pages_go_back_by_seq_and_say_when_more_exist` (12 messages, limit 5).
  - `seen_is_recorded_once`.
  - `a_request_is_answered_once` (`Conflict` the second time), `the_oldest_question_of_a_thread_is_found`.
  - `item_ids_count_per_project_with_one_prefix` (`CLUB-1`, `CLUB-2`; the second call's prefix argument is ignored).
  - `reactions_toggle`.

  Run: `cargo nextest run -p dune-store`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(store): roster, threads, messages, owner requests and work items`.

### Task 5: Tool tiers, `tool_info`, `tool_search` and `tool_enable`

**Files:**
- Create: `crates/dune-mcp/src/tools/meta/{mod.rs,tool_info.md,tool_search.md,tool_enable.md}`, `crates/dune-mcp/src/tools/threads/{mod.rs,thread_post.md}`, `crates/dune-mcp/src/tools/owner/{mod.rs,ask_owner.md}`, `crates/dune-core/src/tokens.rs`
- Modify: `crates/dune-mcp/src/{lib.rs (ToolContext::enabled),protocol.rs (list_changed),server.rs,tools/mod.rs,tools/registry.rs,tools/script/dune.py (help)}`, `crates/dune-daemon/src/{cli/mcp.rs (DUNE_MCP_ENABLED),agents/mcp_server.rs,threads/mcp.rs,inbox/mcp.rs}`, `crates/dune-core/src/lib.rs`
- Test: `crates/dune-mcp/tests/tiers.rs`, `crates/dune-core/tests/tokens.rs`

**Interfaces:**
- Consumes: Task 1 registry; plan 3 Task 9 protocol and bridge; plan 4 Task 12 `script` and its generated module.
- Produces:
  - `dune_core::tokens::estimate(text: &str) -> usize`: `ceil(bytes / 3)`, the conservative estimate of the agent tools spec §2.17.
  - **Tiers** (`registry.rs`): `ToolDef` gains `tier: Tier`, where `Tier` is `Core` or `Extended`.
    - `CORE: &[&str]` is `script`, `edit`, `search`, `find_files`, `read_range`, `wait_for`, `task_notify`, `task_wait`, `test_run`, `build`, `ask_owner`, `tool_info`, `tool_search` and `thread_post` (spec §9);
    - every other entry is `Extended`.
  - **`tools/list`** lists the core tools plus the session's enabled ones.
    - `ToolContext::enabled: BTreeSet<String>` starts from `DUNE_MCP_ENABLED` (comma-separated). Names that are not in `REGISTRY` are ignored.
    - `tools/call` serves every registered tool, listed or not *(spec §9)*.
  - **Meta tools:**
    - `tool_info {name}` answers the tool's manual. An unknown name is `isError` with the three closest names, using `similar`'s ratio, as plan 4's `closest.rs` does;
    - `tool_search {query}` matches the words of the query, case-insensitive, against each name and manual. It answers up to 10 lines `<name> — <one line>`, with ` (listed)` after listed tools, the best matches first (a name hit before a manual hit);
    - `tool_enable {name}`: an extended tool joins `enabled`, and the server writes `{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}`. The answer is `<name> is enabled`; a core tool answers `<name> is always listed`; an unknown name is `isError`.
  - **`initialize`** announces `"capabilities":{"tools":{"listChanged":true}}`.
  - **`dune.help(name)`** in the script module returns `tool_info`'s text.
  - **Placeholders.** `thread_post {body, thread_id?}` and `ask_owner {question, options?}` are registered as bridged core tools with their manuals. The daemon answers `<tool> is not available yet` until Tasks 9 and 10.
  - **The daemon side:** `dune_mcp_server(dune_bin, socket, token, base, enabled: &[String]) -> Value` adds `DUNE_MCP_ENABLED` when `enabled` is not empty. Every caller passes `&[]` until Task 9.

- [ ] **Step 1: Write the failing tests.**
  - `tokens.rs`: `three_bytes_are_one_token_rounded_up` (`""` → 0, `"abcd"` → 2).
  - `tiers.rs`:
    - `the_core_tier_is_the_spec_list`;
    - `tools_list_shows_the_core_tools_only_by_default`;
    - `the_core_list_fits_the_budget`: `tokens::estimate` of the serialised `tools/list` result is ≤ 1 500;
    - `every_description_is_its_manuals_first_line_and_schemas_have_no_descriptions` (every `REGISTRY` entry);
    - `tool_info_returns_the_manual_and_suggests_close_names`;
    - `tool_search_finds_an_extended_tool_by_purpose` (`"run a declared task"` → `run_task` among the results);
    - `tool_enable_lists_the_tool_and_notifies` (the next `tools/list` holds it, and the notification line comes before the answer);
    - `an_unlisted_tool_can_still_be_called` (`task_stat` through `tools/call` reaches the bridge);
    - `enabled_tools_come_from_the_environment` (`DUNE_MCP_ENABLED=run_task,nope` lists `run_task` and ignores `nope`);
    - `dune_help_returns_the_manual` (a `script` calling `print(dune.help("wait_for"))`).

  Run: `cargo nextest run -p dune-core --test tokens && cargo nextest run -p dune-mcp --test tiers`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(core,mcp,daemon): tool tiers with tool_info, tool_search and tool_enable`.

### Task 6: The roster

**Files:**
- Create: `crates/dune-daemon/src/roster/{view.rs,admin.rs,defaults.rs,resolve.rs}`
- Modify: `crates/dune-daemon/src/roster/{mod.rs,routes.rs}`, `crates/dune-daemon/src/agents/projects.rs` (`project.list` counts), `crates/dune-daemon/src/agents/routes.rs` (`project.list` answers `agents_working`)
- Test: `crates/dune-daemon/tests/roster.rs`

**Interfaces:**
- Consumes: Task 2 `names`; Task 4 `roster.rs`; Task 3 types.
- Produces:
  - **`team.list {project_id}`** answers the project's teams and its live agents. `Team.members` and `lead` are current names; `member_ids` and `lead_id` are ids. An unknown project is `bad_request` `unknown project`.
  - **`roster::view::agent(state, &AgentRow) -> Result<Agent, Failure>`** builds the wire `Agent`:
    - `engine` and `model` come from the agent's profile, else the project's default profile, else `""`;
    - `status`, `activity` and `machine` come from its session's stored state and transcript, as the spec §3 says. Task 7 makes them live, and Task 10 adds `waiting_owner`;
    - `memory_lessons` is 0 until Task 12.
  - **`roster::defaults`**:
    - `ensure_default_team(state, project_id) -> Result<DefaultTeam, Failure>`, where `DefaultTeam { team: TeamRow, orchestrator: AgentRow }`. It creates the `Core` team (icon `users`) and the orchestrator (name `ORCHESTRATOR_NAME`, or the next free Greek name if it is taken; type `orchestrator`; lead of `Core`) when they are missing. It is idempotent;
    - `ensure_agent_of_type(state, project_id, agent_type: &str, profile_id: Option<&str>) -> Result<AgentRow, Failure>`: the oldest live agent of that type, else a new one in `Core`, with a Greek name from `pick_name` (seeded from the new id).
  - **The owner's changes** (`admin.rs`):
    - `agent.create`: an unknown `agent_type` is `bad_request` `unknown agent type <t>`. Without a name it picks one, and without a role it uses the type's. It publishes `agent.updated` and `team.updated`, and answers `agent`;
    - `agent.update`: the spec §3 words for an empty or taken name. A name is 1–40 chars with no control chars. `orchestrator: Some(false)` is `bad_request` `pick another agent to be the orchestrator`. A team move updates both teams. It publishes `agent.updated`, then `team.updated` for each team whose names changed;
    - `agent.remove`: the spec §3 words for the orchestrator. It closes the agent's session through `agents::manager` (plan 2's close path), marks the row removed, clears it as a team lead, and publishes `agent.removed` and `team.updated`.
  - **Mentions** (`resolve.rs`): `roster::resolver(state, project_id) -> Result<Resolver, Failure>`, a snapshot of the live agents and teams. `Resolver::agent(&self, MentionRef) -> Option<AgentRef>` is the `resolve` of Task 2's `normalize`. `Resolver::team(&self, name) -> Option<(TeamRow, Vec<AgentRow>)>`. `Resolver::name_of(&self, id) -> Option<String>` also answers removed agents.
  - **Counts:** `roster::working_count(state, project_id) -> u32` feeds `Project.agents_working`. `roster::publish_project(state, project_id)` sends `project.updated`; Task 10 adds `pending_for_owner`.

- [ ] **Step 1: Write the failing tests.** In `roster.rs`, through `dune client`'s test harness:
  - `team_list_answers_the_teams_and_agents_with_ids`;
  - `the_default_team_has_pearl_as_lead_and_orchestrator` (called twice: one team, one orchestrator);
  - `a_rename_keeps_every_mention`: rename, then a message stored with `{!@agent(id: "<id>", name: "Old")!}` derives `Mention {agent: <id>}`, and `Resolver::name_of` gives the new name;
  - `renaming_to_an_empty_name_says_give_it_a_name` (`bad_request`, "Give it a name.");
  - `names_are_unique_ignoring_case` (`conflict`, "Tony is taken in this project.");
  - `the_orchestrator_cannot_be_removed` (the spec's words), and `moving_the_orchestrator_then_removing_works`;
  - `removing_an_agent_closes_its_session_and_drops_it_from_the_team`;
  - `agent_create_picks_a_greek_name_and_the_types_role`;
  - `project_list_counts_working_agents`.

  Run: `cargo nextest run -p dune-daemon --test roster`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon): the roster with stable agent ids and an orchestrator`.

### Task 7: Agents run as sessions, and `/init` builds the default team

**Files:**
- Create: `crates/dune-daemon/src/agents/{for_agent.rs,agent_status.rs}`, `crates/dune-launcher/src/policy/agents.rs`
- Modify:
  - daemon: `crates/dune-daemon/src/agents/{mod.rs,manager.rs,plan.rs (the trailer names the agent),report.rs (Session.agent_id),init/{mod.rs,pipeline.rs},projects.rs (default profile at create)}`, `crates/dune-daemon/src/server/services.rs` (start the status watcher), `crates/dune-daemon/src/tasks/{access.rs,runs.rs}` (plan 4: the agent list and the actor), `crates/dune-daemon/src/machines/uses.rs`;
  - launcher: `crates/dune-launcher/src/{protocol/mod.rs (Spawn gains agent),holder/spec.rs,policy/mod.rs}`, plus the test context builders;
  - `crates/dune-daemon/src/agents/{launcher.rs,direct_run.rs}` (pass the slug; the direct spawner makes the same folder).
- Test: `crates/dune-daemon/tests/agent_sessions.rs`, `crates/dune-daemon/tests/init_roster.rs`, `crates/dune-launcher/tests/spawn.rs`

**Interfaces:**
- Consumes: Task 6 `defaults` and `view`; plan 3 Task 8 worktree sessions, Task 15 `/init` pipeline; plan 4 Task 6 `access::check`, Task 11 `agents::deliver`, Task 12 the scripts folder.
- Produces:
  - **`agents::for_agent::session_for(state, agent_id: &str) -> Result<String, Failure>`**, the agent's session id:
    - the stored `session_id` when that session exists (closed included: `deliver` revives it);
    - else a new session (`session.start`'s path, in process): `mode: worktree`, the project's default base, title the agent's name, profile the agent's, else `default_profile`, else the oldest profile. With no profile it is `not_available` `Add an engine profile first.`;
    - the new id is stored with `set_agent_session` and `sessions_more::set_agent`, before the agent connects.

    A start for the same agent while another is in flight waits for it, through a per-agent `tokio::sync::Mutex` map in `AppState`, so an agent never gets two sessions.
  - **The default profile:** `project.create` and `project.import` store `init_profile_id` with `set_default_profile`, and so does `project.init`.
  - **The trailer:** an agent's session gets `instructions(<agent name>, Some(project), <slug>)`, so its commits carry `Agent-used: Pearl <club-device:pearl>`. Task 13 replaces this with the preamble.
  - **Live status** (`agent_status.rs`): a task subscribed to the hub (`Hub::subscribe(None)`) maps `session.updated` and `session.item` of agent sessions to `agent.updated`, at most one per agent every 500 ms. It publishes `project.updated` when `agents_working` changes.
  - **`/init` and the roster** (plan 3 Task 15's pipeline):
    - before the coordinator starts, `ensure_default_team`; the coordinator session is the orchestrator's (`set_agent`, `set_agent_session`);
    - each specialist role becomes `ensure_agent_of_type(project, role, role_profiles.get(role))`; its session gets that agent;
    - titles and briefs stay plan 3's.
  - **The agent's folder:** the launcher's `Spawn` request gains `#[serde(default)] agent: Option<String>`, the slug. `policy::agents::check_slug` accepts `^[a-z0-9][a-z0-9-]{0,39}$`. With an agent, `/agent/scripts` binds `<agent scripts dir>/agents/<project>/<slug>`, created as the agent user, mode 0700. Without one, plan 4's per-project folder stays.
  - **Machines** (plan 4's `access::check`): after the `disabled` step, a machine whose `settings.agents` is not empty refuses every session whose agent id is not in the list: `<machine> is not open to <agent name or session title>`. The actor of an agent session's runs is the agent's name, in `TaskRun.actor`, `Machine.used_by` and `MachineUse.agent`.

- [ ] **Step 1: Write the failing tests.**
  - `agent_sessions.rs` (direct spawner, fake agent):
    - `the_first_session_of_an_agent_is_a_worktree_named_after_it`;
    - `session_for_reuses_a_closed_session_and_replaces_a_deleted_one`;
    - `two_concurrent_starts_give_one_session`;
    - `an_agent_without_a_profile_uses_the_project_default`;
    - `the_agents_trailer_uses_its_slug` (fake `instructions` → `Agent-used: Pearl <p_…:pearl>`);
    - `agent_status_follows_its_session` (`working` during a turn, then `idle`, through `agent.updated`);
    - `a_machine_open_to_some_agents_refuses_the_others`;
    - `an_agents_runs_name_it_as_the_actor`.
  - `init_roster.rs`, with fake agents as in plan 3's `init_pipeline.rs`:
    - `init_creates_the_default_team_and_runs_the_coordinator_as_pearl`;
    - `each_specialist_runs_as_a_roster_agent_of_its_type`;
    - `a_second_init_reuses_the_roster`.
  - `spawn.rs` (launcher): `an_agents_holder_binds_its_own_scripts_folder`, `a_bad_slug_is_refused`.

  Run: `cargo nextest run -p dune-daemon --test agent_sessions --test init_roster && cargo nextest run -p dune-launcher --test spawn`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Run them three times. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon,launcher): agents run as sessions and /init builds the default team`.

### Task 8: Threads and the owner's posts

**Files:**
- Create: `crates/dune-daemon/src/threads/{seed.rs,list.rs,post.rs,body.rs,route.rs,deliver.rs,commands_list.rs}`
- Modify: `crates/dune-daemon/src/threads/{mod.rs,routes.rs}`, `crates/dune-daemon/src/agents/projects.rs` (one call to `threads::seed::ensure_threads` after create and import)
- Test: `crates/dune-daemon/tests/threads.rs`

**Interfaces:**
- Consumes: Task 2 `message`; Task 4 `threads`, `messages`; Task 6 `resolver`; Task 7 `session_for`; plan 4 Task 11 `agents::deliver`; plan 3 Task 15 `project.init`.
- Produces:
  - **`threads::seed::ensure_threads(state, project_id) -> Result<ProjectThreads, Failure>`**, where `ProjectThreads { chat: ThreadRow, channel: ThreadRow }`. It creates the Chat and `#agents` when they are missing (spec §5), and adds the orchestrator, if any, as the Chat's participant. It is idempotent, and `thread.list` calls it first.
  - **Reads** (`list.rs`):
    - `thread.list {project_id, include_closed}`, with `closed_count` on parentless threads;
    - `thread.messages {thread_id, before, limit}`: `limit` is capped at 500; a `limit` of 0 is `bad_request`.

    A `Message` is built from its row:
    - `author` is the current name for an agent (`Resolver::name_of`), `owner` or `dune`;
    - `parts` is `parts_from_body`, plus an `Approval` part when the message holds an owner request of an approval kind (Task 10);
    - `seen_by` holds names and `seen_by_ids` ids.
  - **`thread.create {project_id, title, parent}`**: the parent defaults to `#agents`; a title is 1–200 chars. It publishes `thread.updated`. **`thread.update`** renames, closes or reopens, and publishes `thread.updated` for the thread and for its parent, whose `closed_count` changed.
  - **`thread.post`** (`post.rs`): `threads::post::post_as(state, author: Author, thread_id: &str, body: String, hops: u32) -> Result<Message, Failure>`, where `Author` is `Owner`, `Agent(AgentRow)` or `Dune`. It runs in `waits()`, and:
    1. takes `body`, else `body_from_parts(parts)`; trims it; refuses it when empty ("Write something first.") or over 64 KiB (`bad_request` `a message is at most 64 KiB`);
    2. `normalize`s it with the project's resolver;
    3. stores it, publishes `message.posted`, and publishes `thread.updated` when the thread reopened;
    4. hands the message to `route`;
    5. answers `message`.
  - **Routing** (`route.rs`): `route(state, &MessageRow, &Normalized, author: &Author)` picks the targets by the spec §5:
    - for the owner: the Chat goes to the orchestrator plus the mentioned agents; any other thread goes to the mentioned agents, else the orchestrator; team directives go to the lead, or to every member with `all`;
    - for an agent: only the agents it mentions (Task 9 adds the hop bound);
    - `Dune` routes nothing;
    - the author is never a target of its own message.

    Every target becomes a participant (`thread.updated` when the list grew). With no live roster, the owner's post gets `post_as(Dune, …)` "This project has no team yet. Send /init to set it up."
  - **`/init` from a post:** when `command_of(body) == Some("init")` and the author is the owner, the post is stored, then `project.init` runs with the project's default profile, in a spawned task, and is not routed. With no profile, dune posts "Add an engine profile first."; a run already active posts "/init is already running."
  - **Delivery** (`deliver.rs`):
    - `deliver_text(state, agent: &AgentRow, text: String, reply_thread: Option<&str>, hops: u32) -> Result<String, Failure>`: `session_for`, then `agents::deliver(state, session, text, "thread")`; with a `reply_thread`, `set_reply_thread`. It answers the session id. Task 9 records `hops` here;
    - `deliver_message(state, agent: &AgentRow, msg: &MessageRow, place: &str) -> Result<(), Failure>`: `deliver_text` with the text of the spec §5 (`place_of(&ThreadRow) -> String` gives the place), then `mark_seen` and `message.seen {message_id, agent: <name>, agent_id}`;
    - a failure is logged with the agent and the message, and never fails the post.
  - **`command.list`** answers `COMMANDS` as `DuneCommand`s.

- [ ] **Step 1: Write the failing tests.** In `threads.rs` (direct spawner, fake agents that record their prompts):
  - `a_new_project_has_a_chat_and_an_agents_channel`;
  - `an_owner_post_in_the_chat_reaches_the_orchestrator` (the prompt starts with `[dune] owner in the Chat (thread th_`);
  - `a_mention_reaches_only_the_mentioned_agent_in_a_thread`;
  - `a_thread_post_without_a_mention_reaches_the_orchestrator`;
  - `a_team_mention_reaches_the_lead_or_everyone_with_all`;
  - `composer_parts_are_stored_as_a_body_with_ids` (parts with `Mention {agent: "Tony"}` → body with `{!@agent(id: "ag_…", name: "Tony")!}`);
  - `a_name_only_directive_resolves_by_the_current_name`;
  - `a_removed_agent_is_not_delivered`;
  - `a_post_meets_every_session_state`: working (steered), idle (prompted), closed (revived), sleeping (queued: a `pending` `User` item), deleted (a new session gets it);
  - `a_post_without_a_team_gets_the_notice`;
  - `init_in_the_chat_runs_init` (a fake coordinator starts, titled `/init`);
  - `seen_is_published_with_name_and_id`;
  - `mentioned_agents_become_participants`;
  - `closing_a_thread_hides_it_and_counts_it_on_its_channel`, `a_post_reopens_a_closed_thread`;
  - `an_empty_post_says_write_something_first`;
  - `a_64_kib_body_is_accepted_and_one_more_byte_is_not`;
  - `messages_page_back_with_has_more`;
  - `command_list_has_init`.

  Run: `cargo nextest run -p dune-daemon --test threads`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Run them three times. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon): threads, owner posts and routing to agents`.

### Task 9: Agents reply in threads

**Files:**
- Create:
  - `crates/dune-daemon/src/threads/{replies.rs,fallback.rs,hops.rs}`, `crates/dune-daemon/src/roster/hire.rs`;
  - `crates/dune-mcp/src/tools/threads/{thread_open.md,thread_close.md,thread_read.md}`, `crates/dune-mcp/src/tools/roster/{mod.rs,team.md,agent_hire.md}`.
- Modify: `crates/dune-daemon/src/threads/{mcp.rs,route.rs}`, `crates/dune-daemon/src/roster/mcp.rs`, `crates/dune-daemon/src/agents/{connect.rs (the enabled tools),init/pipeline.rs (the summary post)}`, `crates/dune-daemon/src/server/services.rs` (start the fallback watcher), `crates/dune-mcp/src/tools/{mod.rs,registry.rs}`, `crates/dune-adapters/src/fake/dispatch.rs` (the `fake:` line)
- Test: `crates/dune-daemon/tests/thread_replies.rs`, `crates/dune-mcp/tests/conversation_tools.rs`, `crates/dune-adapters/tests/fake.rs`

**Interfaces:**
- Consumes: Task 8 `post_as`, `route`, `deliver_text`, `deliver_message`; Task 6 `ensure_agent_of_type`; Task 5 registry and `dune_mcp_server(…, enabled)`; plan 3 Task 10 the fake's `mcp` prompt.
- Produces:
  - **Bridge tools.** Each needs a session that runs as an agent; any other session gets `isError` `this session is not a project agent; ask in your reply`.
    - `thread_post {body, thread_id?}`: `post_as(Agent, …)` to `thread_id`, else the agent's `reply_thread_id`, else the Chat. It answers `posted <message id> in <place>`. A thread of another project is `isError` `unknown thread`.
    - `thread_open {title, body?}` (extended): a child of `#agents`, with the agent as participant. `body` is posted as its first message. It answers the thread id and sets it as the reply thread.
    - `thread_close {thread_id?}` (extended): closes it (default: the reply thread).
    - `thread_read {thread_id?, limit?: u32 (default 30, max 200)}` (extended): `<at as HH:MM> <author>: <body>` per message, oldest first, after `[N earlier messages not shown]` when more exist.
    - `team {}` (extended): one line per live agent, `<name> (<id>) — <role>, <team>, <status>`, the orchestrator first.
    - `agent_hire {agent_type, name?}` (extended, the orchestrator only; others get `isError` `only the orchestrator hires`): `agent.create` in `Core`. It answers the new agent's line and posts `Hired <name>, <role>.` in the Chat as the orchestrator.
  - **Tools enabled at start:** `connect` passes `enabled` from the agent's type: for `orchestrator`, `thread_open`, `thread_close`, `team`, `request_approval`, `work_item_create` and `agent_hire` (spec §9). Names not yet registered are ignored by `dune mcp` (Task 5).
  - **Hops** (`hops.rs`):
    - `deliver_text` records in a per-session map the hop count of what it delivered. An agent's post or comment gets `hops = <that count> + 1`;
    - in `route`, an agent message with `hops >= 8` delivers nothing;
    - dune posts the spec §5 notice once per thread, until the next owner post there.
  - **The fallback** (`fallback.rs`):
    - a hub watcher tracks, per agent session, `pending: Option<(thread_id, message_id, hops)>`, set by `deliver_message` (not by comment deliveries) and cleared by any `thread_post` of that session;
    - on that session's `TurnEnd` item, when `pending` is still set, it posts the last `Agent` item text of the turn (trimmed, non-empty) as the agent, to that thread;
    - only turns started or steered by a thread delivery count.
  - **The `/init` summary:** when a run reaches `done`, the coordinator's last `Agent` text is posted in the Chat as the orchestrator.
  - **The fake agent:** a prompt with a line that starts with `fake: ` is dispatched as if the rest of that line were the whole prompt. Other lines are ignored for dispatch.

- [ ] **Step 1: Write the failing tests.**
  - `thread_replies.rs` (direct spawner, fake agents, real `dune mcp`):
    - `an_agent_replies_with_thread_post_in_the_thread_it_was_called_from` (owner post `hi\nfake: mcp thread_post {"body":"hello"}` → a message from Pearl with body `hello` in the same thread);
    - `a_reply_mentioning_an_agent_reaches_that_agent`;
    - `mentions_stop_after_eight_hand_offs`: two fakes whose prompts make each mention the other; after 8 hops, one notice and no more deliveries; a new owner post starts again;
    - `a_turn_without_thread_post_still_answers_in_the_thread` (the fallback posts the fake's echo);
    - `a_turn_with_thread_post_gets_no_fallback`;
    - `thread_open_makes_a_child_of_agents_and_becomes_the_reply_thread`;
    - `thread_read_shows_the_latest_messages_with_a_note`;
    - `only_the_orchestrator_hires` and `agent_hire_adds_an_agent_and_says_so_in_the_chat`;
    - `a_session_without_an_agent_gets_the_not_an_agent_error`;
    - `the_orchestrator_starts_with_its_tools_enabled` (the fake's `mcp-env` shows `DUNE_MCP_ENABLED`);
    - `init_posts_its_summary_in_the_chat`.
  - `conversation_tools.rs`: `the_thread_tools_are_registered_with_their_tiers` (`thread_post` core, the rest extended).
  - `fake.rs`: `a_fake_line_is_dispatched_as_the_prompt`.

  Run: `cargo nextest run -p dune-daemon --test thread_replies && cargo nextest run -p dune-mcp --test conversation_tools && cargo nextest run -p dune-adapters --test fake`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Run them three times. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon,mcp,adapters): agents reply in threads`.

### Task 10: The Inbox, `ask_owner`, `notify_owner` and approvals

**Files:**
- Create:
  - `crates/dune-daemon/src/inbox/{requests.rs,list.rs,answer.rs,ask.rs,merge.rs}`;
  - `crates/dune-mcp/src/tools/owner/{notify_owner.md,request_approval.md}`.
- Modify: `crates/dune-daemon/src/inbox/{mod.rs,routes.rs,mcp.rs}`, `crates/dune-daemon/src/threads/{post.rs (calls inbox::on_owner_post),list.rs (the Approval part)}`, `crates/dune-daemon/src/roster/view.rs` (`waiting_owner`), `crates/dune-daemon/src/roster/mod.rs` (`publish_project` adds `pending_for_owner`), `crates/dune-daemon/src/config.rs` (`ask_wait`, default 50 min), `crates/dune-mcp/src/tools/{mod.rs,registry.rs}`
- Test: `crates/dune-daemon/tests/inbox.rs`

**Interfaces:**
- Consumes: Task 8 `post_as`; Task 4 `requests.rs`; Task 7 `session_for`; plan 4 Task 11 `agents::deliver`; plan 3 Task 8 `worktree::merge_session(state, session_id, into)`.
- Produces:
  - **`inbox::requests::create(state, req: NewRequest) -> Result<Message, Failure>`**, where `NewRequest { kind: InboxKind, agent: AgentRow, session_id: String, title: String, summary: String, doc: Option<String>, options: Vec<String>, approval: Option<ApprovalKind> }`. It posts the message as the agent in its reply thread (else the Chat), inserts the request, and publishes `inbox.updated` (the full pending list), `agent.updated` and `project.updated`. The body is the summary, followed by the options as a numbered list for a question.
  - **Tools:**
    - `ask_owner {question, options?: [string]}` (core): a `question` request, titled with the question's first 80 chars. The call waits on a `oneshot` keyed by the message id for up to `ask_wait`. It answers `the owner answered: <text>`, or the spec §6 "no answer yet" line.
    - `notify_owner {text, important?: bool}` (extended): a `notice` request, answered `posted`. `important` is kept in the request's `answer` column as `important`, for B2's push notifications *(plan call)*.
    - `request_approval {kind: "plan" | "merge" | "deploy", title, summary, doc?}` (extended): an approval request, answered `asked the owner; the answer will come as a message`.
  - **`inbox::on_owner_post(state, thread_id: &str, msg: &MessageRow) -> Vec<String>`**, called by `post_as` for owner posts before routing. It answers the ids of the agents it already delivered to, and `route` skips them:
    - the oldest pending question of the thread is answered with the body, and its waiting tool call gets the answer;
    - with no waiter, `agents::deliver` gets `[dune] The owner answered your question "<title>": <body>` (source `owner_answer`);
    - pending notices of the thread are cleared;
    - an answered question's post is not routed again to the same agent *(plan call: one delivery per answer)*.
  - **`inbox.list`** answers every pending request as an `InboxItem`: `id` and `message_id` are the message id; `thread_id`; `agent_id`; `title`; `summary`; `created_at`. **`inbox.dismiss {item_id}`** clears a `notice` only; any other kind is `bad_request` `only notices can be dismissed`.
  - **`approval.answer {message_id, approve, note}`** (`answer.rs`, in `waits()`):
    - a message without an approval request is `bad_request` `nothing to approve here`; an answered one is `conflict` "This was already answered.";
    - it records the answer, publishes `message.updated` (the part's state), `inbox.updated` and `project.updated`;
    - it delivers to the asking agent's current session (`session_for`, so a deleted session is replaced) the spec §6 line;
    - for an approved `merge`, it first runs `merge_session(state, <the request's session>, None)` (`merge.rs`) and posts as `dune` either `Merged <branch> into <base> (<short commit>).` or `The merge stopped: <conflicting paths, or the reason>. Nothing changed.`, then delivers that line with the approval.
  - **Status:** `roster::view::agent` gives `waiting_owner` while `pending_for_agent > 0` or the session has an unanswered `Permission` item. `Project.pending_for_owner` is `pending_count`.

- [ ] **Step 1: Write the failing tests.** In `inbox.rs` (direct spawner, fake agents):
  - `ask_owner_posts_a_question_and_the_owners_post_answers_it` (the tool result holds the answer, and `inbox.updated` empties);
  - `a_late_answer_wakes_the_agent` (`ask_wait = 100 ms`; the answer arrives later as a prompt starting `[dune] The owner answered`);
  - `notify_owner_leaves_a_notice_that_a_post_clears`, and `inbox_dismiss_clears_only_notices`;
  - `request_approval_posts_an_approval_part_and_an_inbox_item`;
  - `approving_records_it_and_tells_the_agent`, `rejecting_with_a_note_tells_the_agent_the_note`;
  - `a_second_answer_is_a_conflict`;
  - `an_answer_reaches_a_replaced_session` (the session was deleted first);
  - `an_approved_merge_merges_the_agents_worktree` (the base gets the commit, and dune's post names it);
  - `a_conflicting_merge_approval_changes_nothing` (a dirty base: the refs stay, and the post gives the reason);
  - `pending_requests_count_for_the_project_and_make_the_agent_wait`;
  - `inbox_list_spans_every_project`.

  Run: `cargo nextest run -p dune-daemon --test inbox`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Run them three times. Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon,mcp): the inbox, ask_owner, notify_owner and approvals`.

### Task 11: Work items

**Files:**
- Create:
  - `crates/dune-daemon/src/work/{ids.rs,items.rs,patch.rs,activity.rs,comments.rs}`;
  - `crates/dune-mcp/src/tools/work/{mod.rs,work_items.md,work_item_create.md,work_item_update.md,work_item_comment.md}`.
- Modify: `crates/dune-daemon/src/work/{mod.rs,routes.rs,mcp.rs}`, `crates/dune-mcp/src/tools/{mod.rs,registry.rs}`
- Test: `crates/dune-daemon/tests/work_items.rs`

**Interfaces:**
- Consumes: Task 4 `work_items.rs`, `work_activity.rs`; Task 6 `resolver`; Task 8 `deliver_text`; Task 2 `normalize`.
- Produces:
  - **Ids** (`ids.rs`): `prefix_for(project_name: &str, taken: &[String]) -> String`: the first word's ASCII letters, uppercase, up to 5 (`PRJ` when there are none), then `2`, `3`, … appended while taken.
  - **`work_item.list`** answers the items. `assignee` is the current name and `assignee_id` the id.
  - **`work_item.get {item_id}`** answers `work_item.detail`:
    - `description`;
    - `activity`, oldest first: the item's creation as an event entry (`created the item`), stored events, and comments with their replies;
    - `reactions` as `{ <reaction>: [who, …] }`, with `owner` for the owner and agent names otherwise.
  - **`work_item.create`:**
    - a title is 1–200 chars and a description at most 64 KiB;
    - labels as in the spec §7; the priority is 0–4 (default 3); `state` starts at `backlog`;
    - `creator` is `owner`, or the agent through MCP;
    - it writes the `created the item` event, then publishes `work_item.updated` and `work_item.activity`.
  - **`work_item.update {item_id, patch}`** (`patch.rs`):
    - checks the patch: an assignee that resolves to no live agent is `bad_request` `<x> is not on this project's team`; an unknown team is `bad_request` `unknown team`; a label over 32 chars is `bad_request` `a label is at most 32 characters`; more than 16 labels is `bad_request` `an item has at most 16 labels`;
    - applies it, sets `updated_at`, and writes one event entry from `describe_edit(&WorkItemPatch, &Resolver) -> String`, which picks the spec §7 sentence by the first field set, in the order state, kind, labels, priority, assignee, team, then `changed it` *(plan call: the PWA's order)*;
    - publishes `work_item.updated` and `work_item.activity`.
  - **`work_item.comment {item_id, body, reply_to}`** (`comments.rs`):
    - the body is 1–16 KiB after trimming ("Write something first." when empty);
    - it is `normalize`d; `reply_to` must be a comment of that item (a reply to a reply attaches to its comment);
    - each mentioned agent gets `deliver_text` with `[dune] <author> commented on work item <id> "<title>" (entry <entry id>):`, a line break and the body, with no reply thread, under the hop rule of Task 9;
    - it answers `work_activity` with the comment, or the parent comment carrying the new reply, and publishes `work_item.activity` with the same entry.
  - **`work_item.react {entry_id, reaction}`:** `toggle_reaction` for `owner` (or the agent); `Reaction::Unknown` is `bad_request` "Unknown reaction." It answers and publishes like a comment.
  - **Tools** (extended; agents act under their own name):
    - `work_items {state?, assignee?, limit?: u32 (default 50, max 200)}`: one line per item, `<id> [<state>] p<priority> <title> — <assignee or unassigned>`;
    - `work_item_create {title, kind, description?, priority?, assignee?, labels?}`;
    - `work_item_update {id, …patch fields}`;
    - `work_item_comment {id, body, reply_to?}`.

- [ ] **Step 1: Write the failing tests.** In `work_items.rs`:
  - `item_ids_use_the_project_prefix` (project `club-device` → `CLUB-1`; a second project `club-web` → `CLUB2-1`);
  - `an_update_writes_the_pwas_sentence` (each field: `moved it to in progress`, `made it a bug`, `set the labels to ui, login`, `set the labels to none`, `changed the priority`, `assigned it to Tony`, `unassigned it`, `moved it to the Core team`);
  - `the_detail_has_the_description_and_the_timeline_oldest_first`;
  - `a_reply_attaches_to_its_comment_even_when_given_a_reply`;
  - `reactions_toggle_and_show_who`;
  - `an_unknown_reaction_is_refused`;
  - `bad_labels_and_unknown_assignees_are_refused_in_words`;
  - `a_mention_in_a_comment_reaches_the_agent` (the prompt starts with `[dune] owner commented on work item CLUB-1`);
  - `an_agent_creates_and_comments_through_mcp` (the activity's `who` is the agent's name);
  - `updates_publish_item_and_activity_events`.

  Run: `cargo nextest run -p dune-daemon --test work_items`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon,mcp): work items with updates, comments, reactions and activity`.

### Task 12: Agent notes

**Files:**
- Create:
  - `crates/dune-daemon/src/notes/{files.rs,dir.rs,ops.rs}`;
  - `crates/dune-mcp/src/tools/memory/{mod.rs,memory_save.md,memory_delete.md}`.
- Modify: `crates/dune-daemon/src/notes/{mod.rs,routes.rs,mcp.rs}`, `crates/dune-daemon/src/roster/view.rs` (`memory_lessons`), `crates/dune-daemon/src/config.rs` (`notes_dir`, default `<data dir>/notes`), `crates/dune-mcp/src/tools/{mod.rs,registry.rs}`
- Test: `crates/dune-daemon/tests/notes.rs`, unit tests in `notes/files.rs`

**Interfaces:**
- Consumes: Task 6 roster rows (the slug and the project).
- Produces:
  - **Files** (`files.rs`, pure): `render_note(&NoteFile) -> String` and `parse_note(text: &str) -> Result<NoteFile, String>`, where `NoteFile { id, kind: NoteKind, agent_id, created: u64, updated: u64, source: String, text: String }`, in the spec §8 shape. A frontmatter value is one line; the text is everything after the closing `---` line, with one trailing newline removed.
  - **The directory** (`dir.rs`): `NotesDir::new(root: PathBuf)`:
    - `dir_for(scope: NoteScope, project: Option<&str>, slug: &str) -> Result<PathBuf, Failure>`, which checks `slug` (`^[a-z0-9][a-z0-9-]{0,39}$`) and the project id (`^p_[0-9a-f]{16}$`);
    - `read_all(&self, dir) -> Vec<NoteFile>`, which skips unreadable or malformed files with a `WARN`;
    - `write(&self, dir, &NoteFile)`, through a temporary file in the same folder and a rename, mode 0600, with folders mode 0700;
    - `remove(&self, dir, id)`.

    Note ids are checked against `^n_[0-9a-f]{16}$` before any path is built.
  - **Commands** (`ops.rs`):
    - `memory.list {agent_id, kind}`: the agent's project notes, then its global notes (by slug), newest `updated` first;
    - `memory.get {note_id}`: the note is found by id in the project layers of the live and removed agents, then the global layer;
    - `memory.save`: with no `note_id` it creates the note (`source: owner`); with one it replaces the text, and also the kind and scope (moving the file when the scope changed). An empty text is "Write something first.", over 4 KiB "A note is at most 4 KiB." (`bad_request`). It publishes `memory.changed` and `agent.updated` (`memory_lessons`);
    - `memory.delete {note_id}`: removes the file and publishes the same events. A missing note is `bad_request` `unknown note`.

    A per-folder `tokio::sync::Mutex` serializes writes.
  - **Tools** (extended): `memory_save {text, global?: bool}` writes a `memory` note with `source: <project id>:<slug>`; `memory_delete {id}` deletes only the agent's own `memory` notes, and any other note is `isError` `you can delete only your own memories`.
  - `Agent.memory_lessons` counts the agent's `memory` notes in both layers.

- [ ] **Step 1: Write the failing tests.**
  - Unit (`files.rs`): `a_note_round_trips`, `a_note_without_frontmatter_is_an_error`.
  - `notes.rs`:
    - `the_owner_saves_lists_edits_and_deletes_a_note`;
    - `a_global_note_reaches_an_agent_with_the_same_slug_in_another_project`;
    - `a_rename_keeps_the_notes`;
    - `changing_the_scope_moves_the_note`;
    - `a_note_over_4_kib_is_refused_in_words`;
    - `a_bad_note_id_never_builds_a_path` (`../../x`, `n_..`);
    - `an_agent_saves_a_memory_through_mcp_and_cannot_delete_an_instruction`;
    - `memory_lessons_counts_memory_notes`;
    - `memory_changed_is_published`.

  Run: `cargo nextest run -p dune-daemon --test notes`. Expected: FAIL.
- [ ] **Step 2: Implement it.**
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(daemon,mcp): agent notes in a project and a global layer`.

### Task 13: The session preamble, first cut

**Files:**
- Create: `crates/dune-core/src/preamble/{mod.rs,template.md,cut.rs}`, `crates/dune-core/tests/golden/preamble.md`, `crates/dune-daemon/src/agents/preamble.rs`
- Modify: `crates/dune-core/src/lib.rs`, `crates/dune-daemon/src/agents/{mod.rs,plan.rs,turn.rs,ops.rs,session.rs,events.rs}` (the preamble replaces the trailer rule for agent sessions; the compaction flag)
- Test: `crates/dune-core/tests/preamble.rs`, `crates/dune-daemon/tests/preamble.rs`

**Interfaces:**
- Consumes: Task 5 `tokens::estimate`; Task 6 roster rows; Task 12 `NotesDir`; plan 3 Task 15 the `.dune/rules.md` and `.dune/rules.d/` layout; plan 4 Task 10 `read_decls`' safe file opening.
- Produces:
  - **Input** (`dune_core::preamble`): `PreambleInput { name, id, slug, role, description: Option<String>, engine, model: Option<String>, project_id, project_name, work_item: Option<String>, rules: Option<RulesFile>, role_rules: Option<RulesFile>, instructions: Vec<String>, memories: Vec<String> }`, where `RulesFile { path: String, text: String }`.
  - **`render(&PreambleInput) -> Preamble`**, where `Preamble { text: String, tokens: usize, cut: Vec<String> }`. `template.md` holds the fixed parts in this order:
    1. `# Who you are`: name, id, role, description, engine and model, project, work item;
    2. `# How dune works`, these rules, one short paragraph each:
       - you work in your own git worktree; dune merges your green work;
       - end every commit message with `Agent-used: <name> <project id>:<slug>`, appended to an existing `Agent-used:` line when there is one;
       - messages are markdown with directives: mention an agent as `{!@agent(id: "…", name: "…")!}`, and cite a code symbol as `{!@code-reference(symbol: "…", file_name: "…", kind: "…")!}`, never as a code span;
       - you get thread messages as prompts that start with `[dune]`; answer with `thread_post`, which replies in the thread you were called from;
       - verbatim: "Tool descriptions are short. Call `tool_info` before first using a tool you have not used in this session.";
       - for a long wait, end your turn and use `task_notify`: the notification wakes you;
       - when you are blocked on a decision, use `ask_owner`; do not guess;
       - verbatim, the shell rule of the agent tools spec §2.17 ("Prefer dune's tools to shell pipelines. … write a file instead.");
    3. `# Project rules`: the first 40 lines of `rules`, cut back to the last line before a heading (`#`) when the cut falls inside a section, then `The rest is in <path>.`; then `role_rules` the same way;
    4. `# Your notes`, only when there are any: `Standing instructions from the owner:` with each instruction as a bullet, then `What you remember:` with one bullet per memory (its first line, cut at 120 chars). Each list is capped at 150 lines.
  - **The ceiling** (`cut.rs`): when `tokens > 8 000`, cut the rules excerpts from the end, then the memory bullets oldest first, until it fits. Each cut is named in `cut` and in a last line, `dune cut from this preamble: <parts>.` Parts 1 and 2 are never cut.
  - **The daemon** (`agents/preamble.rs`): `preamble_for(state, agent: &AgentRow, session: &SessionRow) -> Result<String, Failure>`:
    - it reads `.dune/rules.md` and `.dune/rules.d/<agent_type>.md` from the session's work dir with the `RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS` open plan 4 uses, at most 64 KiB each;
    - it reads the notes from Task 12;
    - `work_item` is the newest `in_progress` item assigned to the agent, as `<id> <title>`;
    - it logs the token count at `DEBUG`.

    An agent session's `session/new` instructions become the preamble. Other sessions keep `instructions()`.
  - **After compaction:** a `Compaction {done: true}` item on an agent session sets the session actor's `owes_preamble`. The next prompt, steer or delivery is prefixed with the preamble and a blank line, then the flag clears. This uses the same path as the existing `owes_rule` of acp-command profiles.

- [ ] **Step 1: Write the failing tests.**
  - `crates/dune-core/tests/preamble.rs`:
    - `the_sample_agent_renders_the_golden` (`golden/preamble.md`, for a fixed sample input);
    - `the_shell_rule_and_the_tool_info_line_are_verbatim`;
    - `rules_are_cut_at_a_heading_after_40_lines_with_the_path`;
    - `no_notes_means_no_notes_section`;
    - `instructions_come_before_memories_and_both_cap_at_150`;
    - `past_8000_tokens_rules_go_first_then_old_memories_and_the_cut_is_said`;
    - `identity_and_how_dune_works_are_never_cut`.
  - `crates/dune-daemon/tests/preamble.rs` (fake agent `instructions`):
    - `an_agent_session_gets_its_preamble` (the name, the id, the slug trailer and a project rule line);
    - `a_plain_session_keeps_the_trailer_rule`;
    - `the_agents_notes_are_in_its_preamble`;
    - `a_symlinked_rules_file_is_not_read`;
    - `after_a_compaction_the_next_prompt_starts_with_the_preamble` (the fake reports a compaction; the next delivery's prompt starts with `# Who you are`, and the one after it does not).

  Run: `cargo nextest run -p dune-core --test preamble && cargo nextest run -p dune-daemon --test preamble`. Expected: FAIL.
- [ ] **Step 2: Implement it.** If the fake agent cannot report a compaction yet, add a `compact` prompt word in `crates/dune-adapters/src/fake/dispatch.rs` that emits the compaction notification plan 2 folds into `Compaction {done: true}`, and add that file to this task's commit.
- [ ] **Step 3: Run the tests.** Expected: PASS.
- [ ] **Step 4: Commit.** Message: `feat(core,daemon): the session preamble for agents`.

### Task 14: Docs, end-to-end smoke and the owner's check

**Files:**
- Create: `scripts/smoke-docker-agents.sh` (sourced by `scripts/smoke-docker.sh` after the machines checks)
- Modify:
  - `scripts/smoke-docker.sh`;
  - `docs/DESIGN.md`:
    - §9.1: the roster lives in the store in stage A, and files come in B2;
    - §12: the trailer's agent id is the slug;
    - §22: stage A routing, replies with `thread_post`, the hop bound;
    - §22.1: comments, labels and reactions on items, and `CLUB-28` ids;
    - §23: notes in a project and a global layer until B2;
  - `docs/superpowers/specs/2026-12-25-agent-memory-design.md` §3.1: the opaque id beside the slug, pointing to this plan's spec;
  - `docs/superpowers/specs/2026-12-26-agent-tools-design.md` §2.0: `thread_post` in the core list; §4: the rows for `ask_owner`, `notify_owner`, `tool_info` and the preamble name plan 5;
  - `docs/ROADMAP.md`: the A4 row links this plan and the spec.

**Interfaces:**
- Consumes: everything above.

- [ ] **Step 1: Write the smoke checks.** `check_agents` uses `dune client` against the real launcher, with fake-profile agents, in the `smoke-agents` project of the earlier checks:
  1. **Roster:** post `/init` in the Chat. Wait for `init.updated` `done`. Then `team.list` shows `Core` with Pearl as lead and orchestrator, and each agent has an `ag_` id.
  2. **Chat:**
     1. Post `hello Pearl\nfake: mcp thread_post {"body":"hi owner"}` in the Chat.
     2. A message from Pearl with body `hi owner` arrives as `message.posted`, and `message.seen` names Pearl with her id.
  3. **Mention:**
     1. In `#agents`, post a body that mentions a specialist by id.
     2. Only that agent's session gets a prompt starting with `[dune] owner in #agents`.
     3. Rename the agent. `thread.messages` shows its mention part with the same id. Renaming another agent to the same name in another case answers `conflict` "… is taken in this project."
  4. **Inbox:**
     1. Pearl's fake runs `mcp request_approval {"kind":"merge","title":"smoke merge","summary":"one file"}`, after a commit in her worktree.
     2. `inbox.list` has a `merge` item.
     3. `approval.answer` `approve: true` empties the inbox, merges her branch into the base (the commit is on the base, through `git log` in the sandbox), and posts dune's `Merged` line.
  5. **Question:** a fake runs `mcp ask_owner {"question":"which port?"}`. The owner posts `7420` in that thread, and the fake's tool result holds `7420`.
  6. **Work items:**
     1. `work_item.create` gives `SMOKE-1`.
     2. `work_item.update` moves it to `in_progress`.
     3. `work_item.comment` with a reply and a `thumbs-up` reaction.
     4. `work_item.get` shows the sentence `moved it to in progress`, the comment, the reply and the reaction.
  7. **Notes:** `memory.save` a global instruction for Pearl. A new Pearl session's `instructions` prompt shows the preamble with that instruction and `Agent-used: Pearl <p_…:pearl>`.
  8. **Tools:** a fake runs `mcp tool_info {"name":"wait_for"}`, and the answer is the manual. `mcp tool_search {"query":"declared task"}` lists `run_task`.

  Run: `DOCKER_HOST=ssh://<devbox> scripts/smoke-docker.sh`. Expected: `smoke ok`.
- [ ] **Step 2: Update the docs** as listed in Files. After editing DESIGN.md, run `wl-copy < docs/DESIGN.md`. After editing each spec, `wl-copy` it too.
- [ ] **Step 3: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0.
- [ ] **Step 4: Commit.** Messages: `test(docker): agents and conversation end to end` and `docs: agents, threads, the inbox, work items and notes`.
- [ ] **Step 5: Manual check by the owner (not automated).** On the devbox, with the real domain, through `dune client` now; it is repeated through the PWA once A5 wires the adapters:
  - run `/init` on a real project with Claude, and read the default team it made;
  - ask Pearl in the Chat for a small feature, and watch her open a thread and call a specialist by mention;
  - have the specialist ask a question with `ask_owner`, and answer it in the thread;
  - approve a merge from the thread, and see the commit on the base;
  - move a work item, comment on it with a mention, and see the agent answer;
  - add a global instruction for an agent, and see it obeyed in its next session;
  - confirm that a Claude agent calls `tool_info` before using a tool for the first time.

  Record the result in the PR description.
