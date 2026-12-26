# Machines and agent task tools: design details

Status: written for plan 4 while the owner was away (2026-12-27). Every call here is the builder's, marked *(plan call)*, and open to the owner's correction.

Sources: DESIGN §13 and §13.1 as reworked on `feature/frontend`, core spec §3, §4, §5 and §7, the agent tools spec §2.1–§2.4, and the PWA adapters `machine-join.ts`, `machine-settings.ts` and `machine-usage.ts` plus the terminal code under `web/src/lib/project/terminal/`. This file fills only the gaps those sources leave, so plan 4 can argue from something written.

## 1. One runner for every terminal

Every PTY in dune, whatever starts it, is a **task run** hosted by one detached process, `dune task-run`. It owns the PTY master, journals the raw bytes, and serves a Unix socket. Its placement depends on where the run happens:

| Where | Who starts `dune task-run` | As which user | The command runs |
|---|---|---|---|
| the devbox (agent runs and owner shells) | the launcher (`SpawnTask` op), or the direct spawner in dev mode | the agent user, outside bwrap, like a holder | inside the session's (or project's) bubblewrap sandbox, on the PTY slave |
| a node machine | `dune node` | the node's user | unsandboxed, in a checkout of the run's code |
| an SSH target | the daemon | the daemon user (the only one with the key) | `ssh -tt` (or `-T` with the PTY setting off) to the target |

- **Owner shells on the devbox run as the agent user inside the project's sandbox** *(plan call)*. A browser session never gets the daemon's own user, which can read dune's database and keys. The owner sees exactly what an agent of that project sees.
- **The daemon mirrors every run** *(plan call)*. It follows each live run through its host (the runner socket, or the node connection) and writes its own copy, raw journal plus the ANSI-stripped text, under `<data dir>/tasks/<run>/`. The runner's own journal is only a buffer for the time the daemon or the node connection is down. On reconnect the daemon resumes from its mirror's byte offset, so nothing is lost or doubled. Search, rules, replay, retention and the machine history then work the same for all three placements, and survive a node that goes away.
- **Journal format.** Raw bytes go in 8 MiB segments (`raw.000`, `raw.001`, …), each record `u64 BE ms since start, u32 BE length, bytes`. Offsets are absolute byte counts into the stream. A run keeps at most 64 MiB of raw segments: the oldest segment is dropped and the run is marked `truncated`. The text copy is one line per output line, after ANSI stripping, with a carriage return keeping only what follows it (a progress bar leaves its last state).
- **Retention:** the newest 50 runs or 7 days per project, whichever keeps more, both configurable (moe ADR 0116). Rows stay; the files go, and the row says `truncated`.
- **Size.** Agent runs use a fixed 160×48 PTY. Owner shells follow the viewer (`terminal.resize`), on every machine kind *(plan call: a shell tab fills its pane in the PWA)*. On an SSH target, agent runs follow the viewer only when "resize the terminal with the viewer" is on.

## 2. Joining a node

- **The command.** `machine.join.command {platform}` returns `curl -fsSL <public url>/v1/join | sh -s -- --token <token>`. `<public url>` is `--public-url` (`DUNE_PUBLIC_URL`), or else the `Origin` of the asking connection, which is the URL the owner opened *(plan call)*. Windows answers `not_available` until a Windows node exists.
- **The token.** 32 random bytes in hex, stored as a SHA-256 hash, valid 15 minutes, used once. Only one join token lives at a time: asking for a command replaces the previous one *(plan call: the screen shows one command)*.
- **The script** (`GET /v1/join`, public, no secrets in it) checks `uname`, refuses anything but Linux x86-64 and aarch64 with a readable line, downloads `GET /v1/node/dune?target=linux-<arch>` with the token as a bearer, checks the SHA-256 the script names, installs the binary at `~/.local/share/dune-node/bin/dune`, then runs `dune node join --url <url> --token <token>`.
- **Binaries.** The daemon serves its own binary for its own target, and other Linux targets from `--node-binaries <dir>` (`dune-linux-x86_64`, `dune-linux-aarch64`) when present *(plan call: macOS and Windows nodes need builds dune does not make yet; AGENTS.md rule 13 names Linux only)*.
- **The handshake.** `dune node join` dials `wss://<url>/v1/node` (or `ws://` for a plain `http://` URL) and sends `{"v":1,"join":{token, hostname, os, arch, version, sha256}}`. The daemon checks the token, then publishes `machine.join.pending` with the address it saw. The node waits, printing that the owner must approve it on the dune screen.
- **Approval.** `machine.join.approve {pending_id}` creates the machine (kind `node`, id a slug of the host name) and sends the node a fresh node secret over the same socket. The node writes `~/.config/dune-node/node.json` (mode 0600: url, machine id, secret) and from then on dials with `{"v":1,"auth":{machine_id, secret}}`. A pending node that hangs up, or whose token expires, is dropped and `machine.join.done` says so.
- **Service.** `dune node join` installs a systemd user unit running `dune node run` when `systemctl --user` works, and prints the `loginctl enable-linger` hint. Otherwise it starts `dune node run` with `nohup` and says it will not survive a reboot. `--no-service` skips both (the Docker smoke uses it).
- **Upgrades.** At each connect the node sends its binary's SHA-256. When the daemon serves a different binary for that target, it streams it over the connection; the node checks the hash, renames it into place and re-execs itself. Runs keep going, because each one is its own `dune task-run` process.
- **Uninstall.** `machine.remove` on a node that is online tells it to cancel its runs, remove its unit, binary, credential and caches, and exit. An offline node is removed from dune and its secret no longer works.

