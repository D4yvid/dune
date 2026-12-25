#!/usr/bin/env bash
# Starts the Nix daemon, then runs `dune serve` as the unprivileged `dune` user.
set -euo pipefail

# The daemon itself must use the store directly, not NIX_REMOTE=daemon.
NIX_REMOTE='' nix-daemon &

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

if [ "$agent_uid" -eq 0 ] || [ "$agent_gid" -eq 0 ]; then
  echo "DUNE_UID and DUNE_GID must not be 0: agents never run as root" >&2
  exit 1
fi

# Sharing the `dune` user's ids would let agents read the database.
dune_uid="$(id -u dune)"
dune_gid="$(id -g dune)"

if [ "$agent_uid" -eq "$dune_uid" ] || [ "$agent_gid" -eq "$dune_gid" ]; then
  echo "DUNE_UID and DUNE_GID must not be $dune_uid/$dune_gid, the ids of the dune user" >&2
  exit 1
fi

# Never chown host files: the data dir must not live in the /work bind mount.
data_dir="$(realpath -m "$DUNE_DATA_DIR")"

case "$data_dir/" in
  /work/*) echo "DUNE_DATA_DIR must not be inside /work" >&2; exit 1 ;;
esac

groupmod -o -g "$agent_gid" dune-agent
usermod -o -u "$agent_uid" -g "$agent_gid" dune-agent
usermod -a -G dune-agent dune

# Named volumes may be created root-owned or come from an older image. /work
# is the host's folder and is never chowned.
# The data dir holds the owner and device hashes: only `dune` may enter it.
chown dune:dune "$data_dir"
chmod 700 "$data_dir"
chown "$agent_uid:$agent_gid" /home/dune-agent

# A compose file secret keeps the host file's owner and mode (often 600 and
# the host user), so `dune` could not read it. While still root, copy it to
# an in-memory file only `dune` can read and point dune at the copy.
if [ -n "${DUNE_SERVER_PASSWORD_FILE:-}" ]; then
  secret_dir=/dev/shm/dune

  if ! [ -f "$DUNE_SERVER_PASSWORD_FILE" ] || ! cat "$DUNE_SERVER_PASSWORD_FILE" >/dev/null 2>&1; then
    echo "cannot read DUNE_SERVER_PASSWORD_FILE $DUNE_SERVER_PASSWORD_FILE (even as root)" >&2
    exit 1
  fi

  install -d -m 700 -o dune -g dune "$secret_dir"
  install -m 600 -o dune -g dune "$DUNE_SERVER_PASSWORD_FILE" "$secret_dir/password"
  export DUNE_SERVER_PASSWORD_FILE="$secret_dir/password"
fi

# All settings come from DUNE_* variables (see docs/install/docker.md);
# arguments to the container are passed to `dune serve`. The umask keeps every
# file dune creates (including the database) private to its user.
umask 077
exec setpriv --reuid dune --regid dune --init-groups \
  env HOME="$DUNE_DATA_DIR" \
  dune serve "$@"
