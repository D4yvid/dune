# Agent tools design

Status: approved by the owner (2026-12-26).

## 1. Intent

The owner will run Claude, and other engines, inside dune. dune can give its agents tools that a bare engine lacks, because it owns the sandbox, the tasks, the machines and the inbox. This spec picks the tools that save an agent the most turns, context and mistakes. They come from what agents struggle with today:

- **One edit, many tool calls.** Agents make most edits through `bash` plus a short `python3` script. Each step is a separate tool call. Every intermediate output lands in the context. dune's own tools, such as search, tasks, memory and the owner's inbox, are not reachable from a script at all.
- **Waiting.** Agents poll or `sleep` while a build, a server or a deploy runs. Both burn turns and quota.
- **Output that buries the answer.** Long build and test logs bury the one line that matters.
- **Memory instead of fact.** Agents call library APIs from memory, and get the version wrong.

### Goals

- Fewer tool calls and less context for the same work.
- An agent can end its turn and be woken when something it waits for happens.
- No new privilege. Every tool runs as the agent, inside its sandbox, through the same guard and permission prompts as today.
- The same tools work for every engine, because they are served over dune's MCP server.
- **Breadth as well as power.** A strong model can do most of this through `script` alone. Agents on other engines and models may not know how, and any model is better at some tasks than others. So dune offers named tools for common jobs. Each has a clear contract and a description that teaches when to use it. `script` composes them, and does not replace them.
- **Readable shell.** Every command an agent runs is shown to the owner. So the preamble (§2.17) tells agents, explicitly, to use dune's tools instead of shell pipelines, and to keep any shell command short enough to read at a glance. The transcript also flags a shell command with more than one pipe, or more than three chained commands, so a drifting agent is easy to spot.

### Non-goals

- A general-purpose programming runtime. `script` is for short glue: about a minute, a few hundred calls.
- Replacing the engine's own built-in tools. These sit beside them.

### Anti-goals

- **A way around the guard.** A script that reaches what a direct call could not is a failure, even if the script itself works.
- **Invisible actions.** Every call a script makes shows in the transcript.

## 2. Tools

### 2.0 Short descriptions, with `tool_info` on demand

Each tool's full description and schema sit in the agent's context on every turn, whether it is used or not. With more than thirty tools, that wastes tokens. So dune discloses tools progressively.

- **What the engine sees.**
  - Every description is one line: what the tool does, and nothing about how. For example: `wait_for — block until a port, URL, file or task condition holds`.
  - Parameter schemas give names, types and required flags only. They carry no per-field descriptions and no examples.
- **`tool_info {name}`** returns the full manual for one tool:
  - the parameters with their meaning and defaults;
  - when to use it and when not to;
  - limits and error codes;
  - two or three examples.

  The first line of the system prompt's tool section says: "Tool descriptions are short. Call `tool_info` before first using a tool you have not used in this session."
- **Two tiers.**
  - **Core tools are listed from the start:** `script`, `edit`, `search`, `find_files`, `read_range`, `wait_for`, `task_notify`, `task_wait`, `test_run`, `build`, `ask_owner`, `tool_info` and `tool_search`.
  - **Extended tools stay unlisted:** `dune.code.*`, `proc`, `try`, `bisect`, `logs`, `secret_use`, `docs_lookup`, `checkpoint` and `second_opinion`. `tool_search {query}` finds them by name or purpose and returns their one-line descriptions.
  - **Enabling a tool.** `tool_enable {name}` adds an extended tool to the session's list, and the MCP server announces it with `notifications/tools/list_changed`.
  - **Engines that ignore that notification.** The tool can always be called through `script` as `dune.<name>(...)` instead.
- **Inside `script`.** `dune.help("wait_for")` returns the same text as `tool_info`, so a script can look a tool up without a separate tool call.
- **Budget.** The listed core tools, with their schemas, stay under about 1 500 tokens. A test in `dune-mcp` measures the serialised list and fails if it grows past the budget.
- **One source.** Each tool's manual is a Markdown file beside its code, and `tool_info` and `dune.help` serve it. The one-line description is that file's first line, so the short and long forms cannot drift apart.

