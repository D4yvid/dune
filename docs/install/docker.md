# Install with Docker

The image is based on the official Nix image, so agent engines (for example
`claude-code`) install later with `nix profile add`. Unfree packages are
allowed for every user inside the container.

The image ships the core packages agents can always rely on: ripgrep (`rg`),
`jq`, `git`, `curl`, coreutils and findutils, on the `PATH` of both the `dune`
and the `dune-agent` user.

## Requirements

- Docker with the compose plugin (`docker compose`).
- Linux 5.6 or newer on the host (the agent file tools use `openat2`).
- A folder on the host with your projects (default `~/work`). It is mounted at
  `/work`, the only host folder dune and its agents can see.

## Start

```sh
git clone https://github.com/D4yvid/dune && cd dune
docker compose up -d --build
```

Once the image is published you can use `docker compose pull && docker compose
up -d` instead of building. The service listens on port 7420, published on the
host's loopback address only (`127.0.0.1:7420`; set `DUNE_PORT` for another
host port and `DUNE_BIND` for another address).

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

  Agents run as your host user (`DUNE_UID`/`DUNE_GID`), and compose mounts
  the secret with the host file's owner and mode, so a file you own would be
  readable by every agent. Make it root's and private:

  ```sh
  sudo chown root: dune-password.txt && sudo chmod 600 dune-password.txt
  ```

  The container refuses to start, naming the file and this fix, when the
  agent user could read it: owned by `DUNE_UID`, group-readable with
  `DUNE_GID`, or readable by everyone. The check reads the mode bits only; it
  does not inspect ACLs, so do not grant the agent user access with an ACL
  either.

  Alternatively, drop the secret after the first start (the owner password
  hash stays in the database): remove the `secrets:` entries and
  `DUNE_SERVER_PASSWORD_FILE` from your compose config, run
  `docker compose up -d` to recreate the container, and only then delete the
  file. Deleting only the file breaks the next restart, because compose still
  tries to mount it.

  At start the entrypoint, still root, copies the file to a fresh directory
  `/dev/shm/dune-secret.XXXXXX` (mode 700) as a file owned by `dune` with
  mode 600, and points dune at the copy. `/dev/shm` is in memory, so the copy
  is never written to disk; it stays for the life of the container (the
  daemon reads it only at start) and disappears with it. Do not share the
  container's IPC namespace (`ipc: host` or `ipc: shareable`): `/dev/shm`
  would then be visible outside the container. A missing file, or one that is
  not a regular file, stops the container with an error naming it, as does
  one that even root cannot read.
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
proxy on the host. Add the public origin with `DUNE_ALLOWED_ORIGINS`. Both reach
the loopback port, so the default needs no change. For your own domain with an
automatic certificate, follow `docs/install/devbox.md` (Caddy on the host).

Without a proxy, publish the port on every address of the host to reach it from
your LAN. In a `.env` file next to `compose.yaml`, set all three, then run
`docker compose up -d` again:

```sh
DUNE_BIND=0.0.0.0
DUNE_INSECURE_HTTP=true
DUNE_ALLOWED_ORIGINS=http://192.168.1.20:7420
```

- `DUNE_BIND=0.0.0.0` publishes the port on every address of the host.
- `DUNE_INSECURE_HTTP=true` is needed because the page is plain HTTP:
  browsers drop a cookie marked `Secure` that arrives over HTTP, so without
  it the login succeeds but the device cookie is never stored.
- `DUNE_ALLOWED_ORIGINS` must list the exact address you open in the
  browser (`http://<host-ip>:7420`, here `192.168.1.20`): the WebSocket
  refuses every browser origin that is not listed, with `403`.

Anyone on that network can then reach the login, and the password and the
device token cross it unencrypted: prefer a proxy or Tailscale.

A WebSocket from a browser origin that is not listed in `DUNE_ALLOWED_ORIGINS`
is refused with `403 {"code":"forbidden"}`.

