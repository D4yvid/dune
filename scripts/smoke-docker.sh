#!/usr/bin/env bash
# Builds and starts the compose stack, sets the owner password, logs in and
# checks the Nix configuration. Uses the Docker daemon in DOCKER_HOST (or the
# local one) and a dedicated compose project so no other deployment is touched.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

# A smoke-only image name: never retags a real deployment on a shared daemon.
export DUNE_IMAGE=dune-smoke:local
# Its own subnet, so it does not collide with a real deployment's network.
export DUNE_SUBNET=172.30.142.0/24 DUNE_GATEWAY=172.30.142.1
# Loopback, whatever a local .env says: shell variables win over .env, so
# the smoke never publishes on the LAN and the loopback check below holds.
export DUNE_BIND=127.0.0.1
# Its own host port, so it can run next to a real deployment on 7420.
export DUNE_PORT=17420

compose() { docker compose -p dune-smoke "$@"; }

# /work is a bind mount of a folder on the Docker host (for a remote
# DOCKER_HOST that is the remote machine, not this one). A throwaway container
# creates and removes it, so the script needs no access to that filesystem.
work_name="dune-smoke-work-$$"
secret_name="dune-smoke-secret-$$"
export DUNE_WORK_DIR="/tmp/$work_name"
on_host() { docker run --rm -v /tmp:/host alpine sh -c "$@"; }

# A compose override that passes the owner password as a file secret.
override="$(mktemp)"

cleanup() {
  compose down -v >/dev/null 2>&1 || true
  rm -f "$override"
  on_host "rm -rf /host/$secret_name" >/dev/null 2>&1 || true
  docker image rm dune-smoke:local >/dev/null 2>&1 || true
  on_host "rm -rf /host/$work_name" >/dev/null 2>&1 || true
}
trap cleanup EXIT

on_host "mkdir -p /host/$work_name && chown 1000:1000 /host/$work_name"

# Run inside the container: with a remote DOCKER_HOST the published port is
# not on localhost.
in_dune() { compose exec -T "$@"; }

compose up -d --build

echo "==> waiting for health"
healthy=false
for _ in $(seq 1 60); do
  if in_dune dune curl -fsS http://127.0.0.1:7420/v1/health >/dev/null 2>&1; then
    healthy=true
    break
  fi
  sleep 2
done
if [ "$healthy" != true ]; then
  compose logs dune >&2
  echo "smoke failed: no health" >&2
  exit 1
fi
in_dune dune curl -fsS http://127.0.0.1:7420/v1/health
echo

echo "==> the port is published on loopback only by default"
published=$(compose port dune 7420)
echo "$published"
case "$published" in
  127.0.0.1:*) ;;
  *) echo "smoke failed: port published on $published" >&2; exit 1 ;;
esac

echo "==> owner password"
in_dune -u dune dune dune owner set-password --stdin <<< 'smoke-test-pw'

