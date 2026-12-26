# Frontend integration: design details

Status: written for the A2 skeleton and plan 6 while the owner was away (2026-12-27). The coordinator's rulings are binding and are marked *(ruling)*. Every other call is the builder's, marked *(plan call)*, and open to the owner's correction.

Sources:
- `docs/ROADMAP.md` §1 (A2 and A5, "the backend implements the full contract") and §3 (rules 4–10);
- DESIGN §11, §20, §21, §24, §25.1, §25.2 and §25.3, in the text reworked on `feature/frontend`;
- the PWA on `feature/frontend`: `web/src/lib/adapters/*`, with `loads.svelte.ts`, `app-error.ts`, `connection.svelte.ts`, `guard.ts`, and the seams `capabilities.ts`, `owner-profile.svelte.ts`, `settings/global-packages.svelte.ts`, `settings/agents/engine-prefs.svelte.ts`;
- the frontend gap inventory (`.superpowers/sdd/frontend-gap-inventory.md` in the main worktree);
- the wire of plan 3 (`2026-12-25-agent-services.md`), plan 4 (`2026-12-27-machines.md`) and plan 5 (`2026-12-27-agents-conversation.md`), with their specs.

This file states how the live adapters talk to the daemon, maps every adapter to its wire, names the endpoints no other plan adds, and settles the deploy.

## 1. How a live adapter works

The adapters are the only seam *(ruling)*. A live adapter keeps the frontend's interface exactly: reads stay synchronous, sends stay async.

- **One transport per tab.** `web/src/lib/adapters/live/` holds one WebSocket client on `/v1/ws` *(plan call: `live/`, matching `VITE_DUNE_ADAPTER=live` and `liveAuth`)*.
  - It sends `hello {protocol: 1, client: "dune-web/<version>", resume_from, resume_run}`, correlates `CommandFrame.id` with `result` and `error`, and fans every other event out to the adapters.
  - It keeps the highest `seq` it saw (direct events carry `seq` 0 and never move it) and the `run_id` of the welcome. A reconnect resumes from both.
  - A `resync` event, or a welcome with a new `run_id`, clears every live cache and calls `loads.reset()`, so whatever is on screen loads again.
  - Binary frames are `0x02`, stream `u32` BE, seq `u32` BE, then the payload (AGENTS.md rule 9), dispatched by stream id.
- **Reads come from caches.** Each live adapter keeps its data in Svelte reactive caches (`SvelteMap` of raw, immutable values, replaced whole on change), so a synchronous read inside a component re-runs when the data arrives. It also calls its `subscribe` listeners, for the screens that count revisions *(plan call: `$state.raw` values, no deep proxies over messages, trees and docs)*.
- **Loaders fill the caches.** Each adapter registers one loader per key prefix with `loads.register`. A read whose key is not loaded returns what the cache holds (empty) and the screen shows its skeleton from `loads.state(key)`.
- **Events keep the caches fresh.** No polling, except the nix search (§3.4), which is request and answer.
- **Errors.** The daemon's error frame becomes `AppError {code, message}` as it is, so the UI shows the daemon's words. The transport adds two codes of its own:
  - `unreachable`, "dune is not reachable.": the socket dropped while the command was in flight, or no connection came within 10 s of the send;
  - `failed`, "dune did not answer in time.": no reply within 60 s.

  A command in flight when the socket drops is never resent, since the daemon may have run it *(plan call)*.
- **Sends.** The frontend's async sends (`conversations.send`, `workspace.post`, `agentSessions.send`, `workItems.comment`, `machineJoin.test`, `setup.install`) resolve or reject with an `AppError`.
- **Synchronous writes.** The frontend's synchronous writes (`approve`, `update`, `set`, `react`, `rename`, `create`, `addSsh`, …) are optimistic:
  - the cache changes at once;
  - the command goes out;
  - a refusal puts the cache back and shows the daemon's words in a toast with "Try again" (`toastError`, as `guard.ts` does for the demo).

  A write that returns words (`agentAdmin.rename`, `git.create`) first checks the cache with the frontend's own rule (`branchError`, the taken-name check) and returns those words without sending *(plan call)*.
- **Connection status** (`online`, `reconnecting`, `offline`) comes from the transport:
  - `reconnecting` from the first drop;
  - `offline` after 60 s without a connection, or while `navigator.onLine` is false.

  Retries back off 0.5, 1, 2, 4, 8, then every 15 s, with ±20 % jitter, and retry at once on the browser's `online` event and when the tab becomes visible.