### 2.1 `script`: many tool calls in one

The agent sends a short Python program. dune's tools are functions in a `dune` module. Only what the program prints comes back to the agent.

```python
import dune, re

hits = dune.search(r"spawn_holder\(", glob="crates/**/*.rs")
for hit in hits:
    text = dune.read_range(hit.path, hit.line - 3, hit.line + 3)
    if "unwrap()" in text:
        print(f"{hit.path}:{hit.line}")
```

- **Language.** Python 3. This is what agents already write for edits, and it has `re`, `json`, `pathlib` and `difflib` built in.
  - It runs as `python3 -I -S`, started by `dune mcp` inside the agent's sandbox.
  - The interpreter comes from the image's core profile.
- **Bridge.** The `dune` module is generated from the MCP tool schemas.
  - Each function sends a JSON-RPC request over an inherited pipe (fd 3) to its own `dune mcp`.
  - `dune mcp` runs the real tool and returns the result as a Python object.
  - Async is not needed: calls are sequential, and `dune.parallel(...)` runs read-only calls together.
- **What the script can touch.** Exactly what the agent can, and no more, because it runs in the same sandbox:
  - files in its worktree, `/agent/scratchpad` and network access;
  - everything else only through `dune.*`.
- **Guard and permissions.** Each `dune.*` call goes through the same command guard and permission prompts as a direct tool call. If a call needs the owner's approval, the script blocks on that call until the answer comes, or until the script's time limit.
- **Limits, enforced by `dune mcp`:**
  - 60 s of wall time;
  - 200 `dune.*` calls;
  - 64 KiB of printed output, with the tail kept and a note that output was cut;
  - 1 GiB of memory, set with `prlimit`.

  The agent may ask for up to 10 minutes and 1000 calls. A limit hit kills the process group and returns what was printed, plus the reason.
- **Transcript.** The transcript shows the script, then each inner call (tool, arguments, result size, duration), then the printed output. The UI folds the inner calls under the script.
- **Errors.**
  - An uncaught exception returns its traceback, with the line in the script.
  - A failed `dune.*` call raises `dune.ToolError` with the tool's error code and message, so the script can catch it.

#### 2.1.0 Script files: where scripts live

An inline script is fine for a few lines. Anything longer belongs in a file, so that it is never squeezed into a command line. A command line forces layers of quoting, such as `'"'"'`, and a wall of flags that neither the owner nor the agent can read. Two folders hold script files:

| Folder | Lives in | For | Committed |
|---|---|---|---|
| `/agent/scripts/` | the agent's own folder, outside the repo, kept across sessions | one-off and personal scripts: a migration helper, a log digger, a repro | no |
| `.dune/scripts/` | the project repo | scripts worth sharing with other agents and the owner: release steps, data fixes, codegen checks | yes, through the normal review and merge |

- **Running a file.** `script {file, args?}` runs a file from either folder with the same sandbox, bridge and limits as inline code. `args` is a JSON list, passed as `sys.argv`, so no argument goes through a shell.
- **The header.** Each file starts with a docstring of one to three lines saying what it does and how to call it. `script list` shows the files in both folders with those lines, so an agent finds an existing script before writing a new one.
- **Promotion.** An agent that writes a personal script it expects to reuse can propose it for `.dune/scripts/` through `ask_owner`, or simply in its next commit, where it gets reviewed like any code.
- **The project's own `scripts/` folder** (build, verify, release) belongs to the project, and agents edit it only as normal project work. dune keeps its agent scripts in `.dune/scripts/`, so the two never mix.
- **No quoting layers, ever.** Inline `script` code travels as a JSON string straight to Python, with no shell in between. A file takes its arguments as a list. So no agent ever needs nested quotes. The preamble rule (§2.17) says so.

