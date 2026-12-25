#!/usr/bin/env bash
# Starts the Nix daemon, then the root launcher, which runs `dune serve` as the
# unprivileged `dune` user and spawns sandboxed agents for it.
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

  if ! stat_out="$(stat -L -c '%u %g %a' "$source_file")"; then
    echo "cannot stat DUNE_SERVER_PASSWORD_FILE $source_file" >&2
    exit 1
  fi

  read -r file_uid file_gid file_mode <<< "$stat_out"
  mode=$((8#$file_mode))

  if [ "$file_uid" -eq "$agent_uid" ] \
    || { [ "$file_gid" -eq "$agent_gid" ] && [ $((mode & 8#040)) -ne 0 ]; } \
    || [ $((mode & 8#004)) -ne 0 ]; then
    echo "DUNE_SERVER_PASSWORD_FILE $source_file is readable by the agent user" \
      "(uid $agent_uid, gid $agent_gid): agents could read the owner password." \
      "On the host, run: sudo chown root: <file> && sudo chmod 600 <file>" \
      "(or, after the first start, drop the secret from the compose config, recreate" \
      "the container and only then delete the file; the hash stays in the database)" >&2
    exit 1
  fi

  # A new directory with a random name (mode 700): nothing can be planted in
  # the path beforehand.
  secret_dir="$(mktemp -d /dev/shm/dune-secret.XXXXXX)"

  # Any failure removes the directory, so no partial copy is left behind.
  if ! install -m 600 -o dune -g dune "$source_file" "$secret_dir/password" \
    || ! chown dune:dune "$secret_dir"; then
    rm -rf "$secret_dir"
    echo "cannot copy DUNE_SERVER_PASSWORD_FILE $source_file into $secret_dir" >&2
    exit 1
  fi

  export DUNE_SERVER_PASSWORD_FILE="$secret_dir/password"
fi

# All settings come from DUNE_* variables (see docs/install/docker.md);
# arguments to the container are passed to `dune serve`. The launcher stays
# root: it runs `dune serve` as `dune` (umask 077, so every file dune creates,
# the database included, is private to it), restarts it when it exits, and is
# the only process that starts agents, as dune-agent in their sandbox.
exec dune launcher -- "$@"