- **Signed out.** After two failed connects in a row, or a close with code 1008, the transport asks `GET /v1/auth/session`. A 401 clears the signed-in marker, stops the transport and sends the browser to `/login` *(plan call: the WebSocket API hides the HTTP status of a refused upgrade, so a revoked device would otherwise retry forever)*.

## 2. Adapter to wire

Plans 3–5 own the commands they define. This table only maps them. Reads list their load key.

| Adapter | Key | Wire |
|---|---|---|
| `auth.login`, `signedIn` | | `POST /v1/auth/login`; the marker stays (the cookie is HttpOnly) |
| `auth.signOut` | | **new** `POST /v1/auth/logout` (plan 6) |
| `conversations.*` | `conversations`, `conversation:{id}` | `session.list` (projectless only), `session.transcript`, `session.start`, `session.prompt`, `session.steer`; events `session.updated`, `session.item`, `session.deleted` (A2, §4) |
| `workspace.projects`, `project` | `projects` | `project.list`; `project.updated` |
| `workspace.teams`, `agents`; `agentAdmin.*` | `team:{p}`, `agents:{p}` | `team.list`, `agent.update`, `agent.remove`; `team.updated`, `agent.updated`, `agent.removed` |
| `workspace.threads`, `closedCount` | `threads:{p}` | `thread.list` (`closed_count`); `thread.updated` |
| `workspace.messages`, `post`, `approvalState`, `approve` | `messages:{t}` | `thread.messages`, `thread.post {parts}`, `approval.answer {approve: true}`; `message.posted`, `message.updated`, `message.seen` |
| `workspace.inbox` | `inbox[:{p}]` | `inbox.list`, filtered on the client; `inbox.updated` |
| `workspace.machines` | `machines` | `machine.list`; `machine.updated`, `machine.removed` |
| `workspace.worktrees` | `worktrees:{p}` | derived: `session.list {project_id}` worktree sessions, `Agent.session_id`, and the machine of the session's running `TaskRun` |
| `workspace.docs`, `docHistory` | `docs:{p}`, `docHistory:{doc}` | **new** `doc.list`, `doc.read`, `doc.history`; `project.files.changed` |
| `workspace.stateMachines` | `stateMachines:{p}` | derived on the client from the `machine` docs with the frontend's `parseMachines` |
| `workspace.files`, `sourceFiles.read` | `files:{p}` | **new** `file.tree`, `file.read`; `project.files.changed` |
| `workspace.limits` | `limits` | **new** `limits.list` (§5) |
| `workspace.views`, `viewOptions`, `setViewOption` | `views:{p}`, `viewOptions:{view}` | **new** `view.list`, `view.option.set` (§5) |
| `workspace.skills`, `capabilities.*` | `skills[:{p}]`, `mcp[:{p}]` | **new** `skill.list`, `mcp_server.list`, `capability.set` (§5) |
| `workspace.symbols` | `symbols:{p}` | **new** `symbol.list` (§5) |
| `agentSessions.*` | `session:{p}/{agent}` | `Agent.session_id`, then `session.transcript`, `session.steer`; `session.item` |
| `workItems.*` | `workItems:{p}`, `activity:{item}` | `work_item.list`, `get`, `update`, `comment`, `react`; `work_item.updated`, `work_item.activity` |
| `agentNotes.*` | `notes:{p}/{agent}` | `memory.list`, `memory.save`, `memory.delete`; `memory.changed` |
| `duneCommands` | | `command.list` |
| `machineSettings.*`, `usageHistory` | `machines`, `machineUse[:{p}]` | `machine.update`, `machine.history` (one call per machine, filtered by project on the client), `machine.usage.history` |
| `machineJoin.*` | | `machine.join.command`, `machine.join.approve`, `machine.ssh.test`, `machine.ssh.add`; `machine.join.pending`, `machine.join.done` |
| `hostFiles.*` | | `host.files`, narrowed by §6 |
| terminals | `terminals:{p}` | `task.list`, `terminal.open`, `terminal.attach`, `terminal.resize`, `terminal.detach`, `task.cancel`, binary frames (§7) |
| `setup.state`, `save`, `install` | | **new** `onboarding.state`, `onboarding.save`; `engine.install` with `engine.progress` and `engine.updated` |
| `setup` tools and languages | | **new** `tool.available`, `tool.install`, `tool.remove`; `tool.updated`, `tool.progress` |
| `nixPackages.search`, `sets` | | **new** `nix.search`, `nix.sets` |
| `globalPackages` | | **new** `packages.global`, `packages.global.set`; `packages.global.updated` |
| `ownerProfile` | | **new** `owner.profile`, `owner.profile.set`; `owner.profile.updated` |
| `enginePrefs` | `engines` | **new** `engine.settings`, `engine.settings.set`; `engine.settings.updated`; with `engine.available` and `engine.profile.list` |
| `projectSettings.*` | `projectSettings:{p}` | **new** `project.settings`, `project.settings.set`; plus `agent.update {orchestrator}` and `project.machines.set` (§3.6) |
| `git.*` | | **new** `git.branches`, `git.branch.create` |
| `overview:{p}` | `overview:{p}` | the project, its threads, team and inbox, loaded together |

