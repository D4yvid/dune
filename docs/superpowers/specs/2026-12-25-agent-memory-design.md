# Agent memory, the agent directory, shared work and the merged view

Status: design, 2026-12-25. Extends `docs/DESIGN.md` §9.1, §10, §11, §20 and §23. Where this document and DESIGN.md disagree, this document wins, and DESIGN.md is updated to match it.

## 1. Intent

dune's agents must learn the way a good colleague does. The owner's corrections and preferences, project decisions and the lessons of past work carry into the next session, so the owner never teaches the same thing twice. The owner must be able to see what each agent remembers and correct it.

The owner also wants to follow the agents' work live, in the views he already uses (the source code view first). He should see where each agent is without switching between worktrees.

## 2. Goals, non-goals, anti-goals

**Goals**
- dune owns the memory, not the engine.
  - It works the same for every engine: Claude, Codex, Antigravity, any ACP agent.
  - It follows the agent when the agent's engine profile changes. For example, Pearl moves from Antigravity on gemini-neon to Claude and keeps her memory.
- Two layers: a **project** layer shared by every agent of the project, and a **per-agent** layer.
- Each layer has a `MEMORY.index.md`. dune puts both indexes in the agent's context when the agent starts and after every compaction.
- Each agent has its own directory, `/agent`, holding its memory and its scratchpad.
- The live memory sits outside the repo, so every agent shares it at once. It is copied into the repo under `.dune/memory/` and reaches the main branch through the normal feature merge.
- The frontend gets a **Memory** page under Projects. It shows the project layer and each agent's layer, and the owner can edit them there.
- Agents that write code work in their own worktrees, and dune integrates their finished work continuously.
- A **merged view** shows the work of all worktrees as one tree, with each agent's position, its "cursor". It is live and read-only.

**Non-goals**
- Semantic or vector memory. Text search stays the main tool (DESIGN §23).
- Summarizing transcripts into memory automatically. Agents decide what to remember, and nothing on the server is summarized away (DESIGN §23).
- Editing through the merged view.

**Anti-goals** (the feature fails at these even when it technically works)
- An index that grows until it eats the context (the caps are in §3.7).
- Agents working from a stale copy of the memory, or several agents holding different versions of a fact.
- The owner teaching the same preference once per agent.
- Agents breaking each other's builds or test runs by sharing a working directory.

## 3. Memory and the agent directory

### 3.1 Agent identity

Each agent has an **AgentID** that is fixed when the agent is created and never changes. dune derives it from the agent's first name (`mark`, `pearl`) and makes it unique within the project. A rename changes only the display name, so the `Agent-used` trailer shows the current name and the fixed id (`Mark <dune:mark>`) and nothing needs a migration. *(my call)*

### 3.2 Where the memory lives

The live memory sits **outside the repo**, in dune's data directory on the server, one tree per project: *(my call: paths)*

```
~/.local/share/dune/memory/<project-id>/      a git repo of its own, owned by dune
  project/
    MEMORY.index.md
    <slug>.md            one memory per file
  agents/
    <agent-id>/
      memory/
        MEMORY.index.md
        <slug>.md
      scratchpad/        not tracked by git
```