#### 2.1.1 Edit helpers

Most code edits an agent makes today are a `python3 - <<'EOF'` heredoc. The real transcripts behind this spec show five shapes, again and again:

1. read a file, `s.replace(old, new)`, write it back;
2. slice around `s.index(anchor)` to insert text;
3. `re.sub` across a file, sometimes in a loop over names;
4. load a JSON or TOML config, change a key, dump it back;
5. a `glob` loop that scans or rewrites many files.

Each one is then followed by a format and verify run. The shapes have two traps:
- **`str.replace` fails silently.** If `old` is not there, nothing changes and the script still "succeeds". The agent only learns this from a later test failure.
- **A dump reformats the whole file.** A JSON dump drops the file's indentation and its final newline.

The `dune.edit` module turns these shapes into checked calls.

- **Atomic writes.** Every call writes all of its edits, or none of them.
- **Visible diffs.** Every call returns, and records in the transcript, a unified diff of what changed.
- **Loud failures.** A call that finds nothing to change raises `dune.EditError`. The error names the closest match it did find, with the line number and a short diff against `old`, so the agent can fix the anchor without re-reading the file.

| Helper | What it does |
|---|---|
| `replace(path, old, new, count=1)` | `old` must occur exactly `count` times (`count=None`: at least once) |
| `insert(path, text, after=..., before=...)` | inserts next to an anchor that must occur once |
| `regex(path, pattern, repl, expect=1)` | `re.sub` that raises unless it made `expect` replacements (`expect=None`: any number ≥ 1) |
| `config(path)` | a context manager over JSON, TOML or YAML that keeps indentation, key order and the final newline; comments too, for TOML and YAML |
| `files(glob)` | the matching paths, minus ignored and generated files |
| `batch()` | groups several helpers into one atomic change: if any fails, no file is touched |
| `preview()` | like `batch()`, but returns the diff and writes nothing |

Examples, rewritten from heredocs in the transcripts:

```python
from dune import edit

# 1. A checked replace, instead of a silent one.
edit.replace("src/lib/components/Avatar.svelte",
             'size = "md"', 'size = "sm"')

# 2. Insert after an anchor, instead of index slicing.
edit.insert("src/lib/adapters/index.ts",
            'export * from "./machines";\n',
            after='export * from "./agents";\n')

# 3. A rename across files, in one atomic step.
with edit.batch():
    for path in edit.files("src/routes/onboarding/**/*.svelte"):
        edit.regex(path, r"\bstate\b(?!\()", "flow", expect=None)

# 4. A config change that keeps the file's formatting.
with edit.config("biome.json") as biome:
    biome["files"]["includes"].append("!!**/*.svg")

# 5. Edit, then check, in the same script.
edit.replace("crates/dune-launcher/src/gitargs.rs",
             '"gc.auto=0",', '"gc.auto=0",\n    "-c", "maintenance.auto=false",')
result = dune.build()
print(result.diagnostics or "build clean")
```

Two smaller rules:
- `edit.*` paths are relative to the worktree root, and a path that leaves it is refused.
- Generated files, such as the committed TS types or `Cargo.lock`, can be edited, but the result notes that the file is generated.

#### 2.1.2 Code-aware edits: symbols, structure and refactorings

Text edits break on large changes, such as renaming a type used in 40 files, changing a function's signature and every call, or folding three copies of a block into one function. `dune.code` works on the code's structure instead of its text. It uses two engines, each for what it does well:

- **Tree-sitter** parses every file the project uses, and does it fast and locally. It finds nodes such as functions, impls, call sites and imports, and it edits by node. It does not know which `save` a name refers to.
- **The language server.** `dune mcp` starts the project's LSP lazily, one per language, and keeps it while the session lives. It is the only engine that resolves names across files, so it does renames, references, moves and signature changes.
  - The servers: rust-analyzer, typescript-language-server, pyright, gopls and others.
  - Each runs inside the agent's sandbox, from the project's toolchain profile.

