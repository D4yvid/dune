# Roadmap

This file orders the work from today to the end of the milestones in DESIGN §26. It also sets the rules that keep the code organised while features land one by one, a lot of them from inside dune itself.

DESIGN §26 says *what* each milestone holds. This file says *in which order* the work happens, and *how* each piece lands.

## 1. Stage A: dune usable

**The goal:** the owner works inside dune from the PWA on the devbox. The owner can chat with agents in project threads and in 1:1 conversations, and agents work in worktrees and merge back. The owner can browse the docs and the codebase, approve from the Inbox, add machines with terminals, and install tools and languages.

| Block | Scope | Size |
|---|---|---|
| A1. Plan 3, agent services (`docs/superpowers/plans/2026-12-25-agent-services.md`) | Tasks 1–16 and 19. Tasks 17 and 18 move to stage B. | 10 tasks left |
| A2. Usable skeleton (`docs/superpowers/plans/2026-12-27-usable-skeleton.md`, spec `docs/superpowers/specs/2026-12-27-frontend-integration-design.md`) | The PWA conversations wired to the real daemon; the daemon serves the web build; devbox deploy with a domain and TLS; the plan-2 real-engine check | about 3 tasks, right after plan 3 Task 11 |
| A3. Plan 4, machines (DESIGN §13) | Join token and approval, `dune node`, SSH targets, machine settings and history, per-project subsets, PTY terminals, `run_task`. From the agent tools spec: `task_notify`, `task_wait`, `wait_for`, `script` with `dune.edit`, `test_run` and `build` | about 12 tasks |
| A4. Plan 5, agents and conversation (DESIGN §9, §10, §22) | Named agents with stable ids, the orchestrator, the owner posting in threads, mentions and markdown directives as the message source, agent notes, work item edits, Inbox approvals, the first cut of the session preamble, `tool_info` and the tool tiers | about 12 tasks |
| A5. Plan 6, frontend integration | Docs (tree, read, git history), codebase (file tree, source read), git branches, global tools and languages with nixpkgs search, onboarding state, logout, project settings, swapping every mock adapter for the real one, and the owner's end-to-end check | about 12 tasks |

**Stage A ends** when the owner's end-to-end check in A5 passes. From then on, dune is developed inside dune.

**The backend implements the full contract, even where the behaviour behind it is simple.** The PWA was designed for the whole product, and no screen changes to fit an unfinished dune. Each screen's adapter gets its real backend with the contract complete, and the order of the blocks only decides how much behaviour sits behind that contract.
- **Complete from stage A:**
  - chat and 1:1 conversations;
  - worktrees and merges;
  - machines and terminals;
  - the Inbox and its approvals;
  - browsing docs and code;
  - tools and languages.
- **Teams: the full contract, simple behaviour.**
  - Each project has a real roster with ids, and the orchestrator routes the owner's thread posts by mention.
  - Work items have a real state, assignee and priority, and agent notes are plain memory files.
  - Leases, dependencies, delivery levels, the loop guard and the two memory layers come in B2, without changing the shapes.
- **Pages whose engine comes later** (Views, Skills, MCP servers, subscription limits, symbols):
  - reads answer with real data, often empty at first (Skills lists the real files in `~/.dune/skills` and `.dune/skills`), and the screen shows its empty state;
  - writes without an engine answer `not_available`, and the UI shows a calm "not available yet" message;
  - nothing pretends to work.
- **The frontend's part.** Every screen gets loading skeletons, local error states that never crash the app, empty states and the "not available yet" message. The adapters are the only seam, so swapping a mock for the real adapter changes adapter files only.

The frontend gap inventory decides what A4 and A5 must add, together with its contradictions (message format, agent ids, data that lives only in localStorage). Each of those gets a ruling in the spec of the plan that touches it, before that plan is written.

## 2. Stage B: after dune is usable

Each block is a milestone of its own. It gets a spec, or a DESIGN section detailed enough to plan from, then a plan, then subagent-driven execution with reviews. The blocks run in this order, unless the owner reorders them.

