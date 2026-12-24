#!/usr/bin/env bash
# Starts the Nix daemon, then runs `dune serve` as the unprivileged `dune` user.
set -euo pipefail

# The daemon itself must use the store directly, not NIX_REMOTE=daemon.
NIX_REMOTE= nix-daemon &

for _ in $(seq 1 50); do
  [ -S /nix/var/nix/daemon-socket/socket ] && break
  sleep 0.2
done

if [ ! -S /nix/var/nix/daemon-socket/socket ]; then
  echo "the nix daemon did not start" >&2
  exit 1
fi

# Files in the /work bind mount belong to the host user: map the agent user
# to its uid/gid and let `dune` share that group.
agent_uid="${DUNE_UID:-1000}"
agent_gid="${DUNE_GID:-1000}"

case "$agent_uid$agent_gid" in
  *[!0-9]*) echo "DUNE_UID and DUNE_GID must be numbers" >&2; exit 1 ;;
esac

groupmod -o -g "$agent_gid" dune-agent
usermod -o -u "$agent_uid" -g "$agent_gid" dune-agent
usermod -a -G dune-agent dune

# Named volumes may be created root-owned or come from an older image. /work
# is the host's folder and is never chowned.
chown dune:dune "$DUNE_DATA_DIR"
chown "$agent_uid:$agent_gid" /home/dune-agent

# All settings come from DUNE_* variables (see docs/install/docker.md);
# arguments to the container are passed to `dune serve`.
exec setpriv --reuid dune --regid dune --init-groups \
  env HOME="$DUNE_DATA_DIR" \
  dune serve --listen 0.0.0.0:7420 "$@"