- This tree is the **source of truth**. Every agent, in any worktree, reads and writes it immediately.
- Its own git repo records every change, and that history feeds the Memory page. dune is the only process that commits to it.
- **The repo copy.** When a feature merges (owner approval #2, DESIGN §10), dune copies the current project layer and every agent's `memory/` into `.dune/memory/` on the feature branch as one commit, `chore(memory): snapshot`. The copy then reaches the main branch through the normal PR, with the owner's approval. dune never commits straight to the main branch, which keeps repos that take changes only through PRs working.
- The repo copy can lag the live memory, but it is versioned with the project. When dune imports a project that has `.dune/memory/` and no live memory yet, it seeds the live memory from that copy.
- In a worktree, `.dune/memory/` is only that old copy, and nothing reads it. At integration dune refuses any agent change under `.dune/memory/` other than its own snapshot commit.
- Projectless quick agents use the same layout under `~/.local/share/dune/memory/home/`. They have no repo copy. *(my call)*

### 3.3 The agent directory (`/agent`)

Every agent session gets this inside its sandbox (core spec §7):

```
/agent/
  memory/            the agent's own layer, read-write
  project-memory/    the project layer, read-only
  scratchpad/        the agent's scratch space, read-write, kept between sessions
```

- `/agent` is the agent's directory in the live memory tree (§3.2), bound into the sandbox. Agents belong to a project, so Pearl in two projects has two separate `/agent` directories.
- Agents read memories with their engine's own file tools.
- **Scratchpad:** *(my call)*
  - It persists between the agent's sessions, and the agent cleans it up when it wants.
  - It is outside git and outside the repo copy.
  - It is capped at 1 GiB per agent. When it is full, the agent is told so and its writes fail until it frees space.
  - It replaces the per-session scratch directory that projectless sessions use today.

### 3.4 A memory file

The format follows the memory of the owner's own assistant, which he already works with. *(my call)*

```markdown
---
name: run-package-tests-only
description: the e2e suite takes 20 min; run the package's tests while iterating
type: lesson            # preference | decision | fact | lesson | reference
created: 2026-12-25
source: dune:mark       # ProjectID:AgentID, or owner
---
Run `cargo nextest run -p <crate>` while iterating; run the e2e suite once before review.
**Why:** the e2e suite takes 20 minutes and runs on the build-box.
**How to apply:** any change confined to one crate.
```

- `MEMORY.index.md` has one line per memory, `- [<name>](<slug>.md) — <description>`, and nothing else. dune generates it from the files. Nobody edits it, and dune rewrites it if anyone tries.
- A memory that comes from an owner correction or preference always goes to the project layer.

### 3.5 Writing

**The agent's own layer: written directly.** The agent edits `/agent/memory/` with its normal file tools, the same way the owner's assistant keeps its memory. dune watches the directory with inotify, debounced. On each change it:
1. checks the file's format and the caps (§3.7);
2. regenerates `MEMORY.index.md`;
3. commits the change to the memory repo, with the agent as author and the `Agent-used` trailer.

When a file is wrong (no frontmatter, a missing field, over a cap), dune still commits it so nothing is lost, leaves it out of the index, and sends the agent a notice to fix it. The caps are therefore enforced after the write, not before it.

**The project layer: written through a tool only.** `/agent/project-memory/` is read-only, because the layer is shared and holds memories that came from the owner. Changes go through the dune MCP tools:
- `memory_save {name, description, type, body}`;
- `memory_update {name, …}`;
- `memory_delete {name}`.

These tools have three rules:
- **Search before create.** `memory_save` first searches the project layer and the agent's own layer for similar names and descriptions. If it finds any, it returns them and asks the agent either to update one of them or to confirm that the memory is new. This is the logbook's rule (DESIGN §11.3) applied to memory. *(my call)*
- **Owner memories are protected.** Agents may update or delete project memories, except those whose `source` is `owner`. Only the owner changes those. *(my call)*
- **Writes are serialized.** dune runs one writer per project at a time, and each change is one commit.

**Search for both layers.** `memory_search {query, layer?}` runs ripgrep over both layers and returns the matches with file and line. Every agent gets the memory tools; the role check (DESIGN §9.1) does not gate them.

### 3.6 Into the agent's context

- **At session start**, dune adds both indexes to the harness instructions it already injects: the project index first, then the agent's own. This is the same channel as the `Agent-used` rule (core spec §6).
- **After every compaction**, dune injects both indexes again, so a compacted agent still knows what it knows.
  - The adapter detects the engine's compaction event: Claude's stream-json compact boundary and Codex's context-compaction notification. Both need checking against the real engines.
  - For an engine that reports no compaction, dune injects the indexes again at the next turn after the agent's context usage drops sharply. If the engine does not report usage either, dune does not re-inject for it. *(my call)*
- **When someone changes a project memory**, every running agent of the project gets a one-line notice with its name and description, at the "info" delivery level (DESIGN §22). It does not wait for the next compaction. *(my call)*
- Pearl runs continuously and compacts (DESIGN §23); the other agents start fresh per task. Both get the indexes the same way.

### 3.7 Caps

My calls, configurable per project:
- 150 lines per index;
- 4 KiB per memory file;
- 1 GiB per scratchpad.

At the project layer, `memory_save` refuses a write that would pass a cap and tells the agent to merge or prune related memories first. At the agent's own layer, the notice of §3.5 does the same after the write.

### 3.8 Engine-native memory is off

dune turns off Claude Code's auto memory, Codex's memories and Antigravity's equivalent in every session it starts, so there is one memory instead of two drifting apart. The adapter or the launcher sets the engine's flag or setting.

Project rules files (`AGENTS.md`, `CLAUDE.md`) are rules (DESIGN §12), not memory, and stay.

### 3.9 Memory page (frontend)

- **Place:** under Projects in the left sidebar, with the project tools.
- **Layout:**
  - the project layer is on top, with one tab per agent and removed agents listed last;
  - each memory shows its name, type, source and date;
  - a memory opens to its full text and its history, taken from the memory repo's `git log` for that file.
- **Owner edits:** the owner creates, edits and deletes memories in any layer, and each change is a commit with the owner as author.
- **API** (additive):
  - commands `memory.list {project, layer, agent?}`, `memory.get`, `memory.save`, `memory.delete`;
  - event `memory.changed {project, layer, agent?, name}`, so the page stays live while agents write.
- A removed agent keeps its directory, so its history stays readable. *(my call)*

### 3.10 When

Both layers, the agent directory and the Memory page ship in **milestone 2**, together with named agents. A per-agent memory needs a real agent identity, and shipping both together avoids migrating from engine-profile keys. The milestone 2 roster spec defines the agent identity, and the memory plan follows it.

Pinned facts and the `[CONFLICT]` notice stay in milestone 3, with recall and search. The format leaves room for them: a project memory of type `fact` can later carry `pinned: true`.

## 4. Shared work: a worktree per agent, integrated continuously

The owner asked whether agents could share one working directory, to build each piece together and let him watch. That conflicts with TDD (DESIGN §14):
- Every agent starts by writing a failing test, so in a shared directory one agent's red test breaks everyone's suite.
- Half-done edits break the build for the agents next to them.
- dune cannot really lock a file, because agents edit through their engine's own tools. It would only notice a collision after it happened.

Following the work live does not need a shared directory (§5). The model is:

- **A branch per feature.** Each feature (an approved plan) has a feature branch.
- **A worktree per writing agent.** Each agent that writes to the repo gets its own worktree while it works on a work item (DESIGN §22.1), on a branch made from the feature branch.
- **Read-only agents.** Agents that only read, such as a reviewer of the feature, get the feature branch, read-only. *(my call)*
- **Continuous integration.** When a work item is done and its gates are green, dune merges its branch into the feature branch. That is the integration point, and dune is the only one that merges. The merges are small and frequent.
- **Syncing.** After each merge, dune tells the other agents of the feature that the feature branch moved. Each syncs at its next natural pause through a dune tool that merges the feature branch into its worktree, and the syncing agent resolves any conflict in its own worktree.
- **To the main branch.** The feature branch reaches the main branch only through owner approval #2, unchanged (DESIGN §10). The memory snapshot (§3.2) is the last commit before that merge.
- **When.** This model is part of plan 3, whose "worktrees" item it defines (core spec: `session.start` mode `worktree`). The work-item pieces it needs (feature branches made from approved plans, "the agents of the feature") arrive in milestone 2. Until then, plan 3 builds the worktree and sync machinery per session. *(my call)*

## 5. Merged view and agent presence

- **Merged view.** A mode of the source code view, and later of other views, that shows all the agent worktrees of a feature as one tree. For each file:
  - the base is the feature branch's version;
  - each worktree that changed the file adds its working-tree version, including uncommitted changes;
  - dune combines them with a three-way merge per worktree against the base.

  Changes that do not overlap become one text, with a gutter mark in each agent's color and picture on the lines it changed. Changes that overlap are shown side by side and marked as an early conflict, long before any merge.
- **Presence.** Each agent's "cursor" is the last place its tools touched.
  - ACP tool calls carry file locations (path and line). A Claude edit is placed by finding the replaced text in the file.
  - The cursor shows the agent's picture, with one style for reading and another for editing.
  - It fades after the agent has been idle for a while.
- **Live.** dune watches the worktrees (inotify, debounced) and forwards tool-call locations. Additive events keep the view current: `view.presence {agent, path, line, mode}` and `merged.changed {feature, path}`.
- **Read-only.** To change something, the owner talks to the agent or edits in the agent's worktree.
- An agent's edit appears as one block when the agent writes it, not letter by letter. The frontend may animate it.
- **Later views:** the design tool, the docs and the state machines reuse the same presence and merge model.
- **When:** the API ships in milestone 2, since presence needs named agents and their pictures, and the frontend track builds the view against it. It depends on the worktree model of §4. *(my call)*

## 6. Approaches considered

- **Who owns memory.**
  - Each engine's native memory: free now, but different per engine, tied to an engine account instead of an agent, invisible to dune, and lost on an engine change.
  - **dune owns it: chosen.** The Memory page and engine-independent agents need it.
- **Where memory lives.**
  - Committed straight to the main branch from a dune-owned checkout of it: this breaks on repos that take changes only through PRs, and it mixes dune's commits with the owner's PRs.
  - On each agent's branch: other agents learn only after a merge, lessons from abandoned work are lost, and memory edits conflict.
  - **Outside the repo in dune's data directory, with a copy into `.dune/memory/` at each feature merge: chosen** (the owner's own proposal). `.dune/` keeps it next to the rest of the agent configuration. `docs/agent-memory/` was considered, but `docs/` holds documents written for people.
