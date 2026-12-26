# Agents and conversation: design details

Status: written for plan 5 while the owner was away (2026-12-27). The coordinator's rulings are binding and are marked *(ruling)*. Every other call is the builder's, marked *(plan call)*, and open to the owner's correction.

Sources:
- DESIGN §9, §9.1, §10, §11.9, §12, §22, §22.1, §23 and §26, in the text reworked on `feature/frontend` (mention types, stable agent ids, the `code-reference` directive);
- the agent memory spec (`2026-12-25-agent-memory-design.md`) and the core spec;
- the agent tools spec §2.0, §2.8 and §2.17;
- the PWA adapters on `feature/project-screen`: `workspace.ts` and its seeds, `agent-ids.ts`, `agent-changes.ts`, `agent-notes.ts`, `agent-sessions.ts`, `work-items.ts`, `work-items-details.ts`, `commands.ts`, with `loads.svelte.ts`, `app-error.ts`, `connection.svelte.ts` and `guard.ts`;
- the frontend gap inventory, rows 9–13, 24–27, 34–40 and 54, and its section 3.

These sources disagree in places. This file states the contract plan 5 builds and settles each disagreement (§12).

## 1. Scope

Stage A gives the full contract the PWA expects, with simple behaviour behind it (ROADMAP §1).
- **In:**
  - a real roster per project with stable agent ids and an orchestrator;
  - the owner posting in threads, routed to the orchestrator or to the mentioned agents;
  - agents replying through dune's MCP tools;
  - markdown with directives as the message source;
  - agent notes;
  - work items with update, labels, threaded comments, reactions and an activity timeline;
  - the Inbox, with `ask_owner`, `notify_owner` and the plan, merge and deploy approvals;
  - `tool_info` and the tool tiers;
  - the first cut of the session preamble.
- **Out, stage B2** *(ruling)*: leases and dependencies, delivery levels, the loop guard, presence and the merged view, the full two-layer memory with recall and the Memory page, the approval policy engine, and agent types and teams as files.
- **Out, stage B3:** the preamble's token-count check with the owner's three answers, and the project rules layers.

## 2. Messages are markdown with directives

- **The body is the source of truth** *(ruling)*. A message is one markdown string with DESIGN §11.9 directives. `Message.body` carries it.
- **Parts are a derived view.** `Message.parts` is computed from the body when a message is read, for older clients *(ruling)*:
  - an `agent` directive becomes `Mention {agent: <id>}`;
  - a `team` directive becomes `TeamMention {team: <name>}`;
  - an approval request adds one `Approval` part;
  - everything else, other directives included, stays inside `Text` parts, verbatim.
- **The grammar** is DESIGN §11.9:
  - `{!@<name>(<key>: <value>, …)!}`;
  - names match `[a-z][a-z0-9-]*`, keys `[a-z_][a-z0-9_]*`;
  - values are double-quoted strings with `\"` and `\\` escapes, numbers, or `true`/`false`;
  - `\{!` is a literal `{!`;
  - a malformed directive stays text;
  - directives are not recognized inside code spans or fenced code blocks.

  The Rust parser lives in `dune-core`. Its fixtures are a JSON file that the frontend's TypeScript parser can also read, so the two never disagree. The frontend track adopts the fixture file; plan 5 does not touch `web/` *(plan call)*.
- **Normalizing a post.** The daemon writes directives, so a stored body never depends on a name:
  - `thread.post` takes either `body`, or the `parts` the composer builds today;
  - parts are joined into a body: `Text` verbatim, `Mention {agent}` as an `agent` directive, `TeamMention {team}` as a `team` directive;
  - an `agent` directive or a `Mention` that holds a name and no id resolves by the agent's current name, case-insensitive, and is rewritten as `{!@agent(id: "ag_…", name: "<current name>")!}`;
  - a bare `@Name` of a roster member, outside code, gets the same rewrite *(plan call: engines and people both type it)*;
  - a directive whose agent is unknown or removed stays as written and is not delivered.
- **Size:** a body is at most 64 KiB. An empty body is refused with `bad_request` "Write something first."