`DUNE_INSECURE_HTTP=true` sends the cookie without `Secure`; use it only for
testing on a private network.

## Rate limits and proxies

dune limits clients by IP address. IPv6 clients are counted per /64 (one
host usually has a whole /64, so per-address limits would be meaningless;
change it with `DUNE_IPV6_PREFIX`). Each limiter tracks at most 65536
addresses; when its table is full and no entry is idle, new addresses get
`429` until one is.

- every `/v1/` HTTP route except `/v1/health`: a bucket of 30 requests per IP,
  refilled at 2 per second; over it the answer is `429 {"code":"rate_limited"}`
  with `Retry-After` in seconds;
- static files (every path outside `/v1/`): their own bucket of 600 requests per
  IP, refilled at 100 per second, so loading the app never uses the API budget;
- logins: 5 failed logins per IP within a minute, then every login from that
  IP is refused with `429` until the minute ends (`Retry-After` says when);
- WebSocket upgrades: 10 failed token checks per IP within a minute, then every
  upgrade from that IP is refused with `429` until the minute ends (a valid
  token does not count; `Retry-After` says when);
- WebSocket commands: a bucket of 100 commands per connection, refilled at 20
  per second; a command over it gets an `error` event with code
  `rate_limited` and its id, and the connection stays open. A connection
  that has 500 commands rejected within 10 seconds is closed with code 1008.
  The limit is per connection: a device may open several connections, and
  each upgrade counts against the HTTP bucket above;
- WebSocket ping and pong frames take from the same command bucket: a ping
  over it still gets its pong (the WebSocket library sends it) but no
  `error` event, and it counts toward the close, so a ping flood is closed
  with code 1008 like a command flood;
- password checks: at most 4 Argon2 checks run at once across all clients; a
  login that gets no slot within 2 seconds is refused with `429` and
  `Retry-After: 1`. A login while no owner password is set still runs one
  Argon2 check, so its timing does not tell whether an owner exists.

## WebSocket sessions

- At most 256 sessions are open at once across all devices
  (`DUNE_MAX_SESSIONS`); an upgrade over that is refused with
  `503 {"code":"busy"}` and `Retry-After: 1`.
- At most 16 sessions are open at once per device
  (`DUNE_MAX_DEVICE_SESSIONS`); one more is accepted and closed at once with
  code 1013 (try again later), so a browser can tell why.
- A new connection must send `hello` within 10 seconds
  (`DUNE_WS_HELLO_TIMEOUT_MS`), or it is closed with code 1008.
- The server pings every connection every 30 seconds
  (`DUNE_WS_PING_INTERVAL_MS`) and drops one that leaves 2 pings in a row
  unanswered (`DUNE_WS_MISSED_PONGS`), so dead connections (a laptop that
  went to sleep, a dropped network) free their slot.
- A text message may be at most 1 MiB; a bigger one up to 2 MiB is answered
  with close code 1009. A frame over 2 MiB is not read at all: the connection
  is dropped without a close frame. At most 2 MiB is buffered per session.
- On shutdown (`docker stop`) every session is closed with code 1001 (going
  away) before the server exits; clients reconnect and resume.

The address dune sees is the TCP peer. Behind Docker's port publishing that
can be one shared address (the Docker gateway) for all clients, so they share
one budget: five failed logins within a minute from anyone lock everyone out
for that minute. Behind a reverse proxy or Tailscale Serve on the host, every
request comes from the proxy. In both cases tell dune which peers to believe:
`DUNE_TRUSTED_PROXIES` takes IPs and CIDR ranges, and only for a peer in that
list dune reads the client from `X-Forwarded-For` (the right-most address that
is not itself a trusted proxy). Every other peer is the client, whatever it
sends in that header, so a client cannot pick its own address.