- **Layers.**
  - Per-agent only (the earlier DESIGN text): the owner repeats himself.
  - One memory for the whole project: agents lose what each learned on its own.
  - **Two layers: chosen.**
- **How agents write their own memory.**
  - Only through a tool, with checks before the write.
  - **Directly to files, with dune watching, checking and committing: chosen.** Agents already know how to edit files, and no engine needs a new tool.
- **An agent directory.** **`/agent` with memory, project memory and scratchpad: chosen** (the owner's proposal). It gives each agent one stable place of its own.
- **When.**
  - In plan 3, keyed by engine profile and migrated later.
  - **With named agents in milestone 2: chosen**, with no migration.
- **Working directories.**
  - One shared worktree with file leases: it breaks TDD and builds, and leases cannot be enforced.
  - **A worktree per agent, integrated continuously into the feature branch, plus the merged view to follow the work: chosen.**

## 7. Left to the builder

- The exact compaction events per engine, and how the indexes are injected again.
- The engine settings that turn native memory off.
- The tool schemas in detail, and the ranking of similar-memory search.
- File ownership and modes in the live memory tree: the agent user writes, dune reads and commits.
- The merged-view algorithm for three or more overlapping worktrees.
- The presence fade timing.
- The sync tool's name and its conflict flow.
- The Memory page's visual design, in the style of mockup v9.
