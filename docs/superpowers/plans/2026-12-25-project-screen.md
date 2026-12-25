# Project Screen Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The v9 project screen, fully working on local data: the project sidebar, channels and threads with v9 messages, inline approvals, the inbox, docs, views, project tools, the Team and Machines column, and agent hover cards.

**Architecture:** One `workspace` adapter holds the v9 scenario. It uses the generated proto types (`Project`, `Team`, `Agent`, `Thread`, `Message`, `InboxItem`, `Machine`), plus local types for docs, views, skills and symbols, which have no proto yet. It replaces the `projects` adapter from plan 1. It has mutations (post a message, approve) and `subscribe`, so the rail, sidebar, inbox and channel update together.

Each piece of the screen is its own route under `src/routes/(app)/p/[project]/`. Every route is a pushed level on phones. On wide screens `AppShell` gains a fourth column for Team and Machines; on phones that column is its own route (`/people`). Presentational pieces go in `src/lib/components/`, and screen pieces that read adapters go in `src/lib/project/`.

**Tech Stack:** SvelteKit 3.7, Svelte 5 runes, bits-ui (hover card, mention picker), marked and DOMPurify (docs), Vitest + @testing-library/svelte, bun.

**Spec:** `docs/superpowers/specs/2026-12-24-app-shell-design.md`: the sections "Project open" and "Mobile" (its channel and Team and Machines lines), and Delivery item 2.

## Global Constraints

- All rules in the root `CLAUDE.md` and `web/AGENTS.md`:
  - tokens only, square corners, pixelarticons through `Icon.svelte`;
  - pixel motion; text sizes only through `var(--size|--text|--text-small|--text-tiny)` or `inherit`;
  - focus ring through `--ring-color`;
  - files ≤ 300 lines, function complexity ≤ 15;
  - TDD; every component tested, in `/__design_kit` with v9 data, and exported from `components/index.ts`;
  - bits-ui for hover cards and popovers.
- `src/lib/components/` must not import `$app/*`, `navigation/`, `pwa/` or adapters.
- Do not edit `src/lib/proto/`. Types it lacks are defined in the adapter and marked as frontend-only until `dune-proto` has them.
- English UI strings. No approve or deny buttons in the inbox (DESIGN §5).
- Before every commit run `scripts/verify.sh` from the repository root. It includes jscpd: no duplicated blocks of 10 or more lines.
- Fix every review finding, minors included, in the same pass.
- Commit by path, on the branch `feature/project-screen`, which starts from `master`.

## Review Focus

1. **Unknown ids in the URL**: a project, thread, doc, view or tool that does not exist shows a "not found" line and a link back to the project or Home. It never crashes or shows a blank pane. Tests: Task 3 (project) and Tasks 4 and 6 (each kind).
2. **Approve updates every surface at once**:
   - the card shows "Approved" and its buttons go away;
   - the inbox item disappears;
   - the sidebar Inbox badge and the notification line drop;
   - the rail's red pip for that project drops.

   Approving from the doc's Approve bar has the same effect. Tests: Task 1 (adapter) and Task 4 (screen).
3. **Docs are sanitized**: markdown holding `<script>` or `<img onerror>` runs nothing, and links open safely. Test: Task 6.
4. **Views are sandboxed**: the iframe has `sandbox="allow-scripts"` and no `allow-same-origin`, and its content comes through `srcdoc`, never through a URL. Test: Task 6.
5. **Mention picker**:
   - typing `@` plus letters lists the project's agents that match;
   - arrow keys and Enter insert `@Name `;
   - Escape closes the picker without leaving the level (the shell test from plan 1 still passes);
   - with no match, no picker shows;
   - on send, `@Name` tokens that match agents become mention parts.

   Test: Task 4.

---

### Task 1: Dependencies and the `workspace` adapter