## 3. New endpoints

Every new command is in `dune-proto` first, with its TypeScript regenerated (ROADMAP rule 4). Plan 6 Task 2 has the exact shapes.

### 3.1 Docs

- **What a doc is.** A doc is a `.md` file under the project's `docs/` folder, in the project folder's checkout. Its id is `<project id>:<path>`, so `docHistory(docId)` needs no project.
  - Its title is the first `# ` heading, else the file name.
  - Its `folder` is the path under `docs/` without the file name.
  - Its `kind` is `logbook` under `docs/logbook/`, `machine` under `docs/state-machines/`, else `doc`.
  - Its `icon` comes from a fixed table by top folder: `specs` file-text, `plans` clipboard, `adr` archive, `logbook` notebook, `state-machines` git-branch, `design` colors-swatch, else file.
  - Its `approval` is the message id of the newest owner request (plan 5) whose `doc` is this path.
- **`doc.list` carries every body** *(plan call)*. The docs screen and its search are client-side and need all the text, and a project's docs are small. Each body is cut at 512 KiB (`truncated: true`), and the list at 8 MiB, leaving the bodies of the rest empty with `truncated`. `doc.read` gives one doc whole, up to 4 MiB.
- **`doc.history`** comes from git, run as the agent in the project sandbox:
  - `git log --follow --numstat` for the file, newest first, 30 commits by default and 100 at most;
  - `git show <sha>:<path>` for each snapshot, cut at 512 KiB;
  - `agent` comes from the `Agent-used` trailer's first entry, with `agent_id` from its `<project>:<slug>`, else the commit's author name;
  - `engine` is the engine of the profile of that slug's agent in the roster, else empty *(plan call: the trailer carries no engine, and plan 5 fixed its format)*.

### 3.2 The codebase

- `file.tree` lists the project folder through the sandbox. It respects `.gitignore` and the ignore rules of plan 3's `find_files`, hides `.git`, sorts folders first, and stops at 20 000 entries with `truncated`.
- `file.read` reads one file through the sandbox, up to 2 MiB (`truncated`). A binary file answers `binary: true` and no text. A path that leaves the project, by `..` or by a symlink, is refused with `forbidden` "That path is outside the project."
- **Both run in the sandbox** as the agent user, through a new launcher op that starts `dune project-read` inside the project's bwrap sandbox *(ruling: through the sandbox)*. The daemon never opens a project file itself, so an agent's symlink can never point it at the daemon's own data.
- **`symbol.list`** answers an empty list until the codegraph (B5).

### 3.3 Git branches

- `git.branches` lists the local branches with the project's default branch first (§3.6), then the rest by name.
- `git.branch.create {name, from}` runs `git branch -- <name> <from>` in the sandbox. A pure `check_ref_name` follows `git check-ref-format --branch` and also refuses a leading `-`. The refusals are words:
  - "`<name>` is not a valid branch name.";
  - "A branch called `<name>` already exists.";
  - "There is no branch called `<from>`."

### 3.4 Packages, tools and languages