## 3. The roster

- **Agent ids** are opaque and never change: `ag_` followed by 16 random lowercase hex digits, the daemon's existing row id shape, unique across projects *(ruling for the shape; plan call for the length)*. Mentions, sessions, work items, seen receipts and notes refer to the id.
- **The slug** is the lowercase ASCII of the agent's first name when it was created, made unique within the project with `-2`, `-3`, … It never changes. It is used only for folder names and the `Agent-used` trailer: `Agent-used: Pearl <club-device:pearl>` *(ruling)*.
- **Names** are unique per project among agents that are not removed, compared case-insensitively. A new agent gets a random Greek name from a fixed list in `dune-core`; the orchestrator is called Pearl by default (DESIGN §9).
- **Where it lives.** The roster is in the store in stage A *(plan call)*. Renames and removals from the UI then take effect at once and never need a commit on the project's main branch. B2 adds `.dune/teams/` and `.dune/agent-types/` as versioned files on top, without changing the wire.
- **One default team per project, created by `/init`** *(ruling)*. It is called `Core`, with the icon `users`. Its lead is the orchestrator.
  - `/init` creates the orchestrator before it starts the coordinator, and the coordinator runs as the orchestrator.
  - Each specialist role the coordinator picks becomes a roster agent of that type, and its `/init` session runs as that agent.
  - A run of `/init` on a project that already has a roster reuses its agents.
- **Exactly one orchestrator per project.** `agent.update` with `orchestrator: true` moves the role.
- **The owner's changes**, with the words the UI shows:

  | Change | Refused when | Error |
  |---|---|---|
  | `agent.update` with a new `name` | empty after trimming | `bad_request` "Give it a name." |
  | | taken by another agent | `conflict` "`<name>` is taken in this project." |
  | `agent.remove` | it is the orchestrator | `conflict` "`<name>` is the orchestrator. Make another agent the orchestrator first." |

  - A rename changes the name only, so every mention keeps working and the chip shows the new name.
  - A removal closes the agent's session, keeps its notes and its messages, and drops it from teams and the roster list. Its mentions render as a dim chip (DESIGN §11.9).
- **Agent status** is derived from its session:
  - `working` while a turn runs;
  - `waiting_owner` while it has a pending owner request (§6) or an unanswered permission item;
  - `error` when the session is in error;
  - `idle` otherwise.

  `activity` is the title of the tool call running now. `machine` is the machine of its running task (plan 4). `memory_lessons` is the number of its memory notes.

## 4. Agents run as sessions

- **One session per agent at a time** *(plan call: stage A has no per-task fresh sessions)*. The agent row points at it.
  - The first message for an agent with no session starts one: a worktree session on the project's default base, titled with the agent's name, on the agent's profile, else the project's default profile.
  - A closed session is revived by delivery, as plan 4's `agents::deliver` does.
  - A deleted session is replaced by a new one.
