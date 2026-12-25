#!/usr/bin/env bash
# Rebuilds docker/seccomp-agents.json from Docker's default seccomp profile
# (moby/profiles), so bubblewrap can create namespaces as the agent user
# (docs/adr/0001-agent-sandbox-in-docker.md).
#
# Changes from the default profile:
# - the two `clone` rules that mask the namespace flags unless CAP_SYS_ADMIN
#   are removed (the script fails if it does not find exactly those two);
# - one rule allows clone, unshare, mount, mount_setattr, umount2 and
#   pivot_root without a capability.
# `clone3` keeps its ENOSYS answer (seccomp cannot read its flags), so glibc
# falls back to `clone`.
#
# To refresh: set PROFILES_REV to the current commit of
# https://github.com/moby/profiles (`git ls-remote
# https://github.com/moby/profiles HEAD`), run this script, review the diff,
# and run scripts/smoke-docker.sh.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

for tool in curl jq; do
  command -v "$tool" >/dev/null || { echo "$tool is required" >&2; exit 1; }
done

PROFILES_REV=8c7b0d245fcc96dcb12ded02e1c2a976933cda90
url="https://raw.githubusercontent.com/moby/profiles/$PROFILES_REV/seccomp/default.json"
# The arg mask of CLONE_NEWNS|NEWCGROUP|NEWUTS|NEWIPC|NEWUSER|NEWPID|NEWNET.
clone_mask=2114060288
target=docker/seccomp-agents.json
tmp="$(mktemp "$target.XXXXXX")"
trap 'rm -f "$tmp"' EXIT

curl -fsSL "$url" | jq --argjson mask "$clone_mask" '
  def masked_clone: .names == ["clone"] and ((.args // []) | any(.value == $mask));
  if ([.syscalls[] | select(masked_clone)] | length) != 2 then
    error("expected exactly two masked clone rules in the default profile")
  else . end
  | .syscalls |= (
    map(select(masked_clone | not))
    + [{
        "names": ["clone", "unshare", "mount", "mount_setattr", "umount2", "pivot_root"],
        "action": "SCMP_ACT_ALLOW",
        "comment": "dune: bubblewrap creates namespaces and mounts as the agent user"
      }]
  )' > "$tmp"
chmod 644 "$tmp"
mv "$tmp" "$target"
trap - EXIT
