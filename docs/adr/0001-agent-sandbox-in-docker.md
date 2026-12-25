# ADR 0001: Agent sandbox in Docker

- Status: accepted
- Date: 2026-12-25
- Decided by: the owner. B was chosen first and rejected after review; A is
  the decision.

## Context

Every agent process runs as the `dune-agent` user inside a bubblewrap
sandbox: a mount and PID namespace where it sees only its project, the Nix
store, a private `/tmp` and home, and its own `/proc` (core spec §3,
"Filesystem sandbox per agent"). Spec §7 adds that in Docker the compose file
grants the minimum the sandbox needs, decided by testing.

Unprivileged bubblewrap starts by creating a user namespace, and Docker's
defaults block that in three places:

- the default seccomp profile allows `clone`/`unshare` with namespace flags,
  and `mount`, `umount2`, `pivot_root`, only to `CAP_SYS_ADMIN`;
- the `docker-default` AppArmor profile has `deny mount`;
- Docker masks parts of `/proc` (`/dev/null` over `kcore`, `keys`,
  `timer_list` and others, tmpfs over `acpi` and `scsi`) and binds others
  read-only (`/proc/sys`, `sysrq-trigger`, `irq`, `bus`, `fs`). The kernel's
  `mount_too_revealing()` refuses a fresh procfs inside a user namespace while
  the only visible proc has such locked submounts. No LSM or seccomp setting
  changes this.

## What was tried

Each run used `no-new-privileges:true` and launched, as root in the
container, `setpriv --reuid dune-agent --regid dune-agent --clear-groups bwrap …`
with `--proc /proc`. The test host ran Docker 29.8 on x86-64 with kernel 7.0,
and `apparmor_restrict_unprivileged_userns` was 0.

| Options | Result |
|---------|--------|
| Docker defaults | `bwrap: No permissions to create a new namespace, likely because the kernel does not allow non-privileged user namespaces.` |
| `seccomp=unconfined` | `bwrap: Failed to make / slave: Permission denied` (AppArmor) |
| `apparmor=unconfined` | the same as the defaults (seccomp) |
| `apparmor=unconfined`, `seccomp=unconfined` | `bwrap: Can't mount proc on /proc: Operation not permitted` (the masked `/proc`) |
| the above plus `systempaths=unconfined` | passes |
| `apparmor=unconfined`, custom seccomp, `systempaths=unconfined` | passes |

Custom seccomp ablation (each syscall removed in turn from the allow rule):

- without `mount_setattr`: `Can't bind mount /nix/store on /nix/store: mount_setattr() failed … Operation not permitted`;
- without `umount2`: `unmount old root: Operation not permitted`;
- without `pivot_root`: `pivot_root: Operation not permitted`;
- without `unshare`: `unshare user ns: Operation not permitted`;
- `setns` is not needed;
- `clone3` can keep the default `ENOSYS` answer, because glibc then falls back
  to `clone`.

## Options

- **A. `systempaths=unconfined`**, so each sandbox mounts its own
  `--proc /proc`. This removes Docker's `/proc` masks and read-only binds.
- **B. `--ro-bind /proc /proc`** in the sandbox, which keeps Docker's masks.
  It passes with `apparmor=unconfined` and the custom seccomp profile alone.
- **C. `cap_add: [SYS_ADMIN]` or `privileged`.** Not tried, because it grants
  more than A.

### Why B was rejected

The owner first chose B. All agents share one uid, and with B every sandbox
sees the container's `/proc`, including other sessions' agent processes and
their command lines. Their `/proc/<pid>/root`, `cwd`, `environ` and `fd`
entries are guarded by `PTRACE_MODE_READ`. Yama restricts only
`PTRACE_MODE_ATTACH`, so `ptrace_scope` does not guard these entries.

What does guard them is the kernel's capability check for ptrace access: it
requires the caller and the target to be in the same user namespace, and
each bwrap sandbox has its own. On the test host these reads were refused:
`Permission denied` for `environ`, `root/work` and `mem` of an agent-uid
process outside the sandbox. Under B, then, the isolation between sessions
rests on that one kernel rule alone, and every process and its command line
stay visible.

A separate PID namespace with a fresh procfs makes other processes not exist
at all. Inside Docker that needs option A, which is chosen as defence in
depth.

## Decision

Option A. The compose service gets exactly:

```yaml
security_opt:
  - no-new-privileges:true
  - apparmor=unconfined
  - seccomp=./docker/seccomp-agents.json
  - systempaths=unconfined
```

What each line grants, and why it is needed:

- `no-new-privileges:true`: nothing gains privileges through setuid or file
  capabilities. bwrap is not setuid here, so it does not need them.
- `apparmor=unconfined`: `docker-default` denies every mount, and bwrap must
  mount inside its own namespace. A custom AppArmor profile that allows mounts
  would have to be loaded on the host by the owner. It would replace this line
  and nothing else.
- `docker/seccomp-agents.json`: Docker's default profile with `clone`,
  `unshare`, `mount`, `mount_setattr`, `umount2` and `pivot_root` allowed
  without `CAP_SYS_ADMIN`. The two `clone` rules that masked namespace flags
  are removed, because `unshare` is allowed anyway. Every other rule is
  Docker's. `scripts/gen-seccomp-agents.sh` rebuilds the profile from a
  pinned moby/profiles commit.
- `systempaths=unconfined`: removes the locked `/proc` submounts, so bwrap
  can mount a procfs for its own PID namespace.

The bwrap argument set that passed, which Task 8's `sandbox_argv` builds:

```
setpriv --reuid dune-agent --regid dune-agent --clear-groups \
  bwrap --unshare-pid --unshare-ipc --unshare-uts --new-session \
    --ro-bind /nix/store /nix/store \
    --ro-bind /nix/var/nix/profiles /nix/var/nix/profiles \
    --proc /proc --dev /dev \
    --tmpfs /tmp --tmpfs /home/dune-agent \
    --bind <project> <project> --chdir <project> \
    --setenv PATH /nix/var/nix/profiles/default/bin -- <command>
```

`scripts/smoke-docker.sh` asserts the following inside the sandbox:

- `/` lists exactly `dev home nix proc tmp work`;
- the uid is the agent uid;
- `/var/lib/dune` does not exist;
- the shell is PID 1 or 2;
- `/proc/1/root` shows the sandbox's root;
- an agent-uid process started outside the sandbox is invisible, so its
  `environ`, `root/work` and `mem` give "No such file or directory";
- other projects under `/work` do not exist.

## Consequences

- **Cost of A: container root can reach the host.** With the masks gone,
  `/proc/sys` and `/proc/sysrq-trigger` are writable by uid 0 in the
  container. Sysctl writes are checked against the global root uid only, so
  on a Docker host without userns-remap or rootless mode, a compromised
  container root could write `kernel.core_pattern` and run code as host root,
  or trigger sysrq. The only root processes in the container are the
  entrypoint and the launcher. dune runs as uid 900, and agents run as the
  agent uid with no capabilities and `no-new-privileges`. We recommend
  rootless Docker or userns-remap. On an unprivileged LXC host, container root
  is not host root either (the test host is one: `uid_map` is
  `0 100000 65536`). A later task makes the launcher warn at start when
  container root maps to host root, that is, when `/proc/self/uid_map` is the
  identity map.
- **Container-wide effects.** All four options apply to every process in the
  container, not only to sandboxes: root, the launcher, the daemon, and
  agents.
  - `apparmor=unconfined` drops the whole `docker-default` AppArmor profile,
    not only its mount rule. Its denials for `/proc/sys`, `/sys/firmware`,
    `sysrq-trigger` and `kcore`, and its ptrace and signal confinement, are
    gone.
  - The opened seccomp rules let any process in the container create user
    namespaces and mount inside them. That widens the kernel attack surface
    reachable from the container: user-namespace bugs are a recurring source
    of local privilege escalation.
  - `systempaths=unconfined` unmasks `/proc` for everyone. Non-root users
    gain only read access to world-readable files such as
    `/proc/interrupts`.
- **ptrace_scope** is not part of the isolation. Sandboxes cannot see each
  other's processes, and signals and `ptrace` take pids in the caller's PID
  namespace. The smoke prints the value for information only.
- **Native installs.** No Docker profiles are involved. The host must allow
  unprivileged user namespaces: on Ubuntu 24.04,
  `kernel.apparmor_restrict_unprivileged_userns=0` or an AppArmor profile
  for bwrap. The host's `/proc` has no locked masks, so `--proc /proc` works
  without option A's container-root risk.