| Block | Scope | Source |
|---|---|---|
| B1. Deferred and hardening | Plan 3 Task 17 (resource usage) and Task 18 (Antigravity, native ACP, engine-swap handoff); subscription limits (5-hour and weekly windows) for the limits UI; `proc`, `try`, `bisect`, `logs`, `secret_use`; the mobile shell (Capacitor) | plan 3, the agent tools spec §2.10–2.15 |
| B2. Rest of milestone 2: team and channel | Leases and dependencies, delivery levels, the loop guard, workflow mode C in full, the merged view and presence, the Memory page and both memory layers, work item activity, comments, reactions and labels, the approval policy engine | DESIGN §9, §10, §22, §23, the agent memory spec |
| B3. Milestone 3: project memory | The full docs layout, the logbook guard, state machines, dependency sheets, staleness, rules layers, recall and search, pinned facts, the Skills page, `docs_lookup`, and the full preamble with its mechanical budget check | DESIGN §11, §12, §23, §24, the agent tools spec §2.6 and §2.17 |
| B4. Integrations | The MCP servers page (external MCP servers per project and global), `checkpoint`, `rollback`, `second_opinion`, context budget and hand-off | the agent tools spec §2.7, §2.9, §2.13 |
| B5. Milestone 4: quality gates and code intelligence | The codegraph and symbols (tree-sitter index), `dune.code` (tree-sitter and LSP: rename, references, signature, move, extract, duplicates), the TDD, property, fuzz and mutation gates, impact-based test selection, the pentest team | DESIGN §14, §15, §16, the agent tools spec §2.1.2 and §2.5 |
| B6. Milestone 5: document ingest | | DESIGN §17 |
| B7. Milestone 6: views, publishing and streams | The Views page, the view sandbox and capability bridge, stream widgets, the display server (X11 or Wayland), emulators and VMs, `ui_check` | DESIGN §18, the agent tools spec §2.16 |
| B8. Milestone 7: design tool | | DESIGN §19 |

The unscheduled items in DESIGN §26.1 (distributed reverse engineering, network policy per project, agent containers) stay unscheduled until the owner schedules them.

## 3. Rules that keep the code organised

These rules apply to every block in both stages, on top of AGENTS.md.

### How work lands

1. **Spec, plan, execution.** No feature lands from a chat request straight into the main code paths. A feature first gets a spec (or a DESIGN section detailed enough to plan from), then a plan, then subagent-driven execution with a review per task and a whole-branch review at the end.
   - **The one exception:** small UI tweaks in rapid owner rounds, which go straight in as edits.
2. **Problems found while using dune go into dune.** Once stage A ends, every bug or rough edge the owner or an agent finds is recorded as a work item in dune itself. Bugs get a `bugfix/*` branch with a regression test. Missing behaviour goes into the next block's spec. Nothing is patched ad hoc on the side.
3. **Each block starts with a preparation task.**
   - It splits files close to the 300-line limit before new code lands in them.
   - It folds anything the previous block noticed outside a task's scope into a proper task, such as module boundaries that grew awkward or duplication across modules.
   - It never holds review findings: those are fixed in the round that found them.

### Boundaries

4. **The contract comes first.**
   - A new command or event is added to `dune-proto` first, and the TypeScript types are regenerated in the same task, before any handler or UI.
   - The wire changes only additively (AGENTS.md rule 10).
5. **One domain, one module.**
   - In the daemon, each domain has its own module: `agents/`, `machines/`, `docs/`, `code/`, `usage/` and so on.
   - Each domain registers its commands with the router in `server/commands.rs` and owns its handlers.
   - A domain reaches another only through a trait or a function that the other exports, never through its internals.
   - Store access goes through the per-domain functions in `dune-store`. No other crate writes SQL.
6. **Privilege stays in the launcher.**
   - Anything that needs root or the agent user goes through the launcher protocol, as one small, audited op.
   - The daemon never shells out as another user.
7. **The frontend has one adapter per domain.**
   - Each domain under `web/src/lib/adapters/` has one interface, with a mock implementation and a real one. Components never call the API directly.
   - When the real adapter lands, its mock is reduced to test fixtures, and the screens use the real one.
8. **Agent tools live in `dune-mcp`.**
   - Each tool has its manual beside its code (agent tools spec §2.0), and one module per tool family.
   - A tool calls the daemon through the MCP socket. It never reads the daemon's store directly.

### Checks

9. **Each block's whole-branch review includes an architecture check.**
   - Do new modules respect the boundaries above?
   - Did any domain reach into another?
   - Is there dead code from replaced mocks or stubs?
   - The review's findings are fixed before the merge, like any other finding.
10. **The gates stay mechanical.** Files of 300 lines or fewer, cognitive complexity of 15 or less, jscpd for duplicate code, the commit check and the generated TypeScript types all stay in `scripts/verify.sh` and CI. A gate is never dodged: renaming identifiers to get past jscpd, or splitting a function only to beat the complexity count, is a review finding.

## 4. Keeping this file current

- When a block starts, its row gains a link to its spec and plan.
- When a block ends, its row is marked done, with the merge commit.
- When the owner reorders the blocks, the change goes here and in the dashboard's roadmap file.
