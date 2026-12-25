# App shell (frontend): design

Status: approved by the owner in conversation, 2026-12-24.
System design: `docs/DESIGN.md` §20 (Frontend), §25 (Projects), §25.1 (projects folder), §25.2 step 4 (engine logins).
Layout reference: mockup v9 (`docs/design/reference/main-screen-v9.html`).

## Intent

Onboarding is done. Next is the app itself, running: the shell the owner lives in after onboarding. It is the Discord-style layout of v9 (server rail, sidebar, center, right column), plus the screens around it that v9 does not draw: a Home for work outside any project, the three ways to get a project in (create, open, clone), and a settings page. It also adds the account sign-in that onboarding left out, because the same sign-in is needed to clone private repositories.

## Goals

### Server rail

- As in v9: Home on top, a separator, one square icon per project (red count, yellow working dot), a separator, "New project" (+).
- **Home replaces v9's "quick agents (no project)" icon** (owner approved): conversations without a project live in Home.
- **Settings**: a gear icon pinned to the bottom of the rail, always visible. Opens the settings page.

### Home (no project open)

- Sidebar: **Conversations**, the conversations without a project, newest first, grouped by date (Today, Yesterday, Previous 7 days, Older). Clicking one opens it in the center.
- Center, when no conversation is open: the dune logo, three quick tiles in a row (**New project**, **Open existing**, **Clone repository**), each with an icon, a title and a one-line description. Below them, a large chat input ("Ask anything…"), like an LLM chat app. Sending starts a new conversation without a project and opens it.
- A conversation without a project shows as a channel (v9 message style) with the same input at the bottom.

### Project open

The v9 main screen, **fully working** (owner), on local adapters with v9's sample content (club-device, dune, infra and their agents):

- **Sidebar**: project name, the **Inbox** tab with its one-line notifications, **Channels** with their task threads (and "N closed"), **Views**, **Docs**, **Project** tools. Clicking any entry opens it in the center; the active entry is highlighted.
- **Channel**: v9 messages (picture, name, time, body with mention chips), "seen by" line, tool call lines (green done, yellow running), approval cards inline (Approve / Open / Comment work: Approve marks it approved and clears the inbox item, Open opens the linked doc). Header with channel, thread and member count. Composer at the bottom: sending posts the owner's message; `@` opens a mention picker of the project's agents.
- **Threads**: open like a channel, with the breadcrumb `agents › thread`.
- **Inbox** open: pending items in the center, each with title, one-line summary and a link to its conversation. No approve or deny buttons (DESIGN §5).
- **Views** (§18.1): open in their own pane as a sandboxed iframe with sample content.
- **Docs**: open as rendered markdown (`markdown.css`) in the center; a plan that waits for approval shows an Approve bar.
- **Project tools**: **codegraph** opens a searchable symbol list (sample data); **skills** opens the skill list (name, scope, description); **machines** opens all machines, idle ones included.
- **Right column**: **Team** grouped by team with collapsible headers, lead first; each agent with picture and status square, name, current activity and machine. **Machines** in use with colored stats and the agents using them; one dim line for idle machines.
- **Hover card** on any agent picture: picture, name, role, engine and model, current activity, machine, memory size.
- **Rail**: red counts and yellow working dots come from the sample data and update when the owner clears an inbox item.

### Mobile

Like Discord on a phone (owner, with a screenshot):

- **First level**: the rail and the sidebar side by side, full screen.
- Tapping a conversation, channel, thread, view, doc or tool **pushes** the center as the next level (existing push transition and swipe back).
- In a channel, a header button opens **Team and Machines** as a further pushed level.
- New project, Open existing, Clone and Settings sections are pushed levels too; the file manager is a full-screen dialog.

### New project

- Centered screen, onboarding style, with the rail visible.
- Fields: **Name**; **Folder** (`/work/<slug of name>`, prefilled from the name, editable); **Description** (optional, short: the agent uses it to set up the project structure). Button **Create**.
- Validation: name required; folder must be under the projects root and must not exist yet.
- What a new project contains (DESIGN §25): an `#agents` channel and a default team (Pearl as lead plus one developer); the sidebar sections that have nothing yet show a dim "None yet" line.
- After creating: the project appears in the rail and opens on its channel.

### Open existing

- Opens on a **list of folders under the projects root that are not dune projects yet**, with a search field. Each row: folder name, detected language (logo), last commit (message and relative time) when it is a git repo, and an **Open** button.
- An **Open folder…** button opens a simple **built-in file manager** (a dialog): browse folders under the projects root only, breadcrumbs, sorting (name, modified), search within the current folder, **New folder**, and **Select** for the current folder. Files are shown dimmed and are not selectable.
- After opening: the project appears in the rail and opens on its channel.