- **The project's default profile** is the `init_profile_id` of `project.create`/`project.import`, or the profile of the last `/init` run, else the oldest engine profile *(plan call)*.
- **The agent directory.** Plan 4 binds one scripts folder per project at `/agent/scripts`. A session that runs as an agent gets its own: `<agent scripts dir>/agents/<project>/<slug>/` (plan 4's spec §7.5 promised this move). Other sessions keep plan 4's folder.
- **Machines.** Plan 4 stored a per-machine agent list (`settings.agents`). It is now enforced: when the list is not empty, only sessions whose agent id is in it may run there; others are refused with `<machine> is not open to <agent>`. The actor of an agent's runs, in history and `used_by`, is the agent's name.

## 5. Conversation

- **Every project has two threads from the start**, created when the project is created, and on first read for older projects *(plan call)*:
  - the **Chat**, kind `direct`, title `Chat`, whose participant is the orchestrator once there is one;
  - the **`#agents` channel**, kind `feature`, title `agents`, no parent (the seeds' shape).

  Feature threads are children of `#agents`. The orchestrator opens them with `thread_open`; the owner can with `thread.create`.
- **Routing an owner post** *(ruling)*:
  - In the Chat, it goes to the orchestrator, and to any agent it mentions.
  - In any other thread, it goes to the agents it mentions. With no mention, it goes to the orchestrator.
  - A `team` directive goes to the team's lead. With `all: true`, it goes to every member (DESIGN §9).
  - Every agent a message reaches becomes a participant of the thread.
- **A project with no roster yet** stores the post and answers in the thread as `dune`: "This project has no team yet. Send /init to set it up." *(plan call)*.
- **`/init` from the composer.** A post whose text starts with `/init` (the PWA's `commandOf`) is stored, then runs `project.init` on the project's default profile. With no profile, dune answers "Add an engine profile first." When the run is `done`, the coordinator's last answer is posted in the Chat as the orchestrator *(plan call: DESIGN §25 says `/init` posts its summary in the project channel)*.
- **Delivery** goes through plan 4's `agents::deliver`, with source `thread`. A working agent gets a steer, an idle one a prompt, a closed one is revived. The text is:

  ```
  [dune] <author> in <place> (thread <thread id>, message <message id>):
  <body>
  ```

  `<place>` is `the Chat`, `#agents`, or `#agents › <thread title>`.
- **Seen receipts.** A message is seen by an agent once it is handed to that agent's session, whether delivered or queued *(plan call: B2's delivery levels refine this)*. `message.seen` is published.
- **Agent replies** go through the MCP tool `thread_post {body, thread_id?}` *(ruling)*. Without `thread_id`, the reply goes to the thread of the last message delivered to that agent, else the Chat. Agent posts route their mentions to the mentioned agents only. They never go to the orchestrator by default.
- **A reply is never lost** *(plan call)*. When a turn that a thread message started ends without any `thread_post`, dune posts that turn's last agent text in the thread, as the agent. Engines that skip the tool still answer.
- **A fixed bound on hand-offs** *(plan call: a safety bound, not B2's loop guard)*:
  - each message carries a hop count: 0 for the owner, and one more than the message that started the agent's turn for an agent;
  - mentions in a message with 8 hops are stored but not delivered;
  - dune posts once in that thread: "Stopped passing messages after 8 hand-offs. Mention an agent to go on."
- **Threads close.** `thread.update {closed: true}` closes a thread, and the orchestrator can do it with `thread_close`. A closed thread leaves `thread.list` unless `include_closed` is set. A channel carries `closed_count`, the number of its closed child threads: this is the PWA's "N closed". A post in a closed thread reopens it.
- **Commands.** `command.list` answers dune's own commands, today only `init` with the PWA's description. Engine slash commands never run inside dune.

## 6. The owner's inbox and approvals

- **One store of owner requests.** Each request is a message in a thread, plus a row keyed by that message. The Inbox is the list of pending rows *(plan call: `InboxItem.message_id` already links the two)*. The kinds are:
  - `question`, from `ask_owner {question, options?}`;
  - `notice`, from `notify_owner {text, important?}`, a new additive `InboxKind`;
  - `plan`, `merge` and `deploy`, from `request_approval {kind, title, summary, doc?}`.
- **Where a request is posted.** In the asking agent's reply thread, else the Chat. A session that is not a project agent gets `isError` "this session is not a project agent; ask in your reply" *(plan call)*.
- **`ask_owner`** blocks the tool call for up to 50 minutes, under plan 4's 60-minute MCP tool timeout.
  - The owner answers by posting in that thread. The first owner post after the question answers the oldest pending question there.
  - The answer is the tool result. If the wait ran out, the tool says "no answer yet; end your turn, the answer will wake you", and the answer arrives later through `agents::deliver`.
- **`notify_owner`** posts at once and leaves a `notice` in the Inbox. The notice clears when the owner posts in that thread, or with `inbox.dismiss`.
- **Approvals.** `request_approval` posts a message with an `Approval` part (`kind`, `state: pending`) and returns at once.
  - The owner answers with `approval.answer {message_id, approve, note?}`. The PWA's `approve(messageId)` is `approve: true` *(ruling: approve or reject)*.
  - The answer is recorded, the part's state becomes `approved` or `rejected` (`message.updated`), the inbox item clears, and the asking agent gets a delivery: `[dune] The owner approved your <kind> request "<title>".` or `rejected`, followed by the note when there is one.
  - **An approved `merge`** also merges the asking agent's worktree into its base, with plan 3's `merge_session`. dune posts the result in the thread: the commit, or the conflicting paths *(plan call: DESIGN §10 says merges go through dune)*.
  - An answer to a request that was already answered is `conflict` "This was already answered."
  - Engine permission items stay in the session transcript (plan 4). The approval policy engine is B2.
- **Counts.** `Project.pending_for_owner` is the number of pending requests. `agents_working` is the number of agents with status `working`. A change publishes `project.updated`.

## 7. Work items

- **Ids** are a project prefix and a number, `CLUB-28`, as the PWA shows them *(plan call)*. The prefix is the first word of the project name, in uppercase ASCII letters, up to 5 of them, made unique across projects with a digit. Numbers count from 1 per project.
- **Fields:** DESIGN §22.1's fields, plus:
  - `description` (markdown);
  - `labels`: at most 16, each 1–32 characters;
  - `created_at` and `updated_at`;
  - `assignee_id`. `assignee` stays the agent's current name.
- **`work_item.update {item_id, patch}`** sets any of title, description, kind, state, priority, severity, assignee, team and labels. Stage A does not guard state moves *(plan call: dependencies and leases are B2)*.
- **The activity timeline** has two kinds of entries:
  - events, written in the PWA's words: `created the item`, `moved it to <state with spaces>`, `made it a <kind>`, `set the labels to <a, b | none>`, `changed the priority`, `assigned it to <name>`, `unassigned it`, `moved it to the <team> team`, `changed it`;
  - comments, each with its replies one level deep.
- **Comments live on the item, not in a thread** *(plan call)*. The UI's comment model, with replies and reactions, is not a thread. Each agent a comment mentions gets it as a prompt that starts `[dune] <author> commented on work item <id> "<title>" (entry <entry id>):`, with the hop bound of §5. Work item threads with participants are B2.
- **Reactions** are the six fixed ones: `thumbs-up`, `heart`, `fire`, `check`, `eye`, `smile`. `work_item.react` toggles the caller's reaction on a comment or a reply.
- **Agents** use `work_items`, `work_item_create`, `work_item_update` and `work_item_comment`. An agent's change is recorded with its name.
- **Events:** `work_item.updated` and the new `work_item.activity {item_id, entry}`.

## 8. Agent notes

- **What they are** *(ruling)*: plain files, with list, get, save and delete, holding what the Notes UI shows:
  - two kinds: `memory` (what the agent learned) and `instruction` (what the owner told it);
  - two scopes: this project, or every project.
- **Layout** *(plan call)*, under the daemon's data dir:

  ```
  <data dir>/notes/
    global/<slug>/<note id>.md
    projects/<project id>/<slug>/<note id>.md
  ```

  The global layer is keyed by the slug. Agents with the same first name in two projects share it, as the PWA's name-keyed notes do. Since the slug never changes, a rename keeps the notes.
- **A note file** has a frontmatter, then the text as the body:

  ```markdown
  ---
  id: n_3f9a1c2b7d4e5a60
  kind: memory
  agent: ag_51d0c2a9e8f7b314
  created: 1766793600000
  updated: 1766793600000
  source: owner
  ---
  adb over Wi-Fi drops after the phone sleeps; run `adb connect` again before a test.
  ```

  A note is at most 4 KiB, refused with `bad_request` "A note is at most 4 KiB." Writes go through a temporary file and a rename.
- **Who writes:**
  - the owner writes both kinds from the UI;
  - agents save and delete only their own `memory` notes, with `memory_save {text, global?}` and `memory_delete {id}`. An agent never writes its own instructions *(plan call)*.
- **Out, stage B2:** the project layer shared by every agent, memory types, the memory git repo, search, and `/agent/memory` in the sandbox.

## 9. Tools: short descriptions and tiers

- Each manual's first line is the one-line description, as plan 4 does. `tool_info {name}` returns the whole manual.
- **Core tools are listed from the start:** the agent tools spec's list (`script`, `edit`, `search`, `find_files`, `read_range`, `wait_for`, `task_notify`, `task_wait`, `test_run`, `build`, `ask_owner`, `tool_info`, `tool_search`), plus `thread_post` *(plan call: replying is how an agent talks to the owner)*.
- **Every other tool is extended:** plan 3's, plan 4's and this plan's. `tool_search {query}` finds up to 10 tools by name or manual text, each with its one line. `tool_enable {name}` adds one to the session's list and sends `notifications/tools/list_changed`.
- **Tools enabled at start by type** *(plan call)*. The orchestrator's sessions start with `thread_open`, `thread_close`, `team`, `request_approval`, `work_item_create` and `agent_hire` enabled. The daemon passes them in `DUNE_MCP_ENABLED`.
- **Calling an unlisted tool.** `tools/call` serves every tool, listed or not *(plan call: the list exists to save context, not to gate)*. A script reaches every tool as `dune.<name>(…)`, and `dune.help(name)` returns the manual.
- **Budget.** The serialised core list stays under 1 500 tokens, estimated as one token per 3 bytes (the preamble's estimate). A test in `dune-mcp` fails past it.

## 10. The session preamble, first cut

- **What it holds** (agent tools spec §2.17, parts 1–4):
  - identity: name, id, role, the owner's description, engine and model, project, and the assigned work item when there is one;
  - how dune works: the fixed rules, including the shell rule verbatim, the `tool_info` line, the `Agent-used` trailer with the slug, the directives rule, `task_notify`, `ask_owner`, the worktree and replying with `thread_post`;
  - the project rules: the first 40 lines of `.dune/rules.md`, cut at a heading boundary, with its path; then `.dune/rules.d/<type>.md` the same way;
  - the agent's notes, when it has any: every instruction note, then a one-line index of its memory notes, project scope first. Each list is capped at 150 lines.
- **Who gets what.** Sessions that run as an agent get the preamble. Other sessions keep today's harness rule (`agents::instructions`) unchanged.
- **One template** in `dune-core`, rendered for a sample agent against a golden file. The variable parts are read from their files when the preamble is built.
- **Placement.** The preamble goes in the instructions slot of `session/new` (`_meta.dune.instructions`), which Claude appends to its system prompt and Codex sends as developer instructions. After a `Compaction {done: true}` item, the next prompt, steer or delivery to that session starts with the preamble *(plan call: no engine takes a new system prompt mid-session)*.
- **Size.** The first cut has only the hard ceiling: 8 000 tokens, estimated as one token per 3 bytes. Past it, dune shortens the rules excerpt first, then the memory index (oldest first), and says what it cut. It never cuts identity or how dune works. The 3 000-token check, with its inbox item and the owner's three answers, is stage B3 *(plan call)*.

## 11. Shapes the PWA expects

Reads stay synchronous from caches filled by loaders, one per key prefix. Each read below has a list reply that fills its cache and events that keep it fresh. Errors arrive as the daemon's error frame: code and message, which `toAppError` passes through as they are.

| Adapter | Wire |
|---|---|
| `workspace.projects()`, `project(id)` | `project.list`; `project.updated` |
| `workspace.teams(p)`, `agents(p)` | `team.list {project_id}` → teams and agents; `team.updated`, `agent.updated`, `agent.removed` |
| `workspace.threads(p)`, `closedCount(t)` | `thread.list {project_id}` → threads with `closed_count`; `thread.updated` |
| `workspace.messages(t)` | `thread.messages {thread_id, before?, limit ≤ 500}` → newest page, `has_more`; `message.posted`, `message.updated`, `message.seen` |
| `workspace.inbox(p?)` | `inbox.list` → every pending item; `inbox.updated` |
| `workspace.post(t, parts)` | `thread.post {thread_id, parts}` → `message` |
| `workspace.approvalState(m)`, `approve(m)` | the `Approval` part's `state`; `approval.answer {message_id, approve: true}` |
| `agentAdmin.rename(p, from, to)` | `agent.update {agent_id, patch: {name}}`; refusals in §3's words |
| `agentAdmin.remove(p, name)` | `agent.remove {agent_id}` |
| `agentAdmin.idOf(p, name)` | `Agent.id` from `team.list` |
| `agentSessions.steps(agent)`, `send(agent, text)` | `Agent.session_id`, then `session.transcript` and `session.steer` |
| `workItems.list(p)` | `work_item.list` → items with `labels`, `updated_at`; `work_item.updated` |
| `workItems.description(id)`, `activity(id)` | `work_item.get {item_id}` → `work_item.detail`; `work_item.activity` |
| `workItems.update(id, edit)` | `work_item.update {item_id, patch}` |
| `workItems.comment(id, body, replyTo?)` | `work_item.comment {item_id, body, reply_to?}` |
| `workItems.react(entry, reaction)` | `work_item.react {entry_id, reaction}` |
| `agentNotes.list(agent, kind)` | `memory.list {agent_id, kind}`; `memory.changed` |
| `agentNotes.add`, `edit`, `remove` | `memory.save`, `memory.delete` |
| `duneCommands()` | `command.list` |

- `Message.author` is the author's current name, `owner` or `dune`. `author_id` is the agent id.
- `seen_by` stays names, for the PWA's "seen by" line. `seen_by_ids` carries the ids.
- `Thread.participants` and `Team.members` stay names. `participant_ids`, `member_ids` and `lead_id` carry the ids.
- `--fixtures` mode keeps its scripted data. Real mode reads the store.

## 12. Conflicts settled

1. **Message format.** The proto has typed `MessagePart`s; DESIGN and the PWA have markdown with directives. Settled in §2: the body is the source, and parts are derived *(ruling)*.
2. **Agent ids.** The memory spec makes the id a per-project slug; the PWA and DESIGN use opaque ids. Settled in §3: `ag_` and hex for every reference, the slug only for folders and the trailer *(ruling)*.
3. **`agent(name)` or `agent(id, name?)`.** DESIGN on master has the first; `feature/frontend` has the second. The newer text wins.
4. **Roster as files or rows.** DESIGN §9.1 keeps types and teams as versioned files. Settled in §3: the store in stage A, with files as a B2 layer *(plan call)*.
5. **Memory model.** The memory spec has typed memories in two layers, project and agent, in a git repo. The PWA has flat per-agent notes, global or per project, with an instruction kind. Settled in §8: plain per-agent files in a project and a global layer, keyed by the slug *(ruling, with the key a plan call)*.
6. **Standing instructions.** The memory spec says instructions are not memory. They are a note kind here, delivered in the preamble apart from memories (§10).
7. **Work item discussion.** DESIGN §22.1 gives each item a thread; the PWA has comments with replies and reactions. Settled in §7: comments on the item, with item threads in B2.
8. **Labels and reactions.** No design names them. They are added as the PWA uses them, with fixed limits.
9. **Work item ids.** The proto has an opaque string; the PWA shows `CLUB-28`. Settled in §7.
10. **Approvals.** DESIGN §20 says there are no approve buttons in the Inbox; the PWA approves on the message, in the thread or the doc. These agree: `approval.answer` is keyed by the message. The PWA approves only; the contract also rejects *(ruling)*.
11. **Seen receipts and participants by name.** The gap inventory asks for ids; the PWA shows names. Settled in §11: names stay, and id fields are added beside them.
12. **Default teams.** DESIGN §9 lists seven default teams. Stage A creates one, `Core`, through `/init` *(ruling)*.
13. **Where the preamble's budget lives.** The agent tools spec puts the full check in the preamble; ROADMAP moves it to B3. Settled in §10: the hard ceiling only.
14. **`/agent`.** The memory spec binds `/agent/memory` and `/agent/project-memory`; plan 4 binds `/agent/scripts` per project. Settled in §4 and §8: per-agent scripts now, memory files in the sandbox in B2.
15. **The core tool list.** The agent tools spec has no tool for replying in a thread. Settled in §9: `thread_post` is core.