- **The catalog.** `dune-core::catalog` holds the onboarding's languages and tools, with their nixpkgs attributes, copied from the PWA's `ATTRS` table and onboarding catalog. The 14 languages and 9 tools keep the PWA's ids.
- **The nixpkgs index** *(plan call)*:
  - at start, and when the pinned nixpkgs revision changes, the daemon runs `nix search --json <pin> ^` for the top level and for each of the 8 package sets of the PWA (`python3Packages`, `nodePackages`, …), at the lowest CPU priority, as its own user;
  - it keeps the result at `<data dir>/nix-index/<revision>.jsonl`, and loads it into memory;
  - until the index is ready, `nix.search` answers from the catalog, and its reply says `index: building`;
  - `ServiceConfig::nix_index` (`--nix-index`, env `DUNE_NIX_INDEX`, default on) turns it off on small machines, and then the reply says `catalog_only`.
- **Search** is a case-insensitive match on the attribute and the name, ranked exact, then prefix, then substring, then a description match. It returns 50 results at most.
  - `kind` is `language` or `tool` for catalog entries, `library` inside a package set, else `package`.
  - Catalog entries carry the PWA's logo path.
- **The global package set** is what every agent's shell starts with (DESIGN §25.2, §25.3): the owner's attributes, plus those of every installed tool and language.
  - The launcher builds it from the pinned nixpkgs as one `buildEnv` named `dune-global-env`, with plan 3's build expression, and installs it into the agent's per-user profile in place of the previous one.
  - A failed build leaves the previous environment installed.
  - Each attribute must match `^[A-Za-z0-9_+-]+(\.[A-Za-z0-9_+-]+)?$` and, when the index is ready, exist in it.
- **`tool.install` and `tool.remove`** add or drop a catalog id, then rebuild the global set, with `tool.progress` lines and `tool.updated` states.
- **Engines** keep plan 3's `engine.install`. The PWA wants a percentage. The live `setup` adapter makes one from the progress lines: each line moves it 8 % of the way to 95, `installed` sets 100, and `failed` ends it *(plan call, settling gap row 22)*.

### 3.5 The owner and the instance

- **`onboarding.state`** answers `OnboardingState`.
  - The daemon stores `step`, `done`, `tools`, `languages` and `default_agent`.
  - It computes `installed` and `installing` from the engines' real states, so two browsers see the same progress (gap §3.12).
  - `onboarding.save` takes the stored part only.
- **The signed-in marker and onboarding.** After a login, the live auth adapter waits up to 5 s for `onboarding.state` before it resolves, so the login page's synchronous `setup.state().done` is right. Each device mirrors the last state in local storage for the next cold start *(plan call)*.
- **`POST /v1/auth/logout`** revokes the calling device (the same path as `device.revoke`), clears the cookie, and answers 204. Its WebSocket sessions close with 1008 *(plan call: a logout that left the token valid would only hide it)*.
- **`GET /v1/auth/session`** answers `{device_id, device_name}` for a valid token, or 401. An unknown token counts toward the token failure window (A2).
- **`owner.profile`** holds the name the chats show and a picture: a `data:image/(png|jpeg|webp);base64,` URL of at most 512 KiB, kept in the store *(plan call: the PWA reads a file into a data URL; no upload route is needed)*.
- **`engine.settings`** holds, per engine:
  - `model`: the model a profile without its own model starts with;
  - `auto_update`: while on, the daemon runs plan 3's `engine.update` for that engine once a day, at the first quiet moment after 04:00 local time.

### 3.6 Project settings

The PWA's `ProjectSettings` has 17 fields. Each one gets a real home:

| Field | Home | Behaviour now |
|---|---|---|
| `description`, `notify`, `maxWorking`, `branchPrefix`, `defaultBranch`, `orchestratorBranch`, `isolatedWorktrees`, `defaultEngine` | the `project_settings` row (store v8) | real, see below |
| `repoPath` | the project's folder | read-only; a write is `bad_request` "The project folder is set when the project is created or imported." |
| `orchestrator` | plan 5's roster | `agent.update {orchestrator: true}` on the agent with that name |
| `blockedMachines` | plan 4's `project.machines` | blocked means `off`; unblocking sets the kind default (devbox `shell`, node `tasks`, SSH `ask`) |
| `packages` | `.dune/packages.nix` in the project folder | real when dune wrote the file (§ below), else read-only |
| `agents` (overrides) | the `project_settings` row, keyed by agent id | `engine`, `model`, `machine`, `paused` real; `autoApprove`, `maxSteps`, `reviews` are B2 |
| `approveDeploys`, `mergeBranches`, `permissions` | none yet: the approval policy engine is B2 | read what dune does today; a write is `not_available` "Approval rules are not available yet." |

