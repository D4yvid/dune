# Install with Docker

The image is based on the official Nix image, so agent engines (for example
`claude-code`) install later with `nix profile add`. Unfree packages are
allowed for every user inside the container.

## Requirements

- Docker with the compose plugin (`docker compose`).
- A folder on the host with your projects (default `~/work`). It is mounted at
  `/work`, the only host folder dune and its agents can see.

## Start

```sh
git clone https://github.com/D4yvid/dune && cd dune
docker compose up -d --build
```

Once the image is published you can use `docker compose pull && docker compose
up -d` instead of building. The service listens on port 7420.

Check it: `curl http://localhost:7420/v1/health` answers
`{"status":"ok","version":"..."}`.

## Owner password

dune has one owner account. A login with the password returns a per-device
token in the `dune_device` cookie; the daemon stores only a hash of each token.
Set the password in one of these ways:

- Recommended: a Docker secret. Put the password in a file, define the secret
  in `compose.yaml` (the commented `secrets:` blocks) and set
  `DUNE_SERVER_PASSWORD_FILE: /run/secrets/dune_password`. The file wins over
  the plain variable and a trailing newline is trimmed.
- `DUNE_SERVER_PASSWORD`: simple, but the value is visible in `docker inspect`.
- Interactive, one time, kept in the data volume:

  ```sh
  docker compose exec -u dune dune dune owner set-password
  printf '%s\n' 'my password' | docker compose exec -T -u dune dune dune owner set-password --stdin
  ```

With the variables, the password is applied at every start: if it differs from
the stored one it replaces it, so changing the variable and restarting rotates
the password. Run the `exec` commands as user `dune` (`-u dune`) so the
database files keep their owner.

Changing the password does not log out devices that already logged in: each
keeps its token until you revoke it. To revoke a device, send the `device.list`
command on a logged-in WebSocket to find its `device_id`, then
`device.revoke` with that id; its open connections close and its token stops
working. Revoke every device you no longer trust after a password change.

## Reaching it from your devices

Recommended: HTTPS in front of port 7420, through Tailscale Serve or a reverse
proxy on the host. Add the public origin with `DUNE_ALLOWED_ORIGINS`.

`DUNE_INSECURE_HTTP=true` sends the cookie without `Secure`; use it only for
testing on a private network.

Behind Docker's port publishing the login rate limiter may see one shared
source IP (the Docker gateway) for all clients, so five failed logins within a
minute from anyone can lock everyone out for that minute. The limit applies per
IP address that dune sees. A reverse proxy or Tailscale on the host keeps the
exposure small; do not publish port 7420 on the public internet.

## Configuration

Configure the container through these environment variables only. Do not pass
`dune serve` flags as container arguments: the entrypoint checks and prepares
the directory in `DUNE_DATA_DIR` (outside `/work`, owned by `dune`, mode 700),
so a `--data-dir` argument would bypass those checks. Boolean variables accept
`1`/`0`, `true`/`false`, `yes`/`no` and `on`/`off`, in any case.
`DUNE_ALLOWED_ORIGINS` ignores spaces around each origin and empty entries.

| Variable | Meaning | Default |
| --- | --- | --- |
| `DUNE_LISTEN` | Listen address (the healthcheck follows its port; also change the published port in `compose.yaml`) | `0.0.0.0:7420` in the image |
| `DUNE_IMAGE` | Compose only: image name to build or pull | `ghcr.io/d4yvid/dune:latest` |
| `DUNE_DATA_DIR` | Data directory | `/var/lib/dune` |
| `DUNE_FIXTURES` | Serve fake data for frontend development | `false` |
| `DUNE_ALLOWED_ORIGINS` | Comma-separated origins allowed to open the WebSocket | none |
| `DUNE_INSECURE_HTTP` | Cookie without `Secure` (plain HTTP testing) | `false` |
| `DUNE_FIXTURES_TICK_MS` | Milliseconds between fixture events | `2000` |
| `DUNE_SERVER_PASSWORD` | Owner password | unset |
| `DUNE_SERVER_PASSWORD_FILE` | File with the owner password (wins) | unset |
| `DUNE_WORK_DIR` | Compose only: host folder mounted at `/work` | `~/work` |
| `DUNE_UID`, `DUNE_GID` | Host user the `dune-agent` user is mapped to | `1000`, `1000` |
| `DUNE_PROJECTS_ROOT` | Projects root inside the container (not used by the daemon yet) | `/work` |

## Volumes and the work folder

Create the work folder first (`mkdir -p ~/work`): compose does not create it.
`/nix` is part of the image and has no volume, so each upgrade brings a fresh
Nix store. Engines installed later are reinstalled at start (a later plan
records them), so nothing in `/nix` needs to persist.

| Mount | Keeps |
| --- | --- |
| `${DUNE_WORK_DIR:-~/work}` at `/work` | Your projects: a host bind mount, never changed by the image |
| `dune-data` at `/var/lib/dune` | The database: owner, devices, history (mode 700, readable only by `dune`, not by agents) |
| `dune-agent-home` at `/home/dune-agent` | The agent user's home: its Nix profile state and tool config |

Files in `/work` belong to the host user. Set `DUNE_UID` and `DUNE_GID` to your
ids (`id -u`, `id -g`) when they are not 1000: at start the entrypoint maps the
`dune-agent` user to them and adds the `dune` user to that group.
The entrypoint refuses 0 (root) and 900 (the `dune` user's ids, which would
let agents read the database).

## Upgrading

```sh
docker compose pull && docker compose up -d
```

Use `docker compose up -d --build` when building from source. Volumes are kept;
the database migrates on start and refuses to start when it is newer than the
daemon.