A call says which engine answered. When no LSP is available, symbol calls fall back to tree-sitter with name matching. The result is then marked `syntactic`, and a rename becomes a `preview()` unless the agent passes `confirm=True`.

| Helper | Engine | What it does |
|---|---|---|
| `rename(symbol, new)` | LSP | renames a symbol everywhere: definition, uses, imports, re-exports and doc links |
| `references(symbol)` | LSP | every use, with `file:line` and the enclosing function |
| `signature(symbol, params=..., returns=...)` | LSP and tree-sitter | changes a function's parameters and rewrites every call. A new parameter needs a `default` expression for existing callers |
| `move(symbol, to=path)` | LSP | moves an item to another module and fixes imports and visibility |
| `extract(path, lines, name)` | LSP code action, or tree-sitter | pulls a block into a new function, with the captured variables as parameters |
| `inline(symbol)` | LSP code action | replaces the uses with the body and removes the item |
| `node(symbol)` | tree-sitter | the exact source of an item (`node("Spawner::delete_session")`), and `.replace(text)` to swap only that node |
| `find(pattern, lang=...)` | tree-sitter (ast-grep syntax) | structural search with metavariables, such as `$X.unwrap()` |
| `rewrite(pattern, template, lang=...)` | tree-sitter (ast-grep syntax) | structural replace, such as `$X.expect($M)` → `$X.context($M)?` |
| `duplicates(paths=..., min_tokens=50)` | tree-sitter | clone detection; see below |
| `actions(path, line)` and `apply(action)` | LSP | lists and applies the server's code actions: quick fixes, "add missing match arms", "organise imports" |

Every helper has the same contract as `dune.edit`:
- it is atomic, so a rename that cannot rewrite one file rewrites none;
- it returns a diff;
- it supports `preview()` and `batch()`;
- it raises with a precise reason, for example an ambiguous symbol together with the candidates, or the LSP's refusal message.

A symbol is named by its path (`dune_launcher::worktrees::GitRun`, `TokenStore.save`), by a `code-reference` directive, or by `file:line:col`.

**Duplicate detection.**
- `duplicates()` hashes normalised tree-sitter subtrees. Identifiers and literals are abstracted, so renamed copies still match.
- It reports clone groups, each with its locations, its size in tokens and a similarity score. Exact clones are type 1, and clones with renamed names are type 2.
- It agrees with the project's existing gate (jscpd, in dune's own `verify.sh`) on exact clones, and also finds the renamed ones that gate misses.
- For each group, it can suggest an `extract` that would fold the copies into one function, and run it if asked.

**Examples:**

```python
from dune import code

# Rename a trait method everywhere, through rust-analyzer.
code.rename("dune_launcher::worktrees::GitRun::info_attributes", "read_info_attributes")

# Add a parameter and update every caller in one step.
code.signature("dune_daemon::agents::Spawner::delete_session",
               params=["session: &str", "project: Option<&str>", "base: Option<&str>",
                       "keep_branch: bool"],
               default={"keep_branch": "false"})

# A structural rewrite that text replacement cannot do safely.
with code.batch():
    code.rewrite("$X.unwrap()", "$X?", lang="rust",
                 within=code.files("crates/*/src/**/*.rs"), unless_inside="#[cfg(test)]")

# Find copy-paste, then fold the largest group.
groups = code.duplicates(paths=["crates/dune-launcher/src"], min_tokens=60)
for g in groups[:3]:
    print(g.size, [f"{l.path}:{l.start}" for l in g.locations])
code.extract_duplicates(groups[0], name="run_guarded")
```

**Cost and limits.**
- The LSPs start on first use and are shared by all scripts and tool calls of a session.
- rust-analyzer's first index of a large workspace can take a minute. The first call waits for it, with a progress note, and later calls are fast.
- Memory comes out of the session's budget.