What "real" means for each field:
- `defaultBranch` is the base of new worktree sessions without an explicit base and of agent sessions, and `git.branches` lists it first. When unset, it is the branch the project folder has checked out.
- `orchestratorBranch` is the orchestrator's base, empty meaning `defaultBranch`.
- `branchPrefix` names new worktree branches `<prefix><session id>`. Today's branches are `dune/<session id>`, so the default is `dune/`.
- `isolatedWorktrees: false` starts agent sessions in `project-root` mode.
- `defaultEngine` comes first in plan 5's choice of the project's default profile: the oldest profile of that engine.
- `maxWorking` caps how many agents of the project work at once. A delivery to an idle agent over the cap waits in a per-project queue, first in first out, until one finishes *(plan call)*.
- `notify` decides what counts in `pending_for_owner`, the rail's red count:
  - `everything`: questions, notices and approvals;
  - `approvals`: questions and approvals;
  - `nothing`: zero.
- **Overrides:**
  - `paused` holds deliveries to that agent in the same queue until it is unpaused;
  - `machine` is the default machine of that agent's `run_task` calls that name none;
  - `engine` and `model` pick the profile of the agent's next session: the oldest profile of that engine, or a copy of it with that model, named `<profile> · <model>`, created once.
- **Today's effective policy** (the read of the three B2 fields):
  - every deploy asks (plan 4), so `approveDeploys` is all true;
  - merges go through approvals (plan 5), so `mergeBranches` is the default branch;
  - every permission kind is listed.
- **`packages`.** dune writes `.dune/packages.nix` in one fixed shape, with the marker line `# Written by dune; edit the list in the project settings.`, a `buildEnv` over `with pkgs; [ … ]`, and the attributes checked as in §3.4.
  - A file without the marker was written by hand, by `/init` or the owner. dune reads its `with pkgs; [ … ]` list when it can, and answers `packages_editable: false`.
  - A write then answers `conflict` "`.dune/packages.nix` was written by hand; edit it in the repo."
  - dune writes the working-tree file through the sandbox and runs `project.env.build`. It never commits: the change goes through the normal workflow (DESIGN §25) *(plan call)*.
- **The PWA keys overrides by agent name.** The wire keys them by agent id, as plan 5 rules, and the adapter maps the two. `maxWorking` is a string in the PWA and a `u32` on the wire: a value that is not a whole number from 1 to 64 is `bad_request` "Use a whole number from 1 to 64."

## 4. A2: the usable skeleton

A2 wires only what exists after plan 3 Task 11, so the owner can hold 1:1 conversations through the PWA *(ruling)*.

- **Live in A2:**
  - the transport (§1), the connection status and the `loads` registry;
  - `auth`, with the existing login;
  - `conversations`.

  Everything else stays on the local adapters. `VITE_DUNE_ADAPTER=live` selects this set at build time; the daemon-served build uses it.