- Reverse proxy (Caddy, nginx) or Tailscale Serve on the host, reaching the
  container through the published port: those connections come from the
  gateway of the compose network. `compose.yaml` pins that network to
  `172.30.42.0/24` with the gateway `172.30.42.1`, so set
  `DUNE_TRUSTED_PROXIES=172.30.42.1`, make the proxy set `X-Forwarded-For`
  (Tailscale Serve does), and **keep the port published on loopback only**
  (the default; leave `DUNE_BIND` unset). Otherwise traffic that Docker relays to
  the container (for example over IPv6) also arrives from the gateway, and
  any client could choose its address. If the subnet collides with another
  network on the host, set `DUNE_SUBNET` and `DUNE_GATEWAY` and trust the new
  gateway. Trust only that one address, never a whole range.
- A proxy in another container on the `dune` network: trust that container's
  address only.
- No proxy: leave `DUNE_TRUSTED_PROXIES` empty.

Do not publish port 7420 on the public internet.

## Configuration

Configure the container through these environment variables only. Do not pass
`dune serve` flags as container arguments: the entrypoint checks and prepares
the directory in `DUNE_DATA_DIR` (outside `/work`, owned by `dune`, mode 700),
so a `--data-dir` argument would bypass those checks. Boolean variables accept
`1`/`0`, `true`/`false`, `yes`/`no` and `on`/`off`, in any case.
`DUNE_ALLOWED_ORIGINS` and `DUNE_TRUSTED_PROXIES` ignore spaces around each
entry and empty entries. The numeric limits must be at least 1.

| Variable | Meaning | Default |
| --- | --- | --- |
| `DUNE_LISTEN` | Listen address inside the container (the healthcheck follows its port). Keep port 7420 with compose, which publishes container port 7420; use `DUNE_PORT` to change the host port | `0.0.0.0:7420` in the image |
| `DUNE_IMAGE` | Compose only: image name to build or pull | `ghcr.io/d4yvid/dune:latest` |
| `DUNE_DATA_DIR` | Data directory | `/var/lib/dune` |
| `DUNE_FIXTURES` | Serve fake data for frontend development | `false` |
| `DUNE_ALLOWED_ORIGINS` | Comma-separated origins allowed to open the WebSocket | none |
| `DUNE_WEB_DIR` | Folder with the built PWA the daemon serves (the image sets `/usr/share/dune/web`) | unset |
| `DUNE_STATIC_RATE_BURST` | Static-file requests per IP allowed back to back (every path outside `/v1/`) | `600` |
| `DUNE_STATIC_RATE_PER_SEC` | Static-file requests per IP and second after the burst | `100` |
| `DUNE_INSECURE_HTTP` | Cookie without `Secure` (plain HTTP testing) | `false` |
| `DUNE_FIXTURES_TICK_MS` | Milliseconds between fixture events | `2000` |
| `DUNE_SERVER_PASSWORD` | Owner password | unset |
| `DUNE_SERVER_PASSWORD_FILE` | File with the owner password (wins) | unset |
| `DUNE_WORK_DIR` | Compose only: host folder mounted at `/work` | `~/work` |
| `DUNE_UID`, `DUNE_GID` | Host user the `dune-agent` user is mapped to | `1000`, `1000` |
| `DUNE_PROJECTS_ROOT` | Projects root inside the container: the launcher creates, clones and imports projects directly inside it | `/work` |
| `DUNE_TRUSTED_PROXIES` | Comma-separated IPs and CIDR ranges of proxies whose `X-Forwarded-For` is believed (see above) | none |
| `DUNE_IPV6_PREFIX` | IPv6 clients share one budget per prefix of this length (32 to 128) | `64` |
| `DUNE_SUBNET`, `DUNE_GATEWAY` | Compose only: subnet and gateway of the `dune` network | `172.30.42.0/24`, `172.30.42.1` |
| `DUNE_HTTP_RATE_BURST` | HTTP requests per IP allowed back to back (every `/v1/` route but `/v1/health`) | `30` |
| `DUNE_HTTP_RATE_PER_SEC` | HTTP requests per IP and second after the burst | `2` |
| `DUNE_LOGIN_FAILURES` | Failed logins per IP within a minute | `5` |
| `DUNE_WS_TOKEN_FAILURES` | Failed WebSocket token checks per IP within a minute | `10` |
| `DUNE_WS_COMMAND_BURST` | WebSocket commands per connection allowed back to back | `100` |
| `DUNE_WS_COMMAND_PER_SEC` | WebSocket commands per connection and second after the burst | `20` |
| `DUNE_PASSWORD_CHECKS` | Password checks (Argon2) running at once across all clients | `4` |
| `DUNE_MAX_SESSIONS` | WebSocket sessions open at once across all devices | `256` |
| `DUNE_MAX_DEVICE_SESSIONS` | WebSocket sessions open at once per device | `16` |
| `DUNE_WS_HELLO_TIMEOUT_MS` | Milliseconds a new WebSocket may take to send `hello` | `10000` |
| `DUNE_WS_PING_INTERVAL_MS` | Milliseconds between the server's WebSocket pings | `30000` |
| `DUNE_WS_MISSED_PONGS` | Unanswered pings in a row after which a connection is dropped | `2` |
| `DUNE_BIND` | Compose only: host address the port is published on | `127.0.0.1` |
| `DUNE_PORT` | Compose only: host port the service is published on | `7420` |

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