**Files:**
- Modify `web/package.json`: run `bun add bits-ui marked dompurify` and `bun add -d @types/dompurify` if marked or DOMPurify lack bundled types.
- Create: `web/src/lib/adapters/workspace.ts`, `workspace-seed.ts` (v9 club-device), `workspace-seed-more.ts` (dune and infra), `workspace.test.ts`.
- Modify `web/src/lib/adapters/index.ts`: export `workspace`; remove `projects`.
- Delete `web/src/lib/adapters/projects.ts` and its test. Modify `web/src/lib/shell/Rail.svelte`, `shell.test.ts` and `(app)/+layout.svelte` so the rail reads proto `Project` (`pending_for_owner`, `agents_working > 0`).

**Interfaces:**
- Produces:
  - Frontend-only types:
    - `type DocEntry = { id: string; projectId: string; title: string; markdown: string; approval: string | null }`, where `approval` is the id of the message with the approval part.
    - `type ViewEntry = { id: string; projectId: string; title: string; html: string }`.
    - `type Skill = { name: string; scope: 'global' | 'project'; description: string }`.
    - `type CodeSymbol = { name: string; kind: 'class' | 'function' | 'method' | 'field'; file: string; line: number }`.
  - `type WorkspaceAdapter`:
    - `projects(): Project[]`, where `pending_for_owner` is the number of open inbox items of that project.
    - `project(id): Project | null`
    - `teams(projectId): Team[]`
    - `agents(projectId): Agent[]`
    - `threads(projectId): Thread[]`, channels first: a channel has `parent === null`.
    - `closedCount(threadId): number`
    - `messages(threadId): Message[]`
    - `inbox(): InboxItem[]`, newest first.
    - `machines(): Machine[]`
    - `docs(projectId): DocEntry[]`
    - `views(projectId): ViewEntry[]`
    - `skills(projectId): Skill[]`
    - `symbols(projectId): CodeSymbol[]`
    - `approvalState(messageId): 'pending' | 'approved'`
    - `post(threadId, parts: MessagePart[]): Message`: author `'owner'`, `at` is now, `seen_by` is empty.
    - `approve(messageId): void`: marks the message approved, removes the inbox items whose `message_id` matches, and notifies subscribers.
    - `subscribe(listener): () => void`
  - `localWorkspace(store: LocalStore, options?: { now?: () => number }): WorkspaceAdapter`. It saves to the local store only what changes (posted messages and approvals), keyed `workspace`, over the seed.
