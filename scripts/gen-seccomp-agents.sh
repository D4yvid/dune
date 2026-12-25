#!/usr/bin/env bash
# Rebuilds docker/seccomp-agents.json from Docker's default seccomp profile
# (moby/profiles), so bubblewrap can create namespaces as the agent user
# (docs/adr/0001-agent-sandbox-in-docker.md).
#
# Changes from the default profile:
# - the two `clone` rules that mask the namespace flags unless CAP_SYS_ADMIN
#   are removed;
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

PROFILES_REV=8c7b0d245fcc96dcb12ded02e1c2a976933cda90
url="https://raw.githubusercontent.com/moby/profiles/$PROFILES_REV/seccomp/default.json"

curl -fsSL "$url" | jq '
  .syscalls |= (
    map(select(((.names | index("clone")) and .args != null) | not))
    + [{
        "names": ["clone", "unshare", "mount", "mount_setattr", "umount2", "pivot_root"],
        "action": "SCMP_ACT_ALLOW",
        "comment": "dune: bubblewrap creates namespaces and mounts as the agent user"
      }]
  )' > docker/seccomp-agents.json