### Clone repository

- Fields: **Repository URL** (https or ssh); **Folder** (`/work/<repo name>`, prefilled from the URL, editable); **Branch** (optional). Button **Clone**, then a progress bar with the current phase (counting, receiving, resolving) until done.
- **Credentials**: when the URL's host is github.com or a GitLab host and the matching tool (GitHub CLI, GitLab CLI) is not signed in, the screen shows a **Sign in to GitHub / GitLab** card above the Clone button, using the sign-in flow below. Public repos still clone without it; a clone that fails for authentication shows the sign-in card with the error.
- If the tool is not installed, the card offers to install it first (the same install as onboarding).
- After cloning: the project appears in the rail and opens on its channel.

### After create, open or clone

- `/init` is **not** run automatically (owner). The project channel shows a suggestion card: "Set up this project's environment" with a **Run /init** button. The owner can also type `/init` in the chat any time.
- In local mode, **Run /init** sends `/init` as the owner's message, hides the card, and the adapter posts a short simulated summary from an init agent (languages found, what it would add).

### Account sign-in (shared component)

- One sign-in flow used by onboarding and by clone, following the login adapter of §25.2 step 4: a card that shows the login link with **Open link**, the device code when there is one (with copy), a field to paste a code back when the tool needs it, and the state (waiting, signed in, failed with Retry). A **Use terminal** link opens the raw terminal fallback (a placeholder panel until task terminals exist).
- **Onboarding**: needs an account: Claude Code, Codex, Antigravity, GitHub CLI, GitLab CLI, AWS CLI, Google Cloud CLI, Cloudflare (wrangler); the catalog marks this per item. Agents show **Sign in to your account** on their card once installed, then **Signed in**. Tools are only chosen (not installed) in their step, so their sign-in lives on the **Done** summary: each chosen tool that needs an account shows a **Sign in** button there.
- **Tool install**: the setup adapter gains a tool install like the agent one (progress, failed, retry); clone uses it when the needed CLI is missing.
- The local adapter simulates it: a fake URL and device code, then signed in after a few seconds (or failed, for tests).

### Settings

- A page with sections on the left and content on the right: **Account**, **Agents**, **Tools & languages**, **Machines**, **Appearance**, **About**. Each section is an empty placeholder for now ("Coming soon"), except **About** (version) and **Account** (Sign out).
- One URL per section, so a section can be linked.
- Mobile: the section list is its own view; picking one pushes its content (the existing push transition).

## Non-goals

- Real backend calls: everything runs on local adapters (data in the browser), as the rest of the frontend.
- The Machines step of onboarding (owner: later).
- Settings content beyond the skeleton.
- Running `/init` for real, real git clones, real file system access.

## Approaches

- **Chosen: one route per screen inside a shared app layout.** A SvelteKit layout group holds the rail and decides the sidebar; Home, project, new, open, clone and settings are routes under it. Each screen has a URL (back button, reload and links work), the rail stays mounted, and screens transition with the existing pixel motion.
- Rejected: new/open/clone as modal dialogs over Home. The owner asked for screens, and a modal cannot hold the file manager dialog and the sign-in card comfortably.
- Rejected: one page that swaps panels by state. No URLs, no back button, hard to test per screen.

## Decisions

- **Types for conversations without a project**: the generated proto has none yet (its `Thread` needs a project). The frontend defines its own types in the adapter for now; they move to `dune-proto` when the daemon implements them (the live adapter is a stub until then).
- **Adapters** (all with a live stub and a local implementation, per `web/CLAUDE.md` §2): `projects` (list, create, open, clone with progress, the folder candidates for Open existing), `files` (list a folder under the root, make a folder), `conversations` (list and create conversations without a project, messages), `accounts` (sign-in state per engine or tool, start, input code, cancel). Names follow §25.2 where it names them (`engine.login.start|input|cancel`).
- **Projects root** shown as `/work` (the local adapter uses that path; live reads it from the daemon).
- **Copy**: English UI strings (DESIGN.md §5).
- Styling, motion, focus ring and type rules are those already in `web/CLAUDE.md`.

## Delivery

Three plans, in this order, each usable on its own:

1. **Shell**: app layout with the rail (Home, projects, New project, Settings), mobile levels, Home with conversations and the agent picker, settings skeleton.
2. **Project screen**: everything under "Project open".
3. **Getting projects in**: New project, Open existing with the file manager, Clone, the sign-in component (onboarding and clone), tool install, the `/init` card.

## Left to the builder

Exact copy and descriptions, icons from pixelarticons, spacing within v9 tokens, the sample conversations and folders in the local adapters, simulated timings, the URL scheme of each route.
