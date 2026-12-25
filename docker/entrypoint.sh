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

# A compose file secret keeps the host file's owner and mode, so `dune` may
# not be able to read it, while `dune-agent` (the host user's ids) may.
# Refuse a file the agent user could read; otherwise, while still root, copy
# it into a fresh in-memory directory only `dune` can enter and point dune at
# the copy. The copy lives as long as the container.
if [ -n "${DUNE_SERVER_PASSWORD_FILE:-}" ]; then
  source_file="$DUNE_SERVER_PASSWORD_FILE"

  if [ ! -f "$source_file" ]; then
    echo "DUNE_SERVER_PASSWORD_FILE $source_file is missing or not a regular file" >&2
    exit 1
  fi

  read -r file_uid file_gid file_mode < <(stat -L -c '%u %g %a' "$source_file")
  mode=$((8#$file_mode))

  if [ "$file_uid" -eq "$agent_uid" ] \
    || { [ "$file_gid" -eq "$agent_gid" ] && [ $((mode & 8#040)) -ne 0 ]; } \
    || [ $((mode & 8#004)) -ne 0 ]; then
    echo "DUNE_SERVER_PASSWORD_FILE $source_file is readable by the agent user" \
      "(uid $agent_uid, gid $agent_gid): agents could read the owner password." \
      "On the host, run: sudo chown root: <file> && sudo chmod 600 <file>" \
      "(or remove the secret after the first start; the hash stays in the database)" >&2
    exit 1
  fi

  # A new directory with a random name (mode 700): nothing can be planted in
  # the path beforehand.
  secret_dir="$(mktemp -d /dev/shm/dune-secret.XXXXXX)"

  if ! install -m 600 -o dune -g dune "$source_file" "$secret_dir/password" 2>/dev/null; then
    rm -rf "$secret_dir"
    echo "cannot read DUNE_SERVER_PASSWORD_FILE $source_file (even as root)" >&2
    exit 1
  fi

  chown dune:dune "$secret_dir"
  export DUNE_SERVER_PASSWORD_FILE="$secret_dir/password"
fi

# All settings come from DUNE_* variables (see docs/install/docker.md);
# arguments to the container are passed to `dune serve`. The umask keeps every
# file dune creates (including the database) private to its user.
umask 077
exec setpriv --reuid dune --regid dune --init-groups \
  env HOME="$DUNE_DATA_DIR" \
  dune serve "$@"