- **A conversation is a projectless session.**
  - `list()` is `session.list` filtered to `project_id: null`, newest first.
  - `Conversation.agent` is `Session.engine` (`claude-code`, `codex`, `antigravity`, the PWA's ids).
- **`create(agent, body)` is synchronous.** It returns a provisional conversation (`new-<id>`) at once. The first `send` on it runs `session.start {profile_id, project_id: null, title, prompt: body}`, with the title being the first line cut at 60 characters, as the PWA does.
  - The provisional id then aliases the session id, so `/c/new-<id>` keeps working.
  - The alias is kept in local storage, so a reload keeps it too *(plan call: the URL is already open when the start returns)*.
- **The profile** is the oldest `engine.profile.list` entry of that engine. With none, the send rejects with `not_available` "No <engine name> profile yet. Create one with dune client (docs/install/devbox.md)." *(plan call: profile creation and engine logins have no screen until plan 6)*.
- **A failed start** leaves the provisional conversation with the owner's message and an error line saying why. The next send tries the start again.
- **`send(id, body)`:**
  - on a working session it is `session.steer`, else `session.prompt` (a closed session is revived by the daemon);
  - it resolves when the session leaves `working` after the send;
  - it rejects with the daemon's error.
- **Transcript to messages:**
  - a `user` item becomes the owner's message, at its `at`;
  - an `agent` item becomes the agent's message, at the `at` of the user item before it;
  - an `error` item becomes the agent's message `**Error:** <text>`;
  - a `permission` item becomes the agent's message `**Waiting for permission:** <title>`;
  - every other kind is not shown in a conversation.

  Message ids are `<session id>:<index>`, so a `session.item` at an existing index replaces its message.
- **The plan-2 real-engine check** (plan 2 Task 15 Step 7, with its carried-over items) is the owner's check of A2. It runs in the morning and blocks nothing *(ruling)*.

## 5. Pages whose engine comes later

ROADMAP §1: reads answer real data, often empty; writes without an engine answer `not_available`; nothing pretends to work *(ruling)*.

| Key | Read | Write | Engine in |
|---|---|---|---|
| `views:{p}` | `view.list` → `[]` | `view.option.set` → `not_available` "Views are not available yet." | B7 |
| `viewOptions:{view}` | `[]` | as above | B7 |
| `symbols:{p}` | `symbol.list` → `[]` | none | B5 |
| `limits` | `limits.list` → `[]` | none | B1 |
| `skills[:{p}]` | `skill.list` reads the real `SKILL.md` folders: global from `$HOME/.dune/skills` of the daemon user (`--skills-dir`, env `DUNE_SKILLS_DIR`), project ones from `.dune/skills/` through the sandbox; `name` and `description` from the frontmatter; every skill reads as enabled | `capability.set` → `not_available` "Skill settings are not available yet." | B3 |
| `mcp[:{p}]` | `mcp_server.list` → `[]` | `capability.set` → `not_available` "MCP servers are not available yet." | B4 |
| `stateMachines:{p}` | real: parsed on the client from the `machine` docs | none | now *(ruling: cheap, since the PWA parses them)* |

Each of these commands exists from plan 6, so the engine that fills it later changes no wire and no screen *(plan call)*.

## 6. The host file picker

*(Ruling.)* The picker lists only the owner's SSH keys folders, never all of `/home`. That is narrower than plan 4's `host.files`, which lists the daemon user's home freely.

- **The roots:**
  - `<daemon user's home>/.ssh`, when it exists;
  - `ServiceConfig::keys_dir` (`--keys-dir`, env `DUNE_KEYS_DIR`, unset by default).

  In Docker, the owner mounts his host's `~/.ssh` read-only at `/run/dune-keys` and sets `DUNE_KEYS_DIR=/run/dune-keys`.
- **`host.files` with no path** answers the home with only the roots as its entries, so `hostFiles.home()` + `/.ssh` stays the picker's start.
- **A path** is canonicalized, symlinks included. Outside every root it answers an empty list, the same as a path that is not a folder (the PWA's contract).
- **`machine.ssh.test` and `machine.ssh.add`** refuse key paths that do not resolve inside a root, with `bad_request` "Pick the key from your SSH keys folder." Plan 4 then copies the picked key into the data dir as before.

## 7. Ownership of `web/` and notes to the frontend

- **The integration owns** the adapters (`web/src/lib/adapters/**`), the three seam modules named in the sources, and the generated `web/src/lib/proto/` *(ruling)*. It never edits a component (`.svelte`), a route, or any other module under `web/`.
- **When a screen lacks a state the live data needs,** the integration files a note in `docs/frontend/integration-notes.md`: the screen, what is missing, and what the adapter does meanwhile. The notes A2 and plan 6 file are listed in their plans. Among them:
  - the conversation view has no state for a permission request or a session error;
  - the terminal code (`project/terminal/sessions.svelte.ts`) drives a demo shell directly, with no adapter seam. Plan 6 adds `adapters/terminals.ts`, and the screens switch to it on the frontend track;
  - the project settings' repository-folder picker should become a read-only path;
  - the service worker is still not registered;
  - a content security policy waits for SvelteKit's CSP mode.
- **Mocks** *(ruling, ROADMAP §3 rule 7)*. When an adapter's live version lands, its local version moves to `web/src/lib/adapters/fixtures/`, reduced to what tests and the design kit import. A production build uses the live adapters only. The local set stays reachable in `vite dev` only, with `VITE_DUNE_ADAPTER=local`, so the frontend track can still work without a daemon *(plan call)*.

## 8. Deploy

- **The daemon serves the PWA** from `ServiceConfig::web_dir` (`--web-dir`, env `DUNE_WEB_DIR`). Without it, only `/v1` answers. Serving a folder, not files embedded in the binary, keeps `cargo build` independent of `bun` *(plan call)*.
  - `/_app/immutable/*`: `Cache-Control: public, max-age=31536000, immutable`.
  - `index.html`, `service-worker.js`, `manifest.webmanifest`, `version.json` and the fallback page: `no-cache`.
  - Other files: `public, max-age=3600`.
  - **The fallback.** A path with no file extension that matches no file answers `index.html` (the static adapter's SPA fallback). A missing path with an extension is 404, so a stale service worker never caches HTML as a script.
  - A path under `/v1/` that no route serves is a JSON 404 `{"code":"not_available"}`, never the page.
  - Responses are compressed (br, then gzip) when the client accepts it, and precompressed `.br` and `.gz` files are used when present.
  - Static responses carry `X-Content-Type-Options: nosniff`, `Referrer-Policy: same-origin` and `X-Frame-Options: DENY`.
  - Static files use their own per-IP bucket (`DUNE_STATIC_RATE_BURST`, default 600; `DUNE_STATIC_RATE_PER_SEC`, default 100). A first load fetches dozens of chunks, which the API bucket (30, then 2/s) would refuse *(plan call: DESIGN §25.1's "a request bucket on every HTTP route but health" still holds)*.
- **The image.** A `web` stage, `oven/bun` pinned by digest like the other bases, runs `bun install --frozen-lockfile` and `VITE_DUNE_ADAPTER=live bun run build`. It copies `web/build` to `/usr/share/dune/web` and sets `DUNE_WEB_DIR` there.
- **The devbox** *(ruling: a real domain with TLS through a reverse proxy, never Tailscale Serve)*:
  - Caddy runs on the host, in front of the loopback port, with automatic HTTPS from Let's Encrypt;
  - `DUNE_ALLOWED_ORIGINS=https://<domain>`;
  - `DUNE_TRUSTED_PROXIES=172.30.42.1`, the gateway of the `dune` network;
  - `DUNE_BIND=127.0.0.1`, and no `DUNE_INSECURE_HTTP`.

  The recipe is `docs/install/devbox.md`. It names neither the host nor the domain: it uses `<devbox>` and `<domain>` *(plan call: Caddy over TLS in the daemon, since certificate renewal is Caddy's job)*.
- **The service worker** stays unregistered until the frontend track turns it on (its `vite.config.ts` has `register: false`). The daemon's headers are already right for it *(plan call: `vite.config.ts` is not an adapter)*.

## 9. Conflicts settled

1. **A2 builds on what exists, but needs two small daemon routes.** The ruling says A2 wires only what exists. Serving the PWA is in A2 by ruling. `GET /v1/auth/session` is added too, because a browser cannot see why a WebSocket upgrade failed (§1). Both are transport, not features *(plan call)*.
2. **Where A2's web code comes from.** The PWA's states sweep lives on `feature/frontend`, not on `feature/agent-services`. A2 works on `feature/usable-skeleton`, branched from `feature/agent-services` at plan 3 Task 11 and merged with `origin/feature/frontend` once the frontend track has pushed the sweep. It goes to `master` after plan 3 and the frontend branch *(plan call)*.
3. **`/compact` in the plan-2 check against "dune commands only".** The PWA never forwards engine slash commands (owner, 2026-12-26). The carried-over `/compact` item is checked with `dune client`, not the PWA *(plan call)*.
4. **Host files.** DESIGN §22 shows only `/work`, plan 4 lists the home, and the PWA browses `/home/owner`. Settled in §6: the SSH keys folders only *(ruling)*.
5. **Mocks against the frontend track's offline work.** Rule 7 reduces mocks to fixtures; the frontend track still iterates without a daemon. Settled in §7: fixtures, reachable in `vite dev` only.
6. **Terminals.** The stage A goal names terminals, but the PWA's terminal code has no adapter seam, and the integration may not edit it. Settled in §7: plan 6 builds the adapter, and the frontend note is a dependency of that part of the owner's check.
7. **`setup.save` is not `onboarding.claim`.** The gap inventory maps one to the other. In DESIGN §25.2, `onboarding.claim` is the setup-code claim of the owner password, which plan 6 does not touch. Settled in §3.5: `onboarding.save` *(plan call)*.
8. **`repoPath`** fights the sandboxed `/work` layout (gap row 41). Settled in §3.6: read-only.
9. **`engine` in a doc's history.** The trailer has no engine. Settled in §3.1: looked up in the roster.
