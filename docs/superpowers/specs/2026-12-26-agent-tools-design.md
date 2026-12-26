# Agent tools design

Status: draft, for the owner's review.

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

### Non-goals

- A general-purpose programming runtime. `script` is for short glue: about a minute, a few hundred calls.
- Replacing the engine's own built-in tools. These sit beside them.

### Anti-goals

- **A way around the guard.** A script that reaches what a direct call could not is a failure, even if the script itself works.
- **Invisible actions.** Every call a script makes shows in the transcript.

## 2. Tools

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
| `script` | plan 4 | `dune mcp` (plan 3), python3 in the core profile |
| `wait_for` | plan 4 | tasks for the task conditions, machines for `machine:` |
| `task_notify`, `task_wait` | plan 4 | PTY tasks, `run_task`, waking idle agents |
| `test_run`, `build` | plan 4 | `run_task` |
| `ask_owner`, `notify_owner` | frontend integration | inbox and push |
| symbol navigation | milestone 2 | the code index |
| `docs_lookup` | milestone 2 | the docs cache |
| `checkpoint`, `rollback` | milestone 2 | worktrees (plan 3) |
| context budget and hand-off | milestone 2 | memory injection |

## 5. Left to the builder

- The exact JSON schemas of each tool, following the MCP conventions in plan 3's `dune-mcp`.
- The regex dialect: Rust `regex` syntax, documented in each tool's description.
- How the `dune` Python module is generated, and where it lives: written into the sandbox at session start, under `/agent/.dune/`.