## The launcher

The container's main process is `dune launcher`, which stays root. It is the
only process that acts as another user:

- It runs `dune serve` as `dune` (umask 077, `HOME` set to `DUNE_DATA_DIR`)
  and restarts it whenever it exits: after 1 second, doubling up to 30
  seconds, and back to 1 second once a run lasted a minute. `docker stop`
  sends SIGTERM: the launcher passes it to `dune serve`, waits up to 8
  seconds, then kills every agent session and exits.
- It listens on `/run/dune/launcher.sock`. The folder is `root:dune` with
  mode 750 and the socket has mode 660, and the launcher also checks the
  peer's uid: only `dune serve` may use it. Agents cannot even enter the
  folder.
- It starts each agent session as `dune-agent`: `setpriv` drops to that user
  and runs the session's holder (`dune hold`) outside the sandbox, and the
  holder starts the agent through `bwrap`. The sandbox does not contain the
  holder's folder (`hold.sock`, `hold.log`), so an agent cannot replace the
  socket, and with its own `/proc` it cannot see the holder. When the holder
  dies, even by SIGKILL, the sandbox's PID namespace and every agent process
  in it die too. Agents and project commands get umask 022, so `dune` can
  read project files.
- It creates (`mkdir` and `git init`) and clones projects as `dune-agent`,
  directly inside `/work`, and imports existing folders there. Paths with
  `..`, symlinks that leave `/work`, nested folders and clone URLs other than
  `https://…` or `git@host:path` are refused.

A sandbox sees only:

- its project at `/work/<name>`, or a scratch folder at `/work/scratch` for a
  session without a project;
- the Nix store and profiles, read-only, and the Nix daemon socket;
- a fresh `/proc`, `/dev`, an empty `/tmp` and an empty home;
- its engine account folder (`/home/dune-agent/.config/dune/accounts/<name>`);
- the dune binary and `/etc/{passwd,group,resolv.conf,hosts,nsswitch.conf}`
  and `/etc/ssl`, read-only.

The session folder (`/home/dune-agent/.local/state/dune/sessions/<id>`,
`dune-agent:dune`, mode 2770) stays outside the sandbox. It holds `hold.sock`
(mode 660) and `hold.log` (`dune-agent:dune`, mode 640, so `dune` can read it
for diagnostics).