- The seed is the v9 scenario (verbatim from the mockup):
  - **club-device:**
    - The 11 team members from v9's right column, split into teams: Leads (CEO, CTO, Pearl as the project lead), Devs (Mark, Leo, Owen, Hugo, Tony), Quality (John, Saul, Pentest).
    - Channel `agents` with threads "WA login flow" (the 6 v9 messages, including Tony's tool call, Pearl's approval and Mark's running `run_task`) and "fuzz adb bridge", plus 14 closed threads.
    - The 3 v9 inbox items (plan v2 for club-device; deploy to prod for infra; merge ready for dune).
    - Views: device live, test board, design: login.
    - Docs: plan v2: WA login (approval linked to Pearl's message), spec: WA login, logbook, state machines.
    - 7 skills and about 20 symbols, including LoginManager and TokenStore.
  - **dune and infra:** one `agents` channel each, with 3 to 4 messages and a small team.
  - **Machines:** as in `kit/sample.ts`, which moves its data to import from the seed so the kit and the adapter share it (no jscpd clone).

- [ ] **Step 1: Write the failing tests** (`workspace.test.ts`):
  - "projects carry pending counts from the inbox": club-device 1, dune 1, infra 1.
  - "club-device has its v9 team, channel, threads and closed count".
  - "the WA login thread holds the six v9 messages in order".
  - "approve marks the message approved, clears its inbox item, drops the project's pending count and notifies".
  - "post appends an owner message, notifies, and survives a new adapter on the same store".
  - "unknown ids give null or empty lists".
- [ ] **Step 2: Run the tests to see them fail.** Run `cd web && bunx vitest run src/lib/adapters/workspace.test.ts`. Expected: FAIL (module not found).
- [ ] **Step 3: Implement the adapter and the seed, and switch the rail to `workspace.projects()`.** The rail test fixtures move to proto `Project`.
- [ ] **Step 4: Run the adapter and shell tests to see them pass.** Run `bunx vitest run src/lib/adapters src/lib/shell 'src/routes/(app)'`. Expected: PASS.
- [ ] **Step 5: Verify and commit.** Run `scripts/verify.sh`, then commit as `feat(web): workspace adapter with the v9 scenario`.

### Task 2: Channel and column components

**Files** (all in `web/src/lib/components/`, each with a test, a kit demo in `web/src/lib/kit/demos/ProjectDemo.svelte` and an export):
- `MessageParts.svelte`
- `ChannelMessage.svelte`
- `ApprovalCard.svelte`
- `SeenLine.svelte`
- `InboxCard.svelte`
- `MemberRow.svelte`
- `TeamGroup.svelte`
- `MachineRow.svelte`
- `AgentHoverCard.svelte`

Add the kit regions to the design kit test.

**Interfaces:**
- `MessageParts`: `{ parts: MessagePart[]; agents: Agent[]; approval?: Snippet<[Extract<MessagePart, { kind: 'approval' }>]> }`.
  - `text` renders as text, keeping line breaks.
  - `mention` renders as a `Mention` chip, using the agent's picture.
  - `team_mention` renders as a chip with the team name.
  - `tool_call` renders as a `ToolLine`, with the status mapped (done is green, running is yellow, failed is red).
  - `approval` renders through the `approval` snippet.
- `ChannelMessage`: `{ name: string; picture: string | null; time: string; datetime: string; status?: AgentStatus; hover?: Snippet; children: Snippet }`. It reuses `ChatMessage`'s look. If `ChatMessage` cannot be reused as is, extract the shared markup so jscpd stays clean.
- `ApprovalCard`: `{ title: string; summary: string; state: 'pending' | 'approved'; onapprove: () => void; onopen?: () => void; oncomment: () => void }`.
  - It uses the v9 `.appr` look.
  - While pending it shows the buttons Approve (primary), Open (only when `onopen` is set) and Comment.
  - When approved it shows "Approved" with a check icon and no buttons.
- `SeenLine`: `{ names: string[] }`. It renders "✓ seen by A · B" and nothing when the list is empty.
- `InboxCard`: `{ kind: InboxKind; title: string; summary: string; href: string; where: string }`.
  - It uses the v9 `.card.ib` look, as one link.
  - The left accent follows the kind: plan and question are warn, deploy and permission are red, merge is blue.
  - It has no approve or deny buttons.
- `MemberRow`: `{ agent: Agent; hover?: Snippet }`. It shows the Avatar with its status square (working is busy, waiting_owner is on, error is red), the name, the activity, and a server icon with the machine name when there is a machine.
- `TeamGroup`: `{ name: string; icon: IconName; count: number; open?: boolean (bindable); children: Snippet }`. The header is a button with `aria-expanded` and a chevron that rotates by a pixel transform, not a tween.
- `MachineRow`: `{ machine: Machine; users: Agent[] }`. It shows a status square, the name, three `StatBar` values (cpu blue, memory purple, disk green) and the users' avatars on the right.
- `AgentHoverCard`: `{ agent: Agent; children: Snippet }`, built on bits-ui `LinkPreview` (hover card).
  - The trigger is the child.
  - The content shows the picture, the name, "role · engine · model", "doing: activity", "on: machine" when there is one, and "memory: N lessons".
  - It also opens on focus, for keyboards.

- [ ] **Step 1: Write the failing tests.** One file per component, covering the behavior above, including:
  - MessageParts renders each part kind.
  - ApprovalCard: pending shows the three buttons and they call back; approved shows "Approved" and no buttons.
  - InboxCard has no buttons and links to `href`.
  - TeamGroup toggles `aria-expanded` and hides its children.
  - MachineRow shows the three percentages.
  - AgentHoverCard opens on focus and shows role, engine and model.
- [ ] **Step 2: Run the tests to see them fail.** Run `bunx vitest run src/lib/components src/routes/__design_kit`. Expected: FAIL.
- [ ] **Step 3: Implement the components, `ProjectDemo` and the exports.**
- [ ] **Step 4: Run the tests to see them pass.** Expected: PASS.
- [ ] **Step 5: Verify and commit.** Run `scripts/verify.sh`, then commit as `feat(web): channel, approval, inbox, team and machine components`.

### Task 3: Project routes, the project sidebar and the right column

**Files:**
- Modify `web/src/lib/shell/AppShell.svelte` and `shell.test.ts`: add an optional `aside?: Snippet`.
  - On wide screens it is a fourth column of `var(--right-w)`, inside the split panel, beside the center.
  - On narrow screens it is not rendered.
- Modify `web/src/lib/shell/active.ts` and its test: any `/(app)/p/[project]…` route gives `params.project`.
- Create `web/src/lib/project/ProjectSidebar.svelte` and its test.
- Create `web/src/lib/project/PeoplePanel.svelte` and its test: Team, then Machines.
- Modify `(app)/+layout.svelte`: on project routes, show the project sidebar and pass `PeoplePanel` as `aside`.
- Replace `(app)/p/[project]/+page.svelte` and `+page.ts`. Create `(app)/p/[project]/people/+page.svelte` and `+page.ts`, which is pushed.

**Interfaces:**
- `ProjectSidebar`: `{ projectId: string; activePath: string }`. It reads `workspace` and subscribes to it. From top to bottom:
  - A `SectionHeader` with the project name.
  - An Inbox `SidebarItem` linking to `/p/<id>/inbox`, with a red `Badge` showing the count of all open inbox items, as in v9 ("across all projects").
  - One notification line per inbox item: a colored square plus "<title> · <project>", linking to `/p/<item project>/c/<thread_id>`.
  - CHANNELS: each channel links to `/p/<id>/c/<thread>`. Its threads are listed as `sub` items, with a warn badge "plan" when the thread holds a pending approval. A dim "└ N closed" closes the list.
  - VIEWS: links to `/v/<view>`.
  - DOCS: links to `/d/<doc>`, with a warn badge "approve" while the doc's approval is pending.
  - PROJECT: links to `/t/codegraph`, `/t/skills` (labelled "skills · N") and `/t/machines`.
  - The active entry is the one whose href equals `activePath`.
- `PeoplePanel`: `{ projectId: string }`.
  - TEAM: one `TeamGroup` per team, with the lead first, and one `MemberRow` per member, each wrapped in an `AgentHoverCard`.
  - MACHINES: `MachineRow` for each machine with `used_by` members in this project, then one dim line "+ N idle · names".
- `/p/[project]`:
  - On wide screens, `goto` with replaceState to the first channel (`/p/<id>/c/<first channel>`).
  - On narrow screens it shows nothing, because the sidebar level is the content.
  - An unknown project shows "Project not found" and "Back to Home" on both widths.
- `/p/[project]/people`: pushed. It renders a `PeoplePanel` full width.

- [ ] **Step 1: Write the failing tests:**
  - shell: "wide with aside shows four columns' content"; "narrow hides the aside".
  - active: "nested project routes are the project".
  - ProjectSidebar:
    - "lists inbox, notifications, channels with threads and closed count, views, docs, tools";
    - "marks the active entry";
    - "approving drops the inbox badge and the doc's approve badge" (it calls `workspace.approve` in the test).
  - PeoplePanel: "teams with the lead first, collapsible"; "machines in use, then the idle line".
  - project route: "wide goes to the first channel"; "unknown project offers the way Home".
- [ ] **Step 2: Run the tests to see them fail.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests to see them pass.** Expected: PASS.
- [ ] **Step 5: Verify and commit.** Run `scripts/verify.sh`, then commit as `feat(web): project sidebar, routes and the Team and Machines column`.

### Task 4: Channels and threads, with approvals and the mention composer

**Files:**
- Create: `web/src/lib/project/ChannelView.svelte`, `web/src/lib/project/MentionComposer.svelte`, `web/src/lib/project/mentions.ts`, each with a test.
- Create `(app)/p/[project]/c/[thread]/+page.svelte` and `+page.ts`, which is pushed. Its body is keyed by the thread id.

**Interfaces:**
- `mentions.ts`:
  - `findQuery(text: string, caret: number): { start: number; query: string } | null`: the `@word` that ends at the caret, or null.
  - `toParts(text: string, agents: Agent[]): MessagePart[]`: `@Name` tokens of known agents become `mention` parts, and the rest becomes `text` parts.
- `MentionComposer`: `{ agents: Agent[]; placeholder: string; onsend: (parts: MessagePart[]) => void }`.
  - A textarea where Enter sends and Shift+Enter adds a newline.
  - A bits-ui `Popover` with a `Command` list that opens while `findQuery` matches and at least one agent matches.
  - Arrows move, Enter or Tab inserts `@Name `, and Escape closes the list. Escape is handled by the field, so the stack does not pop it.
  - It exposes `focus(prefill?: string)` for Comment.
- `ChannelView`: `{ projectId: string; threadId: string }`.
  - **Header:** the channel name with a `hash` icon. For a thread it shows "agents › <thread>". Then "thread · N members · live". On phones only, a people button (`users` icon, label "Team and machines") links to `/p/<id>/people`.
  - **Feed:** `ChannelMessage` + `MessageParts`, with author pictures from `agents(projectId)`; the owner shows as "You". Each avatar is wrapped in an `AgentHoverCard`. A `SeenLine` follows the messages that have `seen_by`.
  - **Approval parts** render as `ApprovalCard`s:
    - Approve calls `workspace.approve(message.id)`.
    - Open goes to `/p/<id>/d/<doc>` when the part has a doc.
    - Comment calls `composer.focus('Re: <title> — ')`.
  - **Composer:** `MentionComposer` with the placeholder "Message # <channel> · @mention to steer". Sending calls `workspace.post(threadId, parts)`.
  - The feed scrolls itself to the bottom on new messages (`scrollTop`, as in plan 1).
  - An unknown thread shows "Channel not found" and a link to the project.

- [ ] **Step 1: Write the failing tests:**
  - mentions:
    - "finds the @word at the caret";
    - "no query without @ or after a space";
    - "turns known @Names into mention parts and leaves unknown ones as text".
  - MentionComposer:
    - "typing @Pe lists Pearl and Enter inserts @Pearl ";
    - "no match shows no list";
    - "Escape closes the list and does not bubble";
    - "sending passes parts with the mention".
  - ChannelView:
    - "shows the six v9 messages with tool lines, the seen line and the approval card";
    - "Approve marks the card approved and clears the inbox item";
    - "Open goes to the plan doc";
    - "Comment prefills the composer";
    - "sending posts an owner message that appears in the feed";
    - "thread header shows agents › WA login flow";
    - "unknown thread shows not found".
- [ ] **Step 2: Run the tests to see them fail.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests to see them pass.** Expected: PASS.
- [ ] **Step 5: Verify and commit.** Run `scripts/verify.sh`, then commit as `feat(web): project channels and threads with approvals and mentions`.

### Task 5: Inbox

**Files:**
- Create `web/src/lib/project/InboxView.svelte` and its test.
- Create `(app)/p/[project]/inbox/+page.svelte` and `+page.ts`, which is pushed.

**Interfaces:**
- `InboxView`: `{}`. It reads `workspace.inbox()` and subscribes.
  - The header is "Inbox · N pending · across all projects".
  - Below it, one `InboxCard` per item, linking to `/p/<project>/c/<thread_id>`. The where line is "#agents › <thread title> · <project name>".
  - With no items it shows "Nothing needs you right now."

- [ ] **Step 1: Write the failing tests:**
  - "lists the three v9 items across projects with links to their threads";
  - "no buttons in the inbox";
  - "approving one elsewhere removes it here";
  - "empty says nothing needs you".
- [ ] **Step 2: Run the tests to see them fail.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests to see them pass.** Expected: PASS.
- [ ] **Step 5: Verify and commit.** Run `scripts/verify.sh`, then commit as `feat(web): the inbox across projects`.

### Task 6: Docs, views and project tools

**Files:**
- Create in `web/src/lib/project/`, each with a test:
  - `DocView.svelte`
  - `ViewPane.svelte`
  - `CodegraphTool.svelte`
  - `SkillsTool.svelte`
  - `MachinesTool.svelte`
  - `markdown.ts`
- Create routes `(app)/p/[project]/d/[doc]`, `v/[view]` and `t/[tool]` (`+page.svelte` and `+page.ts`), all pushed.

**Interfaces:**
- `markdown.ts`: `renderMarkdown(source: string): string`. It runs marked, then DOMPurify with the default profile, and sets `rel="noopener noreferrer"` and `target="_blank"` on links.
- `DocView`: `{ projectId: string; docId: string }`.
  - The header shows the doc title.
  - The body is the rendered HTML inside `<article class="markdown">`, the only `{@html}` and only after sanitizing.
  - While the doc's approval is pending, a sticky bar at the bottom shows "This plan waits for your approval" and an Approve button that calls `workspace.approve(doc.approval)`. After approving, the bar shows "Approved".
  - An unknown doc shows "Doc not found".
- `ViewPane`: `{ projectId: string; viewId: string }`. The header shows the view title. The body is `<iframe title={view.title} sandbox="allow-scripts" srcdoc={view.html}>` at full size. An unknown view shows "View not found".
- `t/[tool]`:
  - `codegraph` gives `CodegraphTool`: a search field ("Search symbols") filtering by name or file, and rows of kind, name and `file:line`.
  - `skills` gives `SkillsTool`: rows of name, a scope badge and the description.
  - `machines` gives `MachinesTool`: every machine, a `MachineRow` for those online with usage, and idle ones dim with "idle".
  - Any other tool shows "Tool not found".

- [ ] **Step 1: Write the failing tests:**
  - markdown:
    - "renders headings and lists";
    - "strips script and event handlers";
    - "links open in a new tab with noopener".
  - DocView:
    - "renders the plan with its Approve bar; approving updates the bar and the inbox";
    - "spec has no bar";
    - "unknown doc".
  - ViewPane:
    - "sandboxed iframe with srcdoc, no same-origin";
    - "unknown view".
  - Tools:
    - "codegraph filters by name and file";
    - "skills list name, scope and description";
    - "machines include idle ones";
    - "unknown tool".
- [ ] **Step 2: Run the tests to see them fail.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests to see them pass.** Expected: PASS.
- [ ] **Step 5: Verify and commit.** Run `scripts/verify.sh`, then commit as `feat(web): docs, views and project tools`.

## Closing checks

- `scripts/verify.sh` from the root. Expected: exit 0.
- Manual: `bun run dev`, then sign in with `dune-demo` and open club-device at 1280px and at 390px wide. Check:
  - the WA login thread renders like v9;
  - approving plan v2 updates the card, the inbox, both badges and the rail;
  - docs render as markdown;
  - views load in their pane;
  - the tools open;
  - on narrow screens, the people button opens Team and Machines and swipe back works.
