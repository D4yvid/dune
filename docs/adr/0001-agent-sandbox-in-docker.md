# ADR 0001: Agent sandbox in Docker

- Status: accepted
- Date: 2026-12-25
- Decided by: the owner (option B)

## Context

Every agent process runs as the `dune-agent` user inside a bubblewrap
sandbox: a mount and PID namespace where it sees only its project, the Nix
store, a private `/tmp` and home, and a `/proc` (core spec §3, "Filesystem
sandbox per agent"). Spec §7 adds that in Docker the compose file grants the
minimum the sandbox needs, decided by testing.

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

- **A. `systempaths=unconfined`** (keeps bwrap's own `--proc /proc`). It
  removes Docker's `/proc` masks and read-only binds. Sysctl writes are
  checked against the global root uid only. On a Docker host without
  userns-remap or rootless mode, a compromised container root (the entrypoint
  or the launcher) could therefore write `kernel.core_pattern` and run code as
  host root, or write `/proc/sysrq-trigger`. That is about as severe as
  `SYS_ADMIN`.
- **B. `--ro-bind /proc /proc` in the sandbox** (Docker's masks stay). This
  passes with `apparmor=unconfined` and the custom seccomp profile alone.
- **C. `cap_add: [SYS_ADMIN]` or `privileged`.** Not tried, because it grants
  more than A.

## Decision

Option B, chosen by the owner. The compose service gets exactly:

```yaml
security_opt:
  - no-new-privileges:true
  - apparmor=unconfined
  - seccomp=./docker/seccomp-agents.json
```

What each line grants, and why it is the minimum:

- `no-new-privileges:true`: nothing gains privileges through setuid or file
  capabilities. bwrap is not setuid here, so it does not need them.
- `apparmor=unconfined`: `docker-default` denies every mount, and bwrap must
  mount inside its own namespace. The alternative, a custom AppArmor profile
  that allows mounts, would have to be loaded on the host by the owner. It
  would replace this line, but nothing else.
- `docker/seccomp-agents.json`: Docker's default profile with `clone`,
  `unshare`, `mount`, `mount_setattr`, `umount2` and `pivot_root` allowed
  without `CAP_SYS_ADMIN`. The two `clone` rules that masked namespace flags
  are removed, because `unshare` is allowed anyway. Every other rule is
  Docker's. The container still has no `CAP_SYS_ADMIN`, so these syscalls only
  act inside a user namespace the caller owns.
  `scripts/gen-seccomp-agents.sh` rebuilds the profile from a pinned
  moby/profiles commit.

The bwrap argument set that passed, which Task 8's `sandbox_argv` builds:

```
setpriv --reuid dune-agent --regid dune-agent --clear-groups \
  bwrap --unshare-pid --unshare-ipc --unshare-uts --new-session \
    --ro-bind /nix/store /nix/store \
    --ro-bind /nix/var/nix/profiles /nix/var/nix/profiles \
    --ro-bind /proc /proc --dev /dev \
    --tmpfs /tmp --tmpfs /home/dune-agent \
    --bind <project> <project> --chdir <project> \
    --setenv PATH /nix/var/nix/profiles/default/bin -- <command>
```

Inside the sandbox, `/` lists exactly `dev home nix proc tmp work`, the uid is
the agent uid, `/var/lib/dune` does not exist, and the shell is PID 2.
`scripts/smoke-docker.sh` asserts all of this.

## Consequences

- **Cost of B.** `/proc` is the container's, not the sandbox's. An agent can
  list every process in the container and read its command line: the daemon,
  the launcher and other sessions' agents. Environments and memory are
  protected differently:
  - processes of other users (`dune`, root) are protected by the usual uid
    checks;
  - processes of the same agent uid in other sessions are protected only by
    Yama: with `kernel.yama.ptrace_scope` ≥ 1 (the default on Ubuntu, Debian
    and Fedora), opening `/proc/<pid>/mem` of a process that is not a
    descendant is refused. The smoke asserts this and prints the value. With
    `ptrace_scope` 0, an agent could read or write another session's memory.

  Signals stay confined. `kill` and `ptrace` take pids in the caller's PID
  namespace, and the sandbox cannot address processes outside it.
- **Later task.** The launcher will refuse to start a sandbox when
  `/proc/sys/kernel/yama/ptrace_scope` is 0, with a message that says how to
  raise it.
- **A as an opt-in.** On rootless Docker or with userns-remap, container root
  is not host root and A's risk disappears. A could then become an opt-in
  that gives each sandbox its own `/proc`. It is not implemented.
- **Native installs.** No Docker profiles are involved. The host must allow
  unprivileged user namespaces: on Ubuntu 24.04,
  `kernel.apparmor_restrict_unprivileged_userns=0` or an AppArmor profile
  for bwrap. A native install can use bwrap's own `--proc /proc` (the host's
  `/proc` has no locked masks), which gives option A's isolation without its
  Docker risk. The same `ptrace_scope` requirement applies if the native
  install also uses B.