Closing a session stops its holder and removes its session folder, `hold.log`
included. The scratch folder of a session without a project
(`/home/dune-agent/scratch/<id>`) survives the close, because a closed session
can be reopened and resumed. Scratch folders pile up until dune can delete
sessions; remove the ones of sessions you no longer need by hand.

Its environment is only `PATH`, `HOME`, `USER`, `LANG`, `TERM`, `PWD` (set by
bwrap), the engine account variable (`CLAUDE_CONFIG_DIR` for Claude,
`CODEX_HOME` for Codex, none for other ACP engines) and the holder limits
`DUNE_HOLD_IDLE_TTL` and `DUNE_HOLD_JOURNAL_CAP`. No `DUNE_SERVER_PASSWORD*`
or other variable of the container reaches an agent.

At start the launcher reads `/proc/self/uid_map`. When container root is host
root it logs this warning once: `container root is host root: /proc/sys is
writable from the container; use rootless Docker or userns-remap`. See
"Security options" below.

## Agents

An agent session runs an engine (Claude Code, Codex or any command that speaks
ACP) as `dune-agent` inside a bubblewrap sandbox; "The launcher" above says
what a sandbox sees. dune does not install engines yet (engine installation
from the UI comes with the agent services plan), so install and log in by
hand.

### Install an engine

