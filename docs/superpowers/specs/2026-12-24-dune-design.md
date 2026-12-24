# dune: design

Status: draft, pending owner approval
Date: 2026-12-24
License: AGPL-3.0-only (code reused from moe, which is AGPL-3.0-only)

This document has two parts. **Part I** is the umbrella design: the intent, every decision made so far, and how the pieces fit together. **Part II** is the detailed design of the first milestone, the core, which is what gets planned and built first. The other milestones get their own detailed design when their turn comes.

---

# Part I: umbrella design

## 1. Intent

dune is a personal AI harness for software development. It runs on a server (the owner's main devbox), never on the device used to reach it, and is used from a SvelteKit PWA on any device.

The owner wants to stop babysitting agents. He gives a task to an orchestrator agent, a team of specialized agents discusses it, plans it, builds it, tests it and attacks it, and he only steps in to approve the plan, approve the merge, steer when he changes his mind, and decide anything irreversible. He follows everything live.

dune must work with **any agent harness that speaks ACP** (Agent Client Protocol), using the owner's existing subscriptions: Claude Code, Codex, Antigravity, Kimi, nexo and others. Harnesses that do not speak ACP natively (Claude Code, Codex) get adapters.

The reference implementation for many mechanisms is **moe** (https://github.com/ry-diffusion/moe), a harness by a friend of the owner. Its ADRs (`docs/adr/` in that repo) are treated as a specification: each one records a problem, a solution and why. Code may be copied from moe (both projects are AGPL-3.0-only). dune is its own core, not a fork: moe's central model (one orchestrator, anonymous workers, a kanban of cards, a GPUI-only UI) is different from dune's (a named team in a channel, a web frontend).

## 2. Goals

1. Run any ACP agent, with steering (messages delivered mid-turn) where the agent supports it.
2. Autonomous, coordinated teams of specialized agents per project, with an orchestrator the owner talks to.
3. Real-time agent-to-agent messaging in a channel the owner can watch and join.
4. A project memory that is always up to date: ADRs, specs, plans, a logbook (Bitácora), state machine docs, dependency sheets, an environment history.
5. Code intelligence (codegraph) good enough to answer "who calls `Foo::print_stuff`" exactly, including on decompiled, obfuscated code.
6. Strict quality: full TDD, property-based testing, fuzzing, mutation testing, pentesting of every feature.
7. Understand any document the owner drops in, whatever the underlying agent supports.
8. Agent-made views (with live JS widgets, device and simulator streams), published documents, an agents-only design tool.
9. A frontend that is real-time everywhere, PWA-first and optimized for every device, with the fixed v9 design.
10. Work on several machines (devbox, build boxes, production, a Mac) under explicit per-project permissions.

## 3. Non-goals

- Multi-user or multi-tenant. dune is single-user. Anyone else who wants it deploys their own instance.
- Running on the client device. The server is always remote.
- A Kindle browser target. The Kindle (jailbroken) gets a separate X11 app later, owner-only, out of scope here.
- Distributed services or a message broker.
- Being a general chat app. dune is 100% about software development and personal projects (plus small projectless utility tasks).

## 4. Anti-goals (would make it a failure even if it works)

- The owner has to babysit sessions turn by turn.
- The owner approves things without seeing their context (approvals outside the conversation).
- An agent edits the logbook, rewrites history, or reaches a machine its project did not allow.
- Docs silently drift from the code.
- Anything technical in Portuguese.

## 5. Hard rules

- **English only for everything technical**: code, identifiers, comments, docs, folder names, routes, commit messages, specs, plans, ADRs, UI strings of the default frontend. This is a locked global rule dune enforces on agents and also applies to dune's own repository. (Conversation with the owner can be in any language.)
- **Agent names**: random Greek names by default, renamable. The default orchestrator is **Pearl** (name configurable).
- **Irreversible or outward-facing actions always go to the owner**, in every mode: deploys to production, migrations on real data, deleting data or worktrees with changes, spending money, contacting people, secrets and credentials.
- **dune follows its own rules.** Every rule dune applies to the projects it manages applies to the dune repository too: Conventional Commits, GitFlow (`main` for releases, `master` for development, `feature/*` and `bugfix/*` branches merged into `master` by pull request, no direct pushes to `main` or `master`, no merge without the owner's permission), the full quality baseline (§12.1), TDD (§14), English only. The repository is public on GitHub under AGPL-3.0-only; development is committed and pushed there so the owner can follow it.
- **No approval without context.** Approve buttons exist only inside the conversation or document where the request is made, never in the inbox, a notification or a toast.

## 6. Approaches considered

### 6.1 Backend structure

| Option | Summary | Verdict |
|---|---|---|
| A. One process | One Rust binary does everything in-process. | Rejected: a crash or update kills every agent mid-turn; heavy OCR/indexing competes with the real-time channel. |
| **B. Core + supervised processes** | A daemon owns state, API, channel, rules and approvals, and spawns supervised processes: one detached holder per agent (survives daemon restarts), codegraph indexers, document ingest, stream relays, machine task runners. One binary with several roles. | **Chosen by the owner.** It is the shape moe converged on; nothing stops when the server restarts. |
| C. Distributed services + broker | Services over NATS or similar. | Rejected: scale the owner will never use (single-user). |

### 6.2 Build on moe or build our own core

| Option | Verdict |
|---|---|
| Fork moe, write a Svelte client to `moe-daemon`'s `/v1` | Rejected. moe's heart (`moe-host`, ~52k lines) is a card kanban with one orchestrator and depth-1 anonymous workers; dune's is a named team in a channel spawning subagents. moe chose one GPUI UI (ADR 0049); several features exist only in its desktop shell (ADRs 0083, 0090, 0125). It changes very fast (134 ADRs in under four weeks, formats change without notice), so a fork with a changed core cannot follow upstream. macOS-first; Portuguese strings. |
| **Own core, moe's ADRs as the spec, copy useful code** | **Chosen.** The owner accepted AGPL-3.0-only so code can be reused. First candidates: `moe-acp` (ACP client, holder) and `moe-adapters` (Claude and Codex adapters). |

### 6.3 Other approaches decided in conversation

- **Who approves (autonomy mode)**: A (approve plan only), B (fully autonomous), **C (approve plan and merge, steer anytime): chosen.**
- **Agent memory**: continuous sessions for all, fresh-per-task for all, **mixed (Pearl continuous, the rest fresh with their own memory): chosen.**
- **Design**: Figma as the source, own design-as-code, hybrid. **Own design tool: chosen** (a minimal Figma-like canvas, agents-only editing).
- **Main screen**: channel (Discord-like), mission control, inbox-first. **Channel with an inbox tab: chosen** (see §20).

## 7. Architecture overview

```
 devices (PWA)                     server (devbox)
 ┌──────────┐   HTTPS + WSS   ┌───────────────────────────────────────────┐
 │ SvelteKit│◄───────────────►│ dune daemon (role: serve)                 │
 │  PWA     │  JSON messages  │  API · event hub · channel · rules ·      │
 └──────────┘  binary streams │  approvals · scheduler · store (SQLite)   │
                              │        │ spawns / supervises              │
                              │        ▼                                  │
                              │  dune hold  ×N  (one per agent session,   │
                              │     detached; runs the ACP agent/adapter) │
                              │  dune index     (codegraph indexers)      │
                              │  dune ingest    (OCR, transcription, ...) │
                              │  dune relay     (device/simulator streams)│
                              │  dune task-run  (machine tasks, queues)   │
                              └──────────────┬────────────────────────────┘
                                             │ ssh (only allowed machines)
                               build-box · production · Mac (iOS simulator)
```

- **One binary, several roles** (`dune serve`, `dune hold`, `dune acp claude|codex`, `dune task-run`, `dune index`, `dune ingest`, `dune relay`, `dune mcp`).
- **Process registry and resource usage**: the daemon records every process it starts or adopts (holders, agent processes and everything they spawn, task runners, indexers, ingest workers, relays, MCP servers, and itself) and exposes dune's complete resource usage through the API: per process, per agent, per session, per project, and the total. API only for now; the frontend decides later where to show it.
- **SQLite is the source of truth** for server-side state (moe ADR 0002, 0040, 0044). Project knowledge that belongs to a project lives in the project's git repo.
- **Agents talk to dune through an MCP server** that dune exposes to every agent session (`dune mcp`): channel messages, recall, search, codegraph, run_task, skills, logbook entries, views, publishing. Tool access is gated by the agent's role (moe ADR 0053/0083 role check).
- **The frontend is a separate track** and talks to the daemon only through the versioned API.

## 8. Agents and engines

- **ACP client** in the daemon/holder, based on `moe-acp`. Every agent runs as a subprocess under a detached holder (moe ADR 0003): the holder owns the process, journals output with sequence numbers, and replays from a sequence to whichever daemon attaches. Daemon restarts do not stop agents.
- **Adapters** for harnesses without native ACP, based on `moe-adapters`: Claude Code (`claude -p` stream-json + control protocol) and Codex (`codex app-server`). Antigravity, nexo and others speak ACP directly.
- **Capabilities**: dune reads each agent's ACP `promptCapabilities` (image, audio, embedded context) at initialize and adapts inputs (§17).
- **Steering**: dune's `_dune/steer` ACP extension delivers a message into a running turn (moe ADR 0012: Claude via a stream-json user message with `priority: "next"`, Codex via `turn/steer`). Agents that cannot steer get the message queued until their turn ends, and the UI says so.
- **Engine profiles**: an engine + account + model, so different agents can run on different harnesses/subscriptions (e.g. Pearl on Claude, Mark on Codex, Saul on Kimi). Quota/usage limits pause work instead of failing it (moe ADR 0034).
- **Engine installation from the UI**: on machines with Nix (always the case in the Docker image), dune installs, updates and removes agent harnesses itself through Nix profiles of the agent user (e.g. `nix profile add nixpkgs#claude-code`), from an Engines page in the frontend (API: `engine.available`, `engine.install`, `engine.update`, `engine.remove`). Without Nix the owner installs harnesses by hand and dune only detects them. The Docker image allows unfree packages (several harnesses, such as Claude Code, are unfree in nixpkgs).
- **Lean agents**: agents get only dune's MCP plus the project (moe ADR 0037), not the owner's global MCPs, unless the project enables more.

## 9. The roster and its teams

- Each project has a **roster** of agents, created from a **default set** and then customized. Each agent has: name, role, team, picture (uploaded by the owner, per project), engine profile, instructions, skills, and memory.
- **Agents are grouped into teams** by discipline. Each team has a **lead** (one of its members) who triages what is sent to the team and assigns it.
- **Default teams and roles** (sizes are defaults, configurable per project):

| Team | Members (default) | What it does |
|---|---|---|
| **Leadership** | Orchestrator (Pearl, name configurable), CEO | Pearl is the owner's main contact, runs the workflow, continuous session. The CEO is a non-technical owner who wants a plain explanation of the feature and its value before anything else. |
| **Architecture** | CTO (lead), 1 architect, plan reviewer | Engineers the solution without writing code: feasibility, cost, infrastructure, failure modes, ADRs, plan review. |
| **Development** | 4 developers | Implement work items in parallel, TDD. |
| **Design** | 1 designer (more for UI-heavy projects) | Works in the design tool (§19) and the design system. |
| **Quality** | tester (lead), code reviewer, improver | Tests everything, reviews code, attaches improvement notes before each owner approval. |
| **Security** | 4 pentesters (projects that need them) | Pentest every feature (§15). |
| **Reverse Engineering** | 1 reverse engineer (projects that need it) | Decompiles and maps targets with codegraph (§16). |

  Projects add custom teams and specialists (e.g. a tools builder).
- **Team mentions**: a team can be mentioned like an agent (a chip with the team's icon and name). The message goes to the team lead, who answers or assigns; with an `all` flag it reaches every member.
- **Work items can be assigned to a team** (§22.1); the lead or any idle member of that team claims it.
- **Names**: by default each new agent gets a random Greek name (e.g. Ajax, Castor, Leander, Nikias), unique within the project; the owner can rename any agent. Pearl is the default orchestrator name.
- **Projectless quick agents**: simple agents for small tasks (document conversion, quick questions) with no repo, no roster, no gates.

### 9.1 Agent types, agents and teams as files

Three concepts, all stored as versioned files so the owner, Pearl and the UI all edit the same thing.

**Agent type (template)**: a reusable definition of a kind of agent, in `.dune/agent-types/<type>.md`. Markdown with frontmatter; the body is the instructions, the frontmatter the capabilities:

```markdown
---
type: reverse-engineer
team: reverse-engineering        # default team for agents of this type
description: Decompiles and maps binaries and obfuscated apps.
engine: claude-opus              # default engine profile; an agent can override it
skills: [re-android, codegraph-re]
tools: [codegraph, recall, search, run_task, channel]   # dune MCP tools it may use
writes_code: false
machines: tasks                  # highest machine access level it can ever get
session: fresh                   # or continuous (like Pearl)
---
You map unknown code. Start from entry points, rename symbols in the
codegraph as you learn them, and record findings in the logbook.
```

- Capabilities map onto the MCP role check: a type without `run_task` never gets it.
- dune ships a global library of default types on the server (orchestrator, CEO, CTO, architect, plan reviewer, developer, designer, tester, code reviewer, improver, pentester, reverse engineer). A project type with the same name overrides the global one. "Promote to global" turns a project type into a library type.

**Agent (instance)**: one roster member: a type plus a name (random Greek by default), a picture (uploaded, stored server-side), an optional engine override, and its own memory. Four developers are four agents of type `developer`, each learning separately. Changing a type updates its agents at their next task.

**Team**: one folder per team, `.dune/teams/<short-name>/TEAM.md`, with frontmatter and a description of the team and its objective:

```markdown
---
name: Design
icon: colors-swatch          # pixelarticons name
lead: Damon
members:
  - name: Damon
    type: designer
  - name: Kleon
    type: designer
---
# Objective

Own the look and feel of club-device: the design system in docs/design/,
every screen in the design tool, and visual review of UI changes.
...
```

- The body is injected into every member's prompt (the team's objective and ways of working) and is what Pearl reads to route work and mentions to the right team.
- `.dune/teams.toml` is the index of the teams the project uses (order in the UI, enabled or not):

```toml
[[team]]
path = "leadership"

[[team]]
path = "design"

[[team]]
path = "reverse-engineering"
enabled = false
```

- dune ships default team templates (the table above) that a new project copies into `.dune/teams/`.

**Creating them**: by asking Pearl ("create a design team with 2 designers who know our Svelte components": Pearl writes the files and shows them as a change to approve), through a form in project settings, or by editing the files. All three produce the same files.

**Safety**:
- Creating or changing an agent type or a team **proposed by an agent needs the owner's approval** (types define permissions; an agent must not grant itself more).
- **A type never exceeds the project**: if the project allows only `tasks` on a machine, a type asking for `shell` gets `tasks`. Locked global rules apply to every type.
- dune validates the files (unknown tools, unknown types, a lead who is not a member, duplicate names) and refuses invalid changes at the integration point.

## 10. Workflow (mode C)

1. The owner gives a task to Pearl (direct chat, or a mention in the channel).
2. Pearl opens a **thread** for the feature in the project's `#agents` channel and calls the relevant agents.
3. **Discussion before anything**: the CEO explains the value in plain words, the CTO flags risks and cost, specialists investigate. Bounded rounds (each speaks, one reply round; moe ADR 0029's council pattern), then Pearl writes the spec/plan.
4. The plan reviewer reviews; the improver attaches notes.
5. **Owner approval #1 (plan)**, inside the thread/document.
6. Pearl breaks the approved plan into **work items** with dependencies (§22.1). Developers pick up ready items in parallel, each in its own git worktree; TDD throughout (§14); the tester covers everything; tasks run on the project's machines (§13).
7. Gates: tests, mutation score, fuzzing, doc staleness, logbook/state-machine rules, language rule; code review; **pentest** (§15); improver.
8. **Owner approval #2 (merge)**, inside the thread.
9. Merge through dune (the only path to the main branch, §11.3); logbook entry sealed.

- **Steering at any time**: any owner message to any agent is delivered mid-turn. When the owner changes something, Pearl replans and shows what is affected.
- **Irreversible actions** always come back to the owner (§5).

## 11. Project knowledge

### 11.1 Layout in each project repo

```
docs/
  adr/                 architecture decision records
  specs/               designs from brainstorms
  plans/               implementation plans from specs
  logbook/             Bitácora entries, append-only (YYYY-MM-DD-<slug>.md)
  state-machines/      one per feature/area, plus change records
  dependencies/        one sheet per library
  design/              design system tokens, components, design files
.dune/
  rules.md             project rules (layer 2 of §12)
  agent-types/         project agent types (<type>.md)
  teams/               one folder per team (<short-name>/TEAM.md)
  teams.toml           index of the teams in use
  tasks.toml           declared heavy tasks (moe ADR 0116 style)
  skills/              project skills
  views/               agent-made views
  names.map            codegraph rename map (reverse engineering)
```

### 11.2 Linking

Documents link to each other: brainstorm → spec → plan → tasks → commits/changes → ADRs → logbook. Docs point to **code symbols** (e.g. `Foo::print_stuff`), not line numbers, using dune directives (§11.9). From any point an agent or the owner can follow back to the origin.

### 11.3 Logbook (Bitácora)

The long record of each change or incident: what someone reads months later to understand what happened, why, how it was decided and what was learned.

- **Fixed format**: Context; Timeline; Evidence (numbers, logs, metrics, no secrets); Discarded hypotheses; Decision (and who approved); Lessons; Links.
- **Append-only by entries**: during the work the agent appends entries at natural stopping points and never rewrites earlier ones. When the change ends, dune **seals** the record. A later correction is a new record that links to the old one.
- **Search before create**: before a new record is opened, dune shows similar records to avoid duplicates. When a symptom returns, agents search the logbook first.
- **Evidence comes from the environment history** (§11.4), not from the agent's memory.
- **Enforcement**: agent tools refuse edits to existing records, and a pre-commit hook warns early, but these are only a first barrier (an agent with a shell can bypass hooks with `--no-verify` or by editing `.git/hooks`). The real enforcement is at the **integration point**: dune is the only path to the main branch, and it refuses any diff that modifies or deletes an existing logbook entry or a sealed record.

### 11.4 Environment history

A server-side, append-only log, read-only to agents, written by dune itself from what actually happened: commands run on each machine, deploys, builds, failures, abandoned attempts, with the why when known. It covers machines and things outside the repo.

### 11.5 State machines

- Every state machine of a feature is documented in `docs/state-machines/<feature>.md` as a table: states, events, transitions, guards, side effects, and the behavior of every invalid transition. A diagram is generated from the table.
- The tester generates a test for every transition, valid and invalid, from the table.
- **Changes to an existing state machine** require a change record: the table before and after (added/removed/changed states and transitions), why, what happens to things already in an old state (stored data, open sessions), which tests changed. It links to the logbook entry. dune detects a diff that touches a documented state machine and blocks the merge without the record.

### 11.6 Dependency sheets

`docs/dependencies/<lib>.md` per library: side effects, threading, error behavior, internals that matter, the version they describe. When the lockfile changes the version, dune marks the sheet stale and it must be re-verified.

### 11.7 Staleness

Because docs link to symbols, dune knows exactly which docs a code change affects (via codegraph). A change to a symbol without updating the docs that point to it blocks the merge.

### 11.8 ADRs

Agents (mainly Pearl and the CTO) write an ADR before structural changes; workers read ADRs so they do not redo or break a decision. ADRs are amended or superseded, never deleted. Numbers are reserved centrally to avoid collisions across parallel branches (moe ADR 0071).

### 11.9 dune directives (custom markdown references)

Docs, logbook entries, work items, channel messages and published documents reference things with a custom inline syntax, so the frontend can render them as rich elements with actions and agents can resolve them precisely:

```
{!@code-reference(symbol: "Foo::print_struct", file_name: "foo.rs")!}
```

- **Grammar**: `{!@<directive>(<key>: <value>, ...)!}`. Keys are `snake_case`; values are double-quoted strings (with `\"` and `\\` escapes), numbers or booleans. In markdown, directives are recognized only in prose, never inside code spans or fenced code blocks (so docs can show the syntax). `\{!` escapes a literal `{!`. An unknown directive or a malformed one is rendered as plain text and reported by the linter.
- **Directives in code comments**: directives are also recognized inside source code comments, in any language the codegraph parses (found through tree-sitter comment nodes, never in string literals). Example:

  ```rust
  // SAFETY: the pointer comes from a C function and must be dereferenced here.
  // {!@adr(number: 12)!}
  unsafe {
      // ...
  }
  ```

  Comment directives are validated, kept up to date by `rename_symbol`/`refs_update`, and drive staleness exactly like the ones in docs, and the frontend's code view renders them as chips. They also make some rules mechanical: in dune's own repo, every `unsafe` block must carry a `SAFETY:` comment with an `adr` directive that resolves to an accepted ADR allowing it (§12.1).
- **Directives (first set)**:
  - `code-reference(symbol, file_name?, kind?)`: a code symbol. `symbol` is the identity; `file_name` is only a hint (a basename or path glob) that narrows the search (`rg print_struct --glob foo.rs`, or a codegraph lookup scoped to that file), never a location to trust.
  - `work-item(id)`, `adr(number)`, `logbook(slug)`, `spec(slug)`, `plan(slug)`, `doc(path)`, `state-machine(name, transition?)`, `commit(sha)`, `agent(name)`, `team(name)`, `machine(name)`, `view(name)`.
- **Resolution**: dune resolves `code-reference` through the codegraph (exact symbol first, the `file_name` hint to narrow, text search as fallback) and returns the current file and line, marked exact or probable. Agents get an MCP tool `resolve_ref` that takes a directive and returns the target, so they never guess paths.
- **Frontend rendering**: each directive becomes a chip with its icon. `code-reference` shows a hover preview of the source, and actions: open in the code view, who calls it, open in the codegraph, copy. Others open the work item, ADR, agent profile, machine, and so on. Mentions in the channel (§20) are the `agent`/`team` directives.
- **Integrity**: the linter checks at merge that every directive in the repo resolves. A `code-reference` whose symbol no longer exists blocks the merge, and these references are what drives doc staleness (§11.7): when a referenced symbol changes, the docs that reference it are marked stale.
- **Validation and propagation are built in**:
  - `dune refs check` (CLI, gate) and the MCP tool `refs_check {paths?}` validate every directive: it parses, its target exists, and for `code-reference` the symbol resolves. It runs at merge over the whole repo and **incrementally while agents work**: dune watches each worktree, re-validates the directives affected by every change (via the codegraph's reverse index from symbol to the docs that reference it), and tells the agent at its next pause which references broke and why.
  - **Signature tracking**: dune keeps, server-side, for each `code-reference` the signature hash of its symbol at the commit where the reference was last verified. When a change alters a referenced symbol's signature, every doc that references it is marked stale with the reason "signature changed", and the agent that made the change gets the list of docs to review.
  - **Mechanical updates are automatic**: renaming or moving a symbol through the MCP tool `rename_symbol` (backed by the codegraph/LSP) rewrites the code and every directive that references the symbol in one change. `refs_update {from, to}` does the same for a rename done by hand. Prose that describes the old behavior or signature cannot be rewritten mechanically; that is what the stale list is for, and the staleness gate (§11.7) blocks the merge until each listed doc is updated or confirmed.
  - **Sealed logbook records are never rewritten**: when a record is sealed, dune pins each `code-reference` in it to the sealing commit (it writes an `at: "<sha>"` argument as part of the seal, the last write the record ever gets). Pinned references resolve against that commit, are not validated against the current code, and render as "as of <sha>".
- **One parser, two implementations**: a Rust parser in `dune-core` (server, linter, agents' tools) and a TypeScript parser in the frontend, both checked against the same set of fixtures so they never disagree.
- Plain markdown viewers show the raw `{!@...!}` text; the owner accepts this (there is no global standard for such references).

## 12. Rules

- **Three layers**: global (owner's, all projects), project (`.dune/rules.md`, versioned), role (per agent type). The most specific wins, except **locked** global rules, which no project can override. "English only" is locked.
- **Each rule says how it is verified**: machine-checkable rules block the merge (file/folder/route names, language of comments/docs/commit messages via language detection, etc.); judgment rules become items on the reviewer's checklist.
- Rules are injected into every agent's prompt at start; a rule change notifies running agents.

### 12.1 Code quality baseline

The owner's reference for code quality is his repository `D4yvid/imobiliaria-sw` (private; TypeScript, Cloudflare full stack). Its rules are the baseline for every dune-managed project and for dune itself, translated per language. What it contains and what dune takes from it:

| In the reference repo | In dune |
|---|---|
| Root `AGENTS.md`/`CLAUDE.md` plus one per package (`apps/api`, `apps/web`, `packages/ui`) | Rules can also be **per directory** (a 4th layer under project rules); dune writes both `AGENTS.md` and `CLAUDE.md` (and the equivalent for other engines) from one source. |
| Language standard; Simplified Technical English (ASD-STE100) for docs and agent instructions | Locked English rule (§5) plus STE100 for technical docs and agent instructions. |
| Conventional Commits; GitFlow; never merge without the owner; wait for CI and review | Conventional Commits mandatory; merges only through dune with owner approval (§10). The branching model is a project setting (GitFlow by default for projects that deploy). |
| "Ponytail" engineering philosophy: smallest complete solution, no speculative abstractions, never cut trust-boundary validation/security/data-loss handling, files ≤ 300 lines, cognitive complexity ≤ 15, no type escape hatches (`as any`, `as never`, `as unknown as`) | Built-in, mechanically enforced (below) and delivered as the built-in Ponytail skill (§24.1). |
| One verification command (`codequality:review`: format, lint, format check, architecture boundaries, types) plus tests; `verify` adds duplication (jscpd) and dead code (knip) | Every project declares one `verify` task in `.dune/tasks.toml`; it is the gate. dune's defaults per language include all of these categories. |
| Formatter with specific rules (Biome: 2 spaces, width 100, single quotes, semicolons, trailing commas) plus ESLint stylistic `padding-line-between-statements` (blank line before `return`/`if`, after `if` blocks and multiline declarations) | Strict formatter config per language; the blank-line rules are part of the readability baseline. |
| Architecture boundaries (dependency-cruiser: routes never touch repositories/DB; slices call other slices only through services) | Architecture rules per project, checked mechanically (dependency-cruiser for TS; crate boundaries and a dependency check for Rust). |
| Layering: Route → Service → Repository with explicit DIO/DTO/Entity types; validate at the entrypoint | Taken as the default architecture guidance for web backends in project templates (not forced on every kind of project). |
| CodeGraph first, LSP first | Matches §16: agents query the codegraph before grepping. |
| `skills-lock.json`: skills pinned by source, commit and content hash | dune's skill install (§24) records the same: source, commit, path, hash. |

**dune's own repo (Rust + SvelteKit)** applies this baseline: `web/` copies the reference repo's Biome/ESLint/knip/jscpd configuration; the Rust crates use a strict `rustfmt.toml`, Clippy with `cognitive_complexity` ≤ 15 and denials for `unwrap`/`expect` outside tests and unchecked `as` casts (the Rust equivalent of type escape hatches), `unsafe` forbidden unless an ADR allows it (checked mechanically: a `SAFETY:` comment with an `adr` directive, §11.9), a file-length check (≤ 300 lines), jscpd for duplication, `cargo machete` for unused dependencies, and crate dependency rules (e.g. `dune-core` and `dune-proto` have no I/O dependencies).

The reference repo's committed files contain no agent-blocking hooks; the owner mentioned hooks that stop agents from doing certain things, which are probably in an uncommitted local config. dune's equivalent is the guard (Part II §7.3) plus the rule checks above.

## 13. Machines

- **Registry**: machines are registered by the owner only (name, SSH address, kind), through a screen no agent tool can write (moe ADR 0124/0125). `~/.ssh/config` is never used as the list (it names production servers).
- **Two kinds of machines** (decided by the owner):
  - **Node machines** run real tasks. They have the `dune node` binary, which the daemon installs and upgrades over ssh, checking its hash (moe's `devbox add` flow). `dune node` hosts the remote PTYs (so a run survives a dropped ssh connection), runs `run_task` (code sent as a parentless commit over git+ssh, moe ADR 0124), keeps its own process registry, and answers the machine API live: version, OS, arch, toolchains, uptime, CPU, memory, disk, load, GPU if any. Examples: the build-box, the Mac (needs an aarch64 macOS build of `dune node`).
  - **SSH targets** have nothing installed. dune runs plain ssh commands on them (`remote_exec`, deploy commands) in a PTY through `ssh -tt`; their info and stats come from one-shot ssh commands (`/proc` on Linux, `vm_stat`/`sysctl` on macOS), coarser, sampled only while watched, and they have no dune version. Example: production.
- **Machine API** (same interface for both kinds; fields an SSH target cannot provide are absent): `machine.info` (kind, version, OS, arch, toolchains, uptime, reachability), `machine.usage` (live CPU, memory, disk, load, GPU; subscribe/unsubscribe like §3.1 of Part II), `machine.processes` (node machines only).
- **Per-project allow list**: each project lists the machines its agents may use (e.g. `club-device` may use `build-box`; every project has the devbox by default).
- **Access levels per machine per project**: `tasks` (only declared tasks), `shell` (free shell), `ask` (owner approves each use). Production starts at `ask`.
- **Agents run on the devbox**; other machines are execution targets.
- **The devbox is a machine too**: a built-in node machine (default name `devbox`, renamable, cannot be removed) that represents the server dune runs on. The daemon acts as its node in-process (no ssh, no separate install). Work on the devbox goes through the same tools as any machine: `run_task` and `remote_exec` run there in a PTY with a searchable journal (§13.1), appear in the machine API and the environment history, and follow the same per-project access levels. Commands run as the agent Unix user (Part II §7), in the session's worktree. Every project gets the devbox in its allow list by default (`tasks` and `shell`), so a project with no other machines does all its work there.
- **Heavy commands go through `run_task`** (moe ADR 0116): declared tasks, a queue per kind, a detached runner, logs and first errors returned to the agent; the agent ends its turn and hears back. Code is sent as a parentless commit over git+ssh (moe ADR 0124). The project's chosen machine also runs its gates (moe ADR 0134).
- **Deploys and migrations always need owner confirmation.**
- The iOS simulator only runs on macOS: the owner's Mac is a registered machine and streams back (§18).

- **Scoped tools, Nix optional**: agents never install tools system-wide. The guard refuses system-wide installs (`apt`, `dnf`, `pacman`, `brew install`, `npm -g`, global `pip`, `cargo install` without a root) on every machine and explains the scoped alternative.
  - **Machines with Nix** (detected per machine and shown in `machine.info`): agents get tools through Nix scoped to the command or session (`nix shell nixpkgs#<pkg>`, `nix-shell -p <pkg>`, or the project's `flake.nix`/`shell.nix` dev shell), and tasks run inside the project's dev shell when it has one. Recommended, and the owner's own setup.
  - **Machines without Nix**: tools go into a per-project tool directory managed by dune (`~/.cache/dune/tools/<project>/` on that machine, added to the PATH of that project's sessions and tasks): language-local installs (`npm` without `-g`, `cargo install --root`, Python virtualenvs/`uv`, `go install` with `GOBIN`) and prebuilt static binaries. Removing the directory removes everything.
  - Anything that needs root or a system package (a kernel module, a system library) is never done by an agent: it becomes a request to the owner in the inbox.
  - Nix is not required anywhere; a project can declare that it needs Nix, and then only machines with Nix are offered for it.

### 13.1 Task terminals

Every task run (local or remote, `run_task` and `remote_exec`) runs in a **real terminal (PTY)**, so programs behave as they do for a person (colors, progress bars, prompts) and anyone can watch the exact output live.

- **Local runs** get a PTY from the task runner; runs on **node machines** get one from `dune node`; commands on **SSH targets** get one through `ssh -tt`. The PTY has a fixed size chosen at start (default 160×48); viewers render it at that size (scroll/zoom) instead of resizing it under the program.
- **Journal**: the raw byte stream is stored with timestamps (replayable from any point, like moe ADR 0081's raw PTY stream), plus an ANSI-stripped, line-indexed text copy for search. Retention follows the task log rotation (moe ADR 0116: 50 runs or 7 days per project, configurable).
- **Frontend**: a terminal widget based on **xterm.js** shows any task live or replayed; it is a standard widget agents can put in views (§18), next to the stream widget.
- **Agents search the task instead of piping through `less`/`grep`**: MCP tools
  - `task_output {id, head?, tail?, range?, grep?, regex?, ignore_case?, context?, max_lines?}`: reads or searches the stripped text by lines: the first N lines (`head`), the last N (`tail`), a line range, or matching lines with context lines; results are capped (`max_lines`, default 200) and say how many lines were left out;
  - `task_stat {id}`: the size of the output without reading it: line count, byte count, state (running, exit status), start/end time, duration, PTY size, and whether the output was truncated by retention;
  - `task_wait {id, pattern?, timeout}`: blocks until the task ends or a pattern appears (e.g. "Listening on"), so agents get real-time feedback without polling;
  - `task_input {id, data}`: types into the PTY, only for tasks declared `interactive` in the project's task policy (server-side, like the deploy classification).
- **The owner can attach** to any running task's terminal from the frontend: read-only by default, take control explicitly (logged to the environment history).

## 14. Quality

- **Full TDD**: every function, every interaction between functions, invalid parameters, invalid returns.
- **Property-based testing and fuzzing** generate the combinations no one thought to write.
- **Mutation testing is a merge gate**: the mutation score answers "are we sure?" with a number.
- **Impact-based selection while working**: codegraph's `impact` picks the tests a diff can break; the full suite runs at merge (moe ADR 0105).
- State-machine tests generated from the tables (§11.5).

## 15. Security (pentest)

- Pentesters (default 4) test every feature before the merge approval: the diff plus everything codegraph's `impact` reports as affected.
- Methods: static analysis, dependency audit, fuzzing (shared with §14), attacks against a running instance in an isolated environment.
- **Targets are restricted to the project's registered machines/environments**; never anything else, production only with owner approval.
- Each finding is a work item of kind `finding` (§22.1) with a severity; an open high or critical finding blocks the merge.

## 16. Codegraph

The question it must answer is about an exact symbol ("who calls `Foo::print_stuff`"), not a text match.

- **Three tiers, one query**:
  - **Precise (SCIP)**: compiler-level indexers (rust-analyzer, scip-typescript, scip-java for Java/Kotlin, scip-python, scip-clang) run in the background per commit; exact symbol ids.
  - **Fast (tree-sitter)**: incremental parse of files just changed; scope resolution (`self.` inside `Foo` is `Foo`); "probable" when the type is not obvious.
  - **LSP**: live, for code being edited, when the other tiers are not enough.
  - Every result is marked **exact** or **probable**.
- **Tools**: `explore` (the main one: a symbol with what it calls, who calls it and their source, in one answer, in the style of colbymchenry/codegraph), `who_calls`, `references`, `definition`, `implementations`, `call_graph(depth)`, `impact(diff)`.
- **Reverse engineering**: indexes decompiled output (jadx; smali if useful). Grep is useless on ProGuard output (everything is `a`, `b`, `c`); the graph follows structure. A **rename map** (`.dune/names.map`, versioned) records discoveries (`a.b.c` → `LoginManager`) and every query and view shows the real names.
- Feeds test selection (§14), doc staleness (§11.7) and code review (the reviewer sees the affected graph).

## 17. Document ingest

The owner drops anything into the frontend; dune delivers it in a form the agent understands, based on the agent's `promptCapabilities`:

- **Image**: passed through if the agent supports images; otherwise OCR or a vision model describes it.
- **Video**: one frame per scene change (not every frame) plus a timestamped audio transcript; the agent can ask for a specific segment.
- **Audio**: transcript.
- **PDF / Office**: text and structure as markdown, pages with figures also as images.
- **Archives, binaries and any other file** are **not** processed by dune: they arrive as **file attachments** the agent pokes around itself. Dropping a `.zip` lets the agent decide whether and what to unpack; dropping a `.exe` and asking "reverse engineer it" hands the reverse engineer the file as is.
  - An attachment is stored once (by content hash) and placed read-only in an `attachments/` folder of the session's working directory, readable by the agent user, with metadata the agent sees in the prompt: name, size, detected type (magic bytes, not the extension), hash.
  - dune never executes attachments and never sets the executable bit. Running an untrusted binary is the agent's decision and only on an isolated environment the project allows (§15's rule for targets).
- The original is always kept; conversions are cached by content hash; the agent gets the converted form with an id and can recall the original or a specific page/frame.

## 18. Views, publishing, streams

### 18.1 Views

- Agents create per-project views with their own JS and live widgets (e.g. the `club-device` framebuffer while tests run; the Android emulator or iOS simulator).
- **Security**: agent-written JS in the owner's browser is the most dangerous surface. Each view runs in a **sandboxed iframe on a separate origin**, declares the capabilities it needs ("stream of device X", "test events of project Y"), and dune's bridge delivers only those.
- Views live in the project repo (`.dune/views/`), versioned. The owner can ask for one; Pearl can create one when useful.

### 18.2 Stream widget

A standard widget any view uses: compressed video (H.264, hardware-decoded in the browser via WebCodecs), touches and keys sent back on the same channel (scrcpy-style). It lowers frame rate and resolution by itself on weak devices.

### 18.3 Published documents

- Like Claude artifacts: an agent publishes a document and posts a link ("here is the summary you asked for").
- A published document **is a read-only view** (same engine, same sandbox): markdown, diagrams, tables, charts, optional interactive widgets.
- Fixed link, versioned; compare versions.
- Selecting a passage and commenting sends steering to the author agent, pointing at the passage.
- Linked to its task/thread/agent; included in recall.
- Specs and plans are published documents too; the owner's approvals happen there or in the thread. Specs, plans, ADRs live in the repo; ad-hoc summaries/reviews live on the server.
- Cached for offline reading in the PWA; export to markdown/PDF.

## 19. Design tool

- dune's own minimal canvas (Figma-like), **agents-only editing**; the owner views, navigates and follows live.
- Designs are files in the repo (`docs/design/`), made of frames that use the project's design tokens and components; versioned and reviewed like code.
- Agents edit through tools ("create frame", "swap component", "adjust spacing"); the canvas updates live.
- The owner cannot edit but can point: clicking an element and writing a comment becomes steering with the element identified.
- Canvas components are the real Svelte components: what is approved in design is what ships.

## 20. Frontend (separate track)

The frontend is built separately from the backend; the owner iterates on components while the backend is built. The contract between them is the API (§21).

- **SvelteKit PWA**, the primary target; usable on any device.
- **Real-time everywhere**: every agent action, message, tool call, machine stat and doc change updates live.
- **Target design: mockup v9** (`docs/design/reference/main-screen-v9.html`). The owner calls it the ideal: the default frontend should look and behave like it. It is the target, not a loose inspiration; the owner will keep adding ideas on top during the frontend track. Its style: Gruvbox Material Dark palette from the owner's eww config (`bg_dim #1b1b1b`, `bg0 #282828`, `bg1 #32302f`, `bg3 #45403d`, `bg_purple #443840`, `fg #ddc7a1`, `fg_bright #fbf1c7`, `red #ea6962`, `yellow #d8a657`, `green #a9b665`, `blue #7daea3`, `purple #d3869b`, `grey #928374`, `grey_dim #7c6f64`), square corners everywhere, Scientifica font, purple focus, 2px left-border accents, **pixelarticons** (MIT) as the single icon set (also for agent-made views).
- **Default layout** (desktop): Discord-style server rail (one square icon per project, red count for things needing the owner, yellow dot for agents working, Home, quick agents, new project); left sidebar (project name, **Inbox tab**, channels and task threads, views, docs, project tools); center channel; right column with **Team** on top and **Machines** below. No top bar.
- **Inbox**: a tab. Closed: single-line clickable notifications under it. Open: pending items in the main area, each with a one-line summary of what the agent wants and why, and a link to the conversation. **No approve/deny buttons in the inbox** (§5).
- **Channel**: Discord-style messages (picture, name, time); "seen by" line; tool calls as bordered lines (green done, yellow running); approval cards inline in the conversation.
- **Mentions** are square chips with the agent's small picture and name (no `@Name` text).
- **Team list**: grouped by team (collapsible team headers with the lead first); each agent shows picture with status square, name, and below it the current activity and, if any, the machine in use (server icon + name).
- **Machines list**: only machines in use; name, colored stats under it (CPU blue, memory purple, disk green, each with its icon and %), pictures of the agents using it on the right; one dim line for idle machines.
- **Hover card** on any agent picture: picture, name, role, engine/model, current activity, machine, memory size.
- **Fixed layout** (decided 2026-12-24, replacing "customizable by agents"): the frontend is v9 as designed, built by hand component by component; agents do not change the layout, so there is no safe mode and no per-device layouts chosen by agents. The layout still adapts to the device (desktop panes, mobile stacked views with back gestures). Agent-made views (§18.1) stay inside their own panes.
- **Performance**: optimized for every device, down to browser-profiling-driven micro-optimizations; must degrade gracefully on low frame rates and low color depth.
- The Kindle gets a separate X11 app later (out of scope).

## 21. API

- HTTPS + one WebSocket per client. **JSON messages**; **binary frames for streams** (video, terminal, file chunks). (moe uses MessagePack; in the browser `JSON.parse` is native and faster than JS MessagePack decoding, which matters on weak devices.)
- **TypeScript types generated from the Rust types** so the two tracks never diverge.
- Envelope with a per-run sequence number; clients resume from a sequence, or get a resync and refetch snapshots (moe ADR 0063 items 4–5).
- **Additive versioning**: unknown fields ignored, unknown event types tolerated, a protocol version range negotiated at hello.
- Every command has a typed reply (moe ADR 0058).

## 22. Agent communication

- Each project has an `#agents` channel; each task opens a thread. Agents mention each other, message, coordinate there. The owner watches live and can post or mention any agent (counts as steering).
- **Delivery levels**: **urgent** (steered into the running turn now), **normal** (at the next natural pause, between tool calls), **info** (batched at the end of the turn). The channel shows "delivered now" or "queued until end of turn" for agents that cannot steer.
- **Seen receipts are automatic**: dune marks "seen by X" when the message actually enters X's context. Agents reply only when they have something to say (an LLM "ack" would cost a turn per message per agent).
- **Loop guard**: bounded hand-offs, no repeated asks (moe ADR 0083 `LoopGuard`).

### 22.1 Work items

The backlog of the project: every unit of work is a work item, so a big feature becomes many small items that agents implement in parallel, and the owner sees the backlog move.

- **Sources**: each task of an approved plan; pentest findings; code review notes, improver notes and gate failures that are not fixed on the spot; anything the owner or an agent adds. Pearl triages new items (priority, dependencies, duplicates).
- **Fields**: title, description, kind (`feature`, `task`, `bug`, `finding`, `chore`), state (`backlog` → `ready` → `in_progress` → `review` → `done`, plus `blocked`), priority, severity (findings), creator, assignee agent, dependencies on other items, parent feature thread, and links to plan, branch/worktree, commits and logbook entry.
- **Parallelism from the dependency graph**: an item is `ready` when its dependencies are done; an idle developer claims a ready item. A claim is a lease renewed while the agent is active, with fencing epochs, so a crashed agent does not hold an item forever (moe ADR 0006).
- **Each work item has its own thread.** Participants: the creator; agents the creator or any participant adds to discuss; agents who are mentioned in the thread (a mention adds them as participants). The owner can read and post in any thread. Messages in an item thread are delivered only to its participants (with the delivery levels of §22), so focused discussions do not interrupt the whole team. The feature thread keeps the big discussion; item threads hold the focused ones and link back to it.
- **Approvals do not change**: the owner approves the plan (which shows the work item breakdown) and the merge, not individual items.
- **Storage**: server-side in SQLite (they change state constantly), linked to the plan file in the repo. Done items stay as history and are searchable through recall.
- **Frontend**: a "Work Items" view per project (list, filters by state, kind, assignee; live as items move) and counts on feature threads.

## 23. Memory, recall and search

- **Pearl** runs in a continuous session and compacts like Claude does: when idle or past a context threshold. The compactor gets a must-keep list (the owner's original instructions, open tasks, decisions, pinned facts). Anything lost comes back through recall.
- **Other agents** start fresh per task, with their **own memory** file (lessons, project preferences, mistakes already made) that dune curates and caps (moe ADR 0046 personas).
- **Nothing is ever summarized away on the server**: transcripts, channel messages, tool outputs, logbook, specs, plans are all stored. Channel messages that refer to old things carry an id; `recall(id)` returns the full content (idea from nexo's RACE engine, https://github.com/Locotir/nexo).
- **Search**: text search (ripgrep) is the main tool and covers almost everything. **Semantic search is a last resort and returns only the files** where the content is, never the content; the agent opens files with normal tools. Its index can be simple and updated lazily in the background.
- **Pinned facts and conflicts**: what the owner states is pinned as a project fact; when an agent or document contradicts it, the agent sees a `[CONFLICT]` notice instead of silently picking one (from nexo).

## 24. Skills

- One canonical format: **`SKILL.md`** folders (Agent Skills format), optionally with scripts and references.
- **Scopes**: global (on the server) and project (`.dune/skills/`, versioned); project wins on name clash. Skills can be restricted to roles (the RE skill only for Tony, marketing for the CEO).
- **Delivery per engine**: native skill directories where the engine supports them; otherwise MCP tools `skill_list` (names + descriptions only) and `skill_load` (full content on demand).
- **Install from a GitHub repo** via the general agent: it reads the repo, shows what it found (skills, scripts, what each script does), installs only with owner approval, pinned to a commit; updates show the diff first.
- Agents can propose new skills or improvements; owner approval required.
- Installed skills are recorded in a lock file (source, commit, path, content hash), like the reference repo's `skills-lock.json`.

### 24.1 Built-in skills

- **Ponytail** (https://github.com/DietrichGebert/ponytail): "lazy senior dev" minimalism (YAGNI, standard library first, no abstractions nobody asked for), with lite/full/ultra levels. Built in and on by default for developer, tester and reviewer roles. Combined with TDD it keeps codebases small. dune ships the skill-only form (the plugin's lifecycle hooks need Node and Claude Code; dune enforces the measurable parts itself through §12.1). Expectation: the author reports ~54% less code; an independent JetBrains test of 80 paired tasks measured ~15% less code and ~10% lower cost, with gains only where agents over-build.

## 25. Projects

- dune can create new projects, which start with the §11.1 structure, a default team, rules and tasks.
- Existing repos can be imported.

## 25.1 Installation

- **For other people, the default way to install dune is a container**: an official Docker image built with Nix (so Nix and scoped tools work inside it out of the box), run with `docker compose up` (a `compose.yaml` in the repo) or a single `docker run`. Volumes keep the data directory (database, journals, attachments), the projects, the engine account logins, and dune's ssh key across upgrades. Inside the image the daemon runs as the dune user and agents as the separate agent user (Part II §7), so isolation works the same as on bare metal. The container itself is the built-in `devbox` machine.
- **Projects folder**: the host folder with the owner's projects is bind-mounted at `/work` (compose default `${DUNE_WORK_DIR:-$HOME/work}`); `DUNE_PROJECTS_ROOT=/work`. It is the only host folder dune and its agents can see: everything else in the container is the image plus dune's own volumes. `DUNE_UID`/`DUNE_GID` (default 1000) map the agent user to the host user, so files agents create in `/work` belong to the owner on the host.
- **Configuration through environment variables**: every `dune serve` option has a `DUNE_*` variable (`DUNE_LISTEN`, `DUNE_DATA_DIR`, `DUNE_FIXTURES`, `DUNE_ALLOWED_ORIGINS`, `DUNE_INSECURE_HTTP`, …); a command-line flag wins over its variable. `DUNE_SERVER_PASSWORD` or, preferred, `DUNE_SERVER_PASSWORD_FILE` (a Docker secret) sets the owner password at start when it differs from the stored one; the value is never logged. `dune owner set-password --stdin` is the alternative.
- **Native install** stays supported (the owner's own setup): the `dune` binary on Linux, with or without Nix.
- The image is built in CI for x86-64 and aarch64. It is part of the first plan, so the owner runs dune on his devbox with Docker from the start and every later plan is tested there.

## 25.2 Onboarding

A dune instance that is not set up yet opens an onboarding flow in the frontend instead of the main screen. Steps, each skippable and reachable again later from settings:

1. **Claim the instance.** If no owner password exists (none set by `DUNE_SERVER_PASSWORD[_FILE]` or `owner set-password`), the daemon prints a one-time setup code to its log at start. The first screen asks for that code, then for the owner password. Without the code nobody can claim an instance that is reachable before its owner (the Jupyter/Grafana pattern). The code is single-use and expires when the owner is set.
2. **Engines.** Pick the agent harnesses to use (Claude Code, Codex, Antigravity, Kimi, …). dune installs them in the agent user's Nix profile (§ engine installation from the UI) and shows progress live.
3. **Tools.** Pick the tools agents may use (GitHub CLI, GitLab CLI, cloud CLIs, …) from a catalog; installed the same way, into the agent user's profile. Projects can add more later.
4. **Engine logins.** Log in to each engine with the owner's subscription. dune runs the engine's own login command for the agent user in a PTY (the task-terminal machinery, §13.1). A **login adapter** per engine reads that session: it detects the login URL and any device code, shows them as a card with a "open link" button and, when the engine needs it, a field to paste back the code; the owner never has to touch a terminal. The raw terminal (xterm.js) is always one click away as the fallback, and it is the default for an engine without an adapter. Credentials stay in the engine's own config dir under the agent user's home (an engine account = a config dir, Part II §7).
5. **Done.** A short summary, then the main screen with a first project prompt.

API: `onboarding.state`, `onboarding.claim`, `engine.available|install|remove`, `tool.available|install|remove`, `engine.login.start|input|cancel` with live events for install progress and login state (`url_ready`, `code_needed`, `logged_in`, `failed`). Builds on plan 2 (engines, PTY) and plan 3 (task terminals); it gets its own plan after them.

## 26. Milestones

1. **Core**: daemon, holders, ACP client and adapters, store, API, auth, projects, sessions, machines and `run_task`, environment history, the dune MCP skeleton. (Part II.)
2. **Team and channel**: teams, roles, Pearl, channel/threads, work items with their threads, leases and dependencies, delivery levels, seen receipts, loop guard, approvals, inbox, workflow mode C, steering.
3. **Project memory**: docs layout, logbook guard at integration, state machines, dependency sheets, staleness, rules layers, recall/search, pinned facts, agent memory, skills.
4. **Quality gates**: TDD/property/fuzz/mutation gates, impact-based selection, codegraph (all tiers, RE support), pentest team and findings.
5. **Document ingest.**
6. **Views, publishing, streams** (sandbox, capability bridge, stream widget, simulator/emulator).
7. **Design tool.**

Frontend track runs in parallel from milestone 1, against the API.

## 26.1 Future work (not scheduled)

- **Distributed reverse engineering**: integrate RE tools (radare2 first; others such as Ghidra headless later) directly into dune, and split one analysis across several node machines at once. Example: analyze a large binary with radare2 on 8 machines, each taking a share of the functions/sections, with results merged into the project's codegraph and rename map (§16). Builds on node machines (§13), task terminals (§13.1) and the codegraph. Needs its own design when it is scheduled.

- **Agent containers**: each agent gets its own small sandbox machine (an Alpine-based container or micro-VM with Nix for reproducible toolchains) where it works without risking the host: a broken build, a runaway process or an untrusted binary stays inside. Fits the existing model: the container is a node machine (§13) per agent or per session, the agent Unix user (Part II §7) becomes the container boundary, and the project's Nix setup defines the tools. Also gives the isolated environment needed to run untrusted attachments (§17). Scoped Nix tools (§13) already work without containers; containers add process and filesystem isolation on top. Needs its own design when it is scheduled.

## 27. Left to the builder

Internal module boundaries beyond those named here, SQL schema details, crate names, choice of HTTP/WebSocket libraries, test frameworks per language, the exact semantic-search embedding approach, the exact mutation/fuzzing tools per language, and the wording of agent prompts.

---

# Part II: milestone 1, the core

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
docs/                      dune's own ADRs, specs, plans, logbook (same layout as §11.1 of Part I)
```

Copied moe code keeps attribution in file headers and a NOTICE entry, is translated to English where needed, and is renamed to dune.

## 3. Processes

- `dune serve`: the daemon. Owns the store, the event hub, the API listener, the MCP socket, the supervisor. Restartable at any time without stopping agents.
- `dune hold <session>`: detached (own process group), owns one agent process, journals ACP traffic with sequence numbers, replays from a sequence on attach over a Unix socket; idle TTL; resumes the ACP session on next use (moe ADR 0003, 0032, 0033).
- `dune acp claude|codex`: adapters, run by a holder as the agent command.
- `dune task-run`: detached runner for `run_task` (local or remote over ssh), queues via flock slots.
- `dune mcp`: stdio MCP server spawned per agent session, connecting back to the daemon over the Unix socket with a per-session token.

### 3.1 Process registry

- Every process the daemon starts is written to a `processes` table when it starts: pid, process start time (pid + start time identify it across pid reuse), role (`serve`, `hold`, `agent`, `acp-adapter`, `mcp`, `task-run`, `index`, `ingest`, `relay`), Unix user, parent, and links to session, agent, project and task run when they apply. Exit time and exit status are written when it ends. The table is append-only history plus a live view.
- **Process trees**: agent processes spawn their own children (shells, builds, test runners). The daemon discovers them by walking the process tree under each registered root (the agent user from Part II §7 makes this unambiguous: everything run as `dune-agent` belongs to some holder), and attributes their usage to the root's session/agent/project.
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
4. **Remote machines**: two kinds, node machines (with `dune node`) and SSH targets (plain ssh), as decided by the owner (Part I §13). M1 includes `dune node` for Linux (x86-64 and aarch64) and macOS (aarch64), its install/upgrade flow, and the machine API. The node protocol is versioned like the holder protocol (§7.9). dune uses its **own ssh key**; the owner adds its public key to each machine. The owner's ssh agent is never used.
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