echo "==> login"
headers=$(in_dune dune curl -sS -o /dev/null -D - -w 'status=%{http_code}\n' \
  -H 'content-type: application/json' \
  -d '{"password":"smoke-test-pw","device_name":"smoke"}' \
  http://127.0.0.1:7420/v1/auth/login)
echo "$headers"
grep -q 'status=200' <<< "$headers" || { echo "smoke failed: login not 200" >&2; exit 1; }
grep -qi '^set-cookie: dune_device=' <<< "$headers" || { echo "smoke failed: no dune_device cookie" >&2; exit 1; }

echo "==> allowUnfree"
unfree=$(in_dune dune nix eval --impure --expr '(import <nixpkgs> {}).config.allowUnfree')
echo "$unfree"
[ "$unfree" = true ] || { echo "smoke failed: allowUnfree is $unfree" >&2; exit 1; }

echo "==> agent user can reach the nix daemon"
in_dune -u dune-agent dune nix-env --query --installed >/dev/null

echo "==> /work is writable by dune-agent and owned by the host user"
in_dune -u dune-agent dune sh -c 'touch /work/probe && echo agent wrote /work/probe'
owner=$(on_host "stat -c %u:%g /host/$work_name/probe")
echo "owner on the host: $owner"
[ "$owner" = 1000:1000 ] || { echo "smoke failed: /work/probe owner is $owner" >&2; exit 1; }
in_dune -u dune dune test -r /work/probe

echo "==> core packages are on PATH for both users"
for user in dune dune-agent; do
  for tool in rg jq git curl ls find; do
    path=$(in_dune -u "$user" dune sh -c "command -v $tool") \
      || { echo "smoke failed: $tool not on PATH for $user" >&2; exit 1; }
    case "$path" in
      /nix/var/nix/profiles/default/bin/*) ;;
      *) echo "smoke failed: $tool for $user resolves to $path" >&2; exit 1 ;;
    esac
  done
done
in_dune -u dune-agent dune rg --version | head -1
in_dune -u dune-agent dune jq --version
in_dune -u dune-agent dune git --version
in_dune -u dune-agent dune sh -c 'mkdir -p /work/core && echo "core-needle-$$" > /work/core/probe.txt'
found=$(in_dune -u dune-agent dune rg -n 'core-needle-' /work)
echo "rg found: $found"
grep -q '^/work/core/probe.txt:1:core-needle-' <<< "$found" \
  || { echo "smoke failed: rg did not find the planted string" >&2; exit 1; }

echo "==> the agent user cannot read the database"
if in_dune -u dune-agent dune cat /var/lib/dune/dune.db >/dev/null 2>&1; then
  echo "smoke failed: dune-agent can read dune.db" >&2
  exit 1
fi
listing=$(in_dune -u dune-agent dune ls /var/lib/dune 2>&1 || true)
grep -q 'Permission denied' <<< "$listing" \
  || { echo "smoke failed: expected permission denied, got: $listing" >&2; exit 1; }
echo "permission denied, as expected"
echo "data dir mode $(in_dune dune stat -c %a /var/lib/dune), db mode $(in_dune dune stat -c %a /var/lib/dune/dune.db)"

echo "==> the entrypoint refuses agent ids of root or of the dune user"
for ids in DUNE_UID=0 DUNE_UID=900 DUNE_GID=900; do
  if refused=$(timeout 120 docker compose -p dune-smoke run --rm -T -e "$ids" dune 2>&1); then
    echo "smoke failed: the container started with $ids" >&2
    exit 1
  fi
  grep -q 'DUNE_UID and DUNE_GID must not be' <<< "$refused" \
    || { echo "smoke failed: $ids: unexpected output: $refused" >&2; exit 1; }
  echo "$ids refused"
done

echo "==> a 0600 secret file owned by the host user sets the owner password"
# Compose mounts a file secret with the host file's owner and mode; dune
# (uid 900) could not read it without the entrypoint's copy.
agent_ids="${DUNE_UID:-1000}:${DUNE_GID:-1000}"
on_host "mkdir -p /host/$secret_name && printf '%s\n' 'smoke-secret-pw' > /host/$secret_name/password \
  && chown $agent_ids /host/$secret_name/password && chmod 600 /host/$secret_name/password"
cat > "$override" <<YAML
services:
  dune:
    environment:
      DUNE_SERVER_PASSWORD_FILE: /run/secrets/dune_password
    secrets:
      - dune_password
secrets:
  dune_password:
    file: /tmp/$secret_name/password
YAML
compose down >/dev/null
compose -f compose.yaml -f "$override" up -d
healthy=false
for _ in $(seq 1 60); do
  if in_dune dune curl -fsS http://127.0.0.1:7420/v1/health >/dev/null 2>&1; then
    healthy=true
    break
  fi
  sleep 2
done
if [ "$healthy" != true ]; then
  compose logs dune >&2
  echo "smoke failed: no health with a file secret" >&2
  exit 1
fi
status=$(in_dune dune curl -sS -o /dev/null -w '%{http_code}' \
  -H 'content-type: application/json' \
  -d '{"password":"smoke-secret-pw","device_name":"secret"}' \
  http://127.0.0.1:7420/v1/auth/login)
echo "login with the secret password: $status"
[ "$status" = 200 ] || { compose logs dune >&2; echo "smoke failed: secret login $status" >&2; exit 1; }
copy=$(in_dune dune stat -c '%U %a' /dev/shm/dune/password)
echo "secret copy on tmpfs: $copy"
[ "$copy" = "dune 600" ] || { echo "smoke failed: secret copy is $copy" >&2; exit 1; }

echo "smoke ok"