The node connection carries JSON text frames for requests and replies (`{"id":N,"op":…}`, versioned with `NODE_PROTOCOL = 1`, unknown fields ignored) and the binary stream frame of AGENTS.md rule 9 for run output, code bundles and upgrades. The node always dials in; the daemon never opens a connection to a node, and no SSH is involved (DESIGN §13).

## 3. Code on other machines

- **Nodes get a git bundle over their own connection** *(plan call: DESIGN's "parentless commit over git+ssh" predates the rule that only the main daemon opens SSH, and a joined node may have no SSH server at all)*. The launcher op `BundleWork` snapshots the session's worktree, uncommitted files included, as a parentless commit under `refs/dune/runs/<run>`, through a temporary index, and writes a bundle. It runs as the agent inside the project sandbox, because `git add` runs the repo's clean filters. The node unbundles into `~/.cache/dune/repos/<project>.git` and checks the commit out into `~/.cache/dune/runs/<project>/<run>`. It keeps the newest 10 checkouts per project.
- **Package sets on nodes.** When the node has Nix and the bundle has `.dune/packages.nix`, the node builds it with dune's pinned nixpkgs (the plan 3 build expression) before the run, cached by the file's hash, and puts its `bin` first on `PATH`. "Sync packages" (`machine.sync`) installs the core packages into the node user's Nix profile and prebuilds the package set of every project that allows the node. A node without Nix answers `not_available` to `machine.sync`.
- **SSH targets get no code** *(plan call)*. They run commands only: `remote_exec`, and declared tasks marked `sync = false`. A declared task that needs code is refused there with a readable message.

## 4. Access

- **Each project has one access level per machine:** `off`, `tasks` (declared tasks only), `shell` (declared tasks and `remote_exec`) or `ask` (both, and the owner approves each use).
- **A machine with no row for a project gets its kind's default** *(plan call, settling DESIGN's allow list against the PWA's deny list `blockedMachines`)*:
  - the devbox: `shell`;
  - a node: `tasks`;
  - an SSH target: `ask` (DESIGN: production starts at `ask`).

  The PWA's blocked list is the set of machines at `off`.
- **The owner's own shells** ignore the level, except that an `off` machine is hidden from that project.
- **Confirmations** appear as a permission item in the calling session, with the request id `dune:<run>`. The daemon answers it itself, not the agent's engine (core spec §7 call 3, M1). The tool call waits up to 30 minutes, then the run is `refused`. Deploy- and migrate-class tasks always ask, on every machine.
- **Task classes and the `interactive` flag** live in the store, set by the owner (`project.tasks.policy.set`). `.dune/tasks.toml` only declares commands, so an agent cannot classify its own task.
- **The per-machine agent list** (`settings.agents`) is stored now and enforced once sessions carry agent ids (plan 5). Until then every session passes *(plan call)*.

## 5. Shapes the PWA expects

| Adapter | Wire |
|---|---|
| `machineJoin.command(platform)` | `machine.join.command` → `{command, expires_at}` |
| `machineJoin.watch(onnode)` | events `machine.join.pending` (`PendingNode {id, hostname, os, arch, address}`) and `machine.join.done` |
| `machineJoin.approve(id)` | `machine.join.approve` → `machine` |
| `machineJoin.test(c)` → error in words or null | `machine.ssh.test` → `machine.ssh.tested {error}` |
| `machineJoin.addSsh(c)` | `machine.ssh.add` → `machine` |
| `machineSettings.get(id)` | `Machine.settings` and `Machine.name` from `machine.list` and `machine.updated` |
| `machineSettings.set(id, key, value)` | `machine.update {machine_id, patch}`; `name` renames the machine, and a taken name is `conflict` |
| `machineSettings.history(id)` | `machine.history` → `MachineUse[]`, built from the task runs on that machine |
| `usageHistory(machine, now)` | `machine.usage.history` → one point a minute, kept 24 hours |
| `hostFiles.home()`, `hostFiles.list(path)` | `host.files {path?}` → `{path, entries}`; no path means the daemon user's home |
| `projectSettings.blockedMachines` | `project.machines` and `project.machines.set` (`off` is blocked) |
| terminal tabs | `terminal.open`, `terminal.attach`, `terminal.resize`, `terminal.detach`, `task.cancel`, `task.list` |
| agent `run_task` tabs | `SessionItem::Tool.task {run_id, machine_id}`, then `terminal.attach` read-only |

- `purpose`, `icon` and `color` are in no design. They are stored as the owner sets them, as short validated strings *(plan call: the backend keeps the full contract the UI expects)*.
- `MachineUse.agent` is the session's title until sessions carry agent names (plan 5), and `owner` for the owner's shells *(plan call)*.
- **Terminal bytes travel as binary stream frames, both ways** (AGENTS.md rule 9). `terminal.attach` allocates a stream id for the connection and replays from a byte offset, then goes live. Input from the client is a binary frame on that stream id, accepted only on an attach with `control: true`, and each frame costs one command token. Taking control of a run the owner did not start is written to the environment history (DESIGN §13.1). A viewer that falls 256 frames behind is detached with `terminal.lagged {stream, offset}` and re-attaches from that offset. The run never waits for a viewer.

## 6. Machine information

- **The devbox** answers from the daemon's own `/proc` and `statvfs`, in process.
- **A node** answers over its connection.
- **An SSH target** answers from one-shot ssh commands: Linux targets in full; macOS targets give OS, arch and load only *(plan call)*.
- **A usage point every minute** goes to `machine_usage_minutely` for the devbox and online nodes. SSH targets are sampled only while `keep_session` is on, so they are "sampled only while watched". The latest point also goes out as `machine.updated`. A faster `machine.usage` subscription is used by no screen, and waits for plan 3 Task 17's subscription machinery in stage B *(plan call)*.
- `machine.processes` answers for the devbox (the plan 3 registry) and for nodes (the node's own runs and their trees). SSH targets answer `not_available`.

## 7. Conflicts settled

1. **Code transport.** DESIGN §13 says git+ssh, and also that only the main daemon opens SSH and that nodes dial in. Settled in §3: a bundle over the node's connection.
2. **Allow list or deny list.** DESIGN has an allow list with access levels; the PWA has a deny list. Settled in §4: an access level per machine with kind defaults, where `off` is the deny.
3. **macOS nodes.** The core spec puts an aarch64 macOS `dune node` in milestone 1. AGENTS.md rule 13 and the image build Linux only. Settled in §2: Linux nodes now, macOS later.
4. **The command guard.** The core spec lists "guard" under plan 4. The roadmap's A3 row and the coordinator's scope leave it out. The sandbox already gives agents no SSH keys and no system installs. The guard (adapter refusals and PATH shims) moves to stage B1, beside `proc` and `secret_use` *(plan call)*.
5. **`/agent`.** The agent tools spec puts personal scripts in `/agent/scripts/`. `/agent` belongs to named agents (plan 5, agent memory spec §3.3). Until then each project gets one persistent scripts folder, bound at `/agent/scripts`, shared by its sessions. Plan 5 moves it under each agent's own folder *(plan call)*.
6. **`machine-format.ts`** turned out to be the state-machine doc parser, not a machines adapter. It has no backend part in this plan.