Sandboxes find engines on `/nix/var/nix/profiles/per-user/dune-agent/profile/bin`
(then the image's default profile), so install into that profile, as the agent
user, with its home set. Create the profile's folder first, as root: it is gone
after an upgrade, like the engines, and `/nix/var/nix/profiles/per-user` is
only writable by root once Nix has touched it.

```sh
docker compose exec dune install -d -o dune-agent -g dune-agent /nix/var/nix/profiles/per-user/dune-agent
docker compose exec -u dune-agent -e HOME=/home/dune-agent dune \
  nix profile add --profile /nix/var/nix/profiles/per-user/dune-agent/profile nixpkgs#claude-code
docker compose exec -u dune-agent -e HOME=/home/dune-agent dune \
  nix profile add --profile /nix/var/nix/profiles/per-user/dune-agent/profile nixpkgs#codex
```

The install downloads from the Nix cache (`cache.nixos.org`, `channels.nixos.org`),
so the container needs network access; the same goes for `scripts/smoke-docker.sh`,
which installs a small package this way. Unfree packages are allowed in the image. `/nix` is not a volume, so an
upgrade (a new image) drops the engines: install them again.

### Log in

An engine account is a folder, `/home/dune-agent/.config/dune/accounts/<name>`
(in the `dune-agent-home` volume, so logins survive upgrades). A profile names
its account (use `default` when you have one) and the sandbox exposes only
that folder, as `CLAUDE_CONFIG_DIR` for Claude Code and `CODEX_HOME` for
Codex. Log in to it by hand, in a terminal, with the same variable:

```sh
docker compose exec -it -u dune-agent -e HOME=/home/dune-agent \
  -e CLAUDE_CONFIG_DIR=/home/dune-agent/.config/dune/accounts/default \
  dune /nix/var/nix/profiles/per-user/dune-agent/profile/bin/claude
docker compose exec -it -u dune-agent -e HOME=/home/dune-agent \
  -e CODEX_HOME=/home/dune-agent/.config/dune/accounts/default \
  dune /nix/var/nix/profiles/per-user/dune-agent/profile/bin/codex login
```

Create the folder first if it does not exist
(`mkdir -p /home/dune-agent/.config/dune/accounts/default` as `dune-agent`);
the launcher creates it with the first session otherwise.

### Create a profile and a session

There is no UI yet. `dune client` is a debug client: it logs in with the owner
password, reads one JSON command per line on stdin and prints every server
event as one JSON line. It speaks plain HTTP only, so run it inside the
container (`--url` defaults to `http://127.0.0.1:7420`; `https://` and `wss://`
are refused). It keeps its device token in `--token-file`, so the password is
only needed the first time, or when the stored token was revoked.
`--password-stdin` reads it from the first stdin line (and always consumes that
line). A stdin line that is not a command is reported on stderr as `not a
command (line N)` (N counts the password line), without its text; the client goes on and exits non-zero at
the end.

Keep the password off the shell command line (history): read it without echo.

```sh
read -rs -p 'Owner password: ' DUNE_PW; echo
printf '%s\n' "$DUNE_PW" \
  '{"kind":"engine.profile.add","name":"claude-code","engine":"claude-code","account":"default","model":null,"command":null}' \
  '{"kind":"project.create","name":"demo"}' \
  | docker compose exec -T -u dune dune dune client --token-file /tmp/dune-token --password-stdin
unset DUNE_PW
```

The replies carry the new profile and project ids. Start and drive a session
with them (the engines are `claude-code`, `codex` and `acp-command`; the last
one takes `"command":["…"]`, for example `["dune","acp","fake"]` for the
scripted test agent):

```sh
printf '%s\n' '{"kind":"session.start","profile_id":"<profile id>","project_id":"<project id>","title":null,"prompt":"hello"}' \
  | docker compose exec -T -u dune dune dune client --token-file /tmp/dune-token
```

At the end of stdin the client waits up to 10 seconds for the replies still
outstanding, not for events: keep stdin open (`(printf …; sleep 30) | …`) to
watch a turn. Other commands: `session.prompt`, `session.steer`,
`session.stop`, `session.close`, `session.list`, `session.transcript`.

A session whose engine is not installed for the agent user ends in the
`error` state with `<engine> is not installed for the agent user`.

## Security options

Each agent runs as `dune-agent` inside a bubblewrap sandbox. The sandbox has
its own PID namespace and `/proc`, and it cannot see the database, the data
dir, other projects or other sessions' processes. Docker's defaults block
what bubblewrap needs, so `compose.yaml` sets four `security_opt` lines
([ADR 0001](../adr/0001-agent-sandbox-in-docker.md)):

- `no-new-privileges:true`: no process in the container gains privileges
  through setuid files or file capabilities.
- `apparmor=unconfined`: Docker's default AppArmor profile denies every
  mount, including the ones bubblewrap makes inside its own namespace.
- `seccomp=./docker/seccomp-agents.json`: Docker's default seccomp profile,
  plus `clone`, `unshare`, `mount`, `mount_setattr`, `umount2` and
  `pivot_root` without `CAP_SYS_ADMIN`, so the agent user can create its
  sandbox. `scripts/gen-seccomp-agents.sh` rebuilds the file from Docker's
  profile. The path is relative to the folder you run `docker compose` in, so
  run it next to `compose.yaml`.
- `systempaths=unconfined`: Docker masks parts of `/proc`, and the kernel
  refuses to mount a fresh `/proc` for the sandbox while those masks exist.
  This removes them.

These options apply to the whole container (root, the launcher, the daemon),
not only to sandboxes:

- the whole default AppArmor profile is gone, including its denials for
  `/proc/sys`, `/sys/firmware`, `sysrq-trigger` and `kcore`, and its ptrace
  and signal confinement;
- any process can create user namespaces, which widens the kernel attack
  surface;
- `/proc/sys` and `/proc/sysrq-trigger` are writable by root in the
  container. On a Docker host where container root is host root (no
  userns-remap, not rootless), a compromised root process in the container
  could take over the host.

Inside the container, only the entrypoint and the launcher run as root.
Still, prefer rootless Docker or userns-remap, so that container root is not
host root. On an unprivileged LXC host it already is not.

The container does not need `privileged` or `cap_add: SYS_ADMIN`. Do not add
them.

## Upgrading

```sh
docker compose pull && docker compose up -d
```

Use `docker compose up -d --build` when building from source. Volumes are kept;
the database migrates on start and refuses to start when it is newer than the
daemon.