### 2.2 `wait_for`: block until a condition holds

`wait_for` lets an agent wait for a condition without polling.

```json
{ "until": { "http": "http://localhost:8080/health", "status": 200 }, "timeout": "5m" }
```

Conditions:

| Kind | Holds when |
|---|---|
| `port` | `host:port` accepts a TCP connection |
| `http` | a GET answers with the status, and optionally a body that matches a regex |
| `file` | a path exists, optionally with content that matches a regex |
| `task_line` | a task's output has a line that matches a regex (same rule as `task_notify`) |
| `task_exit` | a task has ended, optionally with a given code |
| `quiet` | a task has written nothing for N seconds |

- `all` and `any` combine conditions.
- **Timeout.** The default is 5 minutes and the most is 30.
- **Probing.** Probes start at 250 ms and back off to 5 s. Task conditions are event-driven, not polled.
- **Result.** What held, the matched line or response excerpt, and the elapsed time.
  - On timeout: the last observation of each condition, such as connection refused, status 502, or the last 20 lines of the task.
- **Where it probes.** Probes run inside the agent's sandbox, so they see the network the agent sees.
  - On a machine (plan 4), `wait_for` takes `machine:` and the probe runs on that node.
- **Not the same as `task_wait`.** `wait_for` blocks the current turn. For long waits the agent should end its turn and use `task_notify` (§2.3).

### 2.3 `task_notify` and `task_wait`

These tools need the PTY tasks and `run_task` from plan 4.

- **`task_notify`** registers rules on a task the agent runs.
  - Rule kinds: `line` (regex), `exit` (optional code) and `quiet` (N seconds).
  - A rule fires `once` or `every` time.
  - Several rules can be registered on one task.
  - A notification carries the rule, the matched line and 5 lines of context.
  - **On an idle agent, a notification starts a new turn and wakes it** (the owner's decision). The agent can then end its turn and let the build run.
  - During a turn, the notification joins that turn as a steer.
  - Rules end with the task, or with `task_notify {cancel}`.
- **`task_wait`** blocks the turn until a rule fires or the task ends.
  - The timeout defaults to 15 minutes, with a maximum of 60.
  - On timeout it returns the last 40 lines.
  - It equals `wait_for` with task conditions, kept as its own name because agents look for it.

### 2.4 Structured test and build results

- **`test_run {command?, only_failed?}`** runs the project's test command as a task. The default comes from `.dune/rules.md` or the detected toolchain. It returns:
  - counts: passed, failed and skipped;
  - per failure: the test name, the first error, `file:line`, and 20 lines of output;
  - `flaky_suspects`: tests that failed here but passed in an earlier run of the same tree (same commit, no dirty files). dune keeps the last 20 results per project.

  `only_failed` reruns only the last failures.
- **`build {command?}`** returns compiler diagnostics, deduplicated and capped at 50. Each has severity, code, message, `file:line:col` and the suggested fix, if any.
  - Parsers: cargo `--message-format=json`, `tsc --pretty false`, ESLint JSON, and `go vet -json`.
  - Otherwise it falls back to the last 200 lines.

### 2.5 Symbol navigation

`find_symbol`, `references`, `callers` and `outline` return small, exact answers instead of grep output plus whole files. They need the code index (tree-sitter) that the Symbols view also needs. Their results use the `code-reference` directive shape (DESIGN §11.9).

### 2.6 `docs_lookup`

`docs_lookup {item}` returns the docs of a library item at the exact version the project pins:
- `Cargo.lock`: rustdoc JSON, built once per version and cached;
- `package.json` lock files: the published `.d.ts` and README;
- `go.sum`: `go doc`.

Results are capped at 8 KiB.

### 2.7 `checkpoint` and `rollback`

- `checkpoint {label}` snapshots the worktree. It includes untracked files and leaves out ignored ones. The snapshot is a commit under `refs/dune/checkpoints/<session>/<n>`, with the branch and the index left as they were.
- `rollback {label}` restores that snapshot.
- Checkpoints die with the session.

### 2.8 `ask_owner` and `notify_owner`

- **`ask_owner {question, options[]}`** posts to the owner's inbox with a push notification.
  - The asking tool call blocks only that agent's turn.
  - Other agents keep working.
  - The answer returns as the tool result.
  - If the agent's turn ends first, the answer wakes it, the same way as `task_notify`.
- **`notify_owner {text, level}`** posts without blocking.

### 2.9 Context budget

- `context_budget` returns the tokens used, the limit and the distance to compaction.
- Before dune compacts a session, it sends the agent a turn asking it to write a hand-off note to `/agent/scratchpad/handoff.md`. The note is put back in the agent's context after compaction, together with the memory index.

### 2.10 `proc`: the agent's own processes

- `proc list` shows the tree of processes the agent started (its tasks, scripts and their children). Each entry has the pid, the command, its age, CPU, memory and state: running, sleeping, zombie or stopped.
- `proc stacks {pid}` returns the thread stacks of a stuck process. It uses `eu-stack` from the core profile, inside the sandbox.
- `proc kill {pid, signal?}` signals a process of the agent's own, through a pidfd, so a reused pid is never hit. It refuses anything outside the agent's tree.
- **Why it exists.** Agents that hunt hangs and orphans today use `pgrep`, `ps` and `kill` by hand, and risk aiming at the wrong process.

### 2.11 `try`: a throwaway copy of the worktree

- `try {command, timeout?}` runs a command in an overlay over the worktree: the worktree is the read-only lower layer, and a temporary folder is the upper one. Nothing it writes reaches the real tree.
- The result holds:
  - the command's exit and its output tail;
  - the diff of what it changed in the overlay;
  - a token for `try_apply {token}`, which applies that diff to the worktree, atomically and only if the tree has not changed in between.
- **Uses.**
  - A dependency bump: run `cargo update -p x && cargo test`.
  - A destructive script.
  - "What breaks if I delete this module?"
- **Where it runs.** The overlay is built by bwrap inside the agent's sandbox, so the copy costs nothing until the command writes.

### 2.12 `bisect`

- `bisect {good, bad?, test}` runs `git bisect` in a throwaway worktree, using `test` as the judge: exit 0 is good, 125 is skip, any other code is bad.
- It returns the first bad commit, with its message, its diff stat and the test output at that commit.
- It runs as a task, so `task_notify` can wake the agent when it finishes.

### 2.13 `second_opinion`

- `second_opinion {diff?, question, budget?}` asks a reviewer with a fresh context about a diff (the default is the session's changes since its base) or a question.
- The reviewer is a roster agent with the reviewer role, on the engine that role's profile names. It is read-only and has its own budget in tokens and time.
- It returns findings ranked by severity, each with `file:line`.
- It costs the project's quota, so the tool's description says when it is worth it: security-sensitive code, concurrency, and changes that are large or hard to undo.

### 2.14 `logs`

- `logs search {query, scope?, since?}` searches across:
  - task outputs;
  - session holder logs;
  - script transcripts;
  - past test runs (§2.4).

  It returns hits with their source, their time and a few lines of context.
- `logs runs {test}` gives a test's history: pass, fail, duration and commit. That answers "did this test hang before, and when?".
- It covers only the agent's project. Retention follows the task output retention.

### 2.15 `secret_use`

- `secret_use {name, as_env, task}` injects one of the owner's stored secrets as an environment variable into a task. The agent never sees the value.
- The task's output is filtered, so the value shows as `«secret:name»` if it is ever printed.
- **Rules.**
  - A project allows a secret by name, and every use is logged with the agent and the task.
  - Using a secret the project does not allow asks the owner first, through the permission prompt.
- **Uses.** Deploys and API calls that need a token, without the token entering the transcript.

### 2.16 Future: `ui_check` and display-backed tools

This is not part of these milestones.
- **The plan.** dune will later run a display server (X11 or Wayland) for the agents. That will allow headless browsers, Android emulators and VMs, so agents can develop and check graphical and mobile apps.
- **The tool.** `ui_check {url or app, actions}` will then drive the app (click, type, scroll) and return a screenshot, console errors and accessibility findings.
- **Until then.** Agents use the frontend's own test tools, such as Playwright, through tasks.

### 2.17 The session preamble: what an agent must never forget

dune sends every agent a short preamble at the start of each session and again after each compaction. It holds only what the agent needs so that it does not forget who it is and how it works here. Everything else is a pointer the agent can follow, never pasted content.

The same text is sent both times, built fresh from current state. Its parts, in order:

1. **Identity.**
   - The agent's name, its id (`ag_…`), its role and its description as the owner wrote it.
   - The engine and model it runs on.
   - The project, and the work item or task it is assigned, if any.
2. **How dune works**, as fixed rules of a few lines each:
   - it works in its own worktree on `dune/<session>`, and green work is merged into the feature branch;
   - every commit carries the `Agent-used: <Name> <ProjectID:AgentID>` trailer;
   - messages are markdown with directives: an agent is mentioned as `{!@agent(id: …, name: …)!}`, and a code symbol is cited as `{!@code-reference(…)!}`, never as a code span;
   - "Tool descriptions are short. Call `tool_info` before first using a tool you have not used in this session.";
   - for a long wait, end the turn and use `task_notify`, because a notification wakes it;
   - when blocked on a decision, use `ask_owner`; do not guess;
   - shell commands are simple and readable by the owner. The rule reads, verbatim: "Prefer dune's tools to shell pipelines. Use `search` instead of `grep`, `read_range` instead of `head`, `tail` or `sed -n`, `find_files` instead of `find`, `edit` instead of `sed -i`, `wait_for` instead of sleep loops, and `script` when you need several steps. A shell command does one thing: at most one pipe, no long chains of `&&`, `;` or `$(…)`, and no walls of flags. If a command needs explaining, it should be a script. Anything over about ten lines goes in a file in `/agent/scripts/`, or `.dune/scripts/` if others will reuse it, and runs with `script {file}`. Never nest quotes: if a command would need `'"'"'` or escaped quotes inside quotes, write a file instead."
3. **Project rules.**
   - The first 40 lines of `.dune/rules.md`, cut at a heading boundary, plus its path for the rest.
   - Role-specific rules from `.dune/rules.d/<role>.md` in the same way.
4. **Memory.**
   - The project's `MEMORY.index.md` and the agent's own `MEMORY.index.md`, each capped at 150 lines (agent memory spec).
   - The paths `/agent/memory/` and `/agent/project-memory/`.
5. **After a compaction only:**
   - the agent's hand-off note (`/agent/scratchpad/handoff.md`, §2.9);
   - the `task_notify` rules still registered;
   - `ask_owner` questions still waiting;
   - the tasks it started that still run, each with its id and command.

**Rules for the preamble itself:**
- **Budget: 3 000 tokens, checked mechanically.**
  - **Counting.** Every time dune builds a preamble, it counts the tokens with the agent's engine's own tokenizer:
    - the provider's token-count endpoint, or a local tokenizer where one ships with the engine;
    - otherwise, a conservative estimate of one token per 3 bytes.

    It records the total and the count for each part.
  - **Over budget: the owner decides.** dune does not cut anything on its own. It posts one inbox item to the owner, with a push notification, saying:
    - which agent, and the total (for example "Mark's preamble is 4 120 tokens, the budget is 3 000");
    - the parts, largest first, with their token counts. For example: project `MEMORY.index.md` 1 650, `.dune/rules.md` excerpt 980, Mark's `MEMORY.index.md` 720;
    - what each part can lose: index entries that are long, duplicated or not used for a long time, and rule sections already covered by role rules.
  - **The owner's three answers:**
    - **Optimize.** A short maintenance turn, by the agent itself or by the project's memory curator once milestone 2 has one, rewrites the oversized parts. It condenses index lines, merges duplicates and moves detail from the index into the memory files. It shows the diff for the owner to approve, as with any memory change.
    - **Keep as is.** Raises this agent's budget to the current size, rounded up to the next 500. The next warning comes only if the preamble grows past that.
    - **Ask later.** Asks again in 24 hours.
  - **While no answer has come,** the preamble is sent in full, so the agent loses nothing.
  - **Hard ceiling of 8 000 tokens.** Past it, dune shortens the project rules excerpt first, then the memory indexes (oldest entries first). It never drops identity or how dune works. It notes what it cut, both in the preamble and in the inbox item.
  - **One warning per cause.** The warning is not repeated for each session of the same agent: it repeats only after the preamble changes.
- **Placement.** It is the first context the engine receives. Engines with a system prompt slot get it there; others get it as the first user turn. After compaction it is re-sent through the same path used for the memory index today.
- **One source.**
  - The fixed rules live in one versioned template in `dune-core`. Tests render it for a sample agent against a golden file, so any change to what agents are told shows up in review.
  - The other parts are read from their files at send time.
- **Visible to the owner.** The session view can show the exact preamble an agent received, at start and after each compaction.

## 3. Approaches considered for `script`

1. **Python in the sandbox, with a pipe bridge** (chosen).
   - It uses the interpreter the image already has.
   - Agents already write Python fluently.
   - The sandbox gives isolation for free.
   - The cost is a Python process per script, about 30 ms to start.
2. **JavaScript embedded in `dune mcp` (QuickJS through `rquickjs`).**
   - Tighter control: no file system unless granted, and exact memory limits.
   - Agents write less of it for edits, and it adds a JS engine to the binary.
3. **Code Mode over the engine's own tools.**
   - Only some engines have it, and it can't call dune's tools.

Python wins because it matches how agents already work, and because the sandbox, not the interpreter, is the security boundary.

## 4. Where each tool lands

| Tool | Milestone and plan | Needs |
|---|---|---|
| `script` and `dune.edit` | plan 4 | `dune mcp` (plan 3), python3 in the core profile |
| `dune.code`: tree-sitter (`node`, `find`, `rewrite`, `duplicates`) | milestone 2 | the code index |
| `dune.code`: LSP (`rename`, `references`, `signature`, `move`, `extract`, `inline`, `actions`) | milestone 2 | LSP servers in the toolchain profiles |
| `wait_for` | plan 4 | tasks for the task conditions, machines for `machine:` |
| `task_notify`, `task_wait` | plan 4 | PTY tasks, `run_task`, waking idle agents |
| `test_run`, `build` | plan 4 | `run_task` |
| `proc`, `try`, `bisect`, `logs` | plan 4 | tasks, pidfd, the overlay in the sandbox |
| `secret_use` | plan 4 | secrets store (already in core), task env |
| `second_opinion` | milestone 2 | roster agents and roles |
| `ui_check` and display-backed tools | future | a display server, emulators and VMs |
| `ask_owner`, `notify_owner` | frontend integration | inbox and push |
| symbol navigation | milestone 2 | the code index |
| `docs_lookup` | milestone 2 | the docs cache |
| `checkpoint`, `rollback` | milestone 2 | worktrees (plan 3) |
| context budget and hand-off | milestone 2 | memory injection |
| session preamble (§2.17) | milestone 2, with a first cut (identity, how dune works, rules, tool_info) at the frontend integration | the harness instructions, memory injection |

## 5. Left to the builder

- The exact JSON schemas of each tool, following the MCP conventions in plan 3's `dune-mcp`.
- The regex dialect: Rust `regex` syntax, documented in each tool's description.
- How the `dune` Python module is generated, and where it lives: written into the sandbox at session start, under `/agent/.dune/`.
