# Fixtures mode for the frontend

`dune serve --fixtures` serves fake but live data over the real protocol.
It is the scenario of `docs/design/reference/main-screen-v9.html`.
All names and texts are invented. Nothing is stored or real.

## Run it

Start the daemon on loopback:

```sh
dune owner set-password --data-dir /tmp/dune-fixtures
dune serve --fixtures --data-dir /tmp/dune-fixtures \
  --listen 127.0.0.1:7420 \
  --allowed-origin http://localhost:5173 \
  --insecure-http
```

Then start the web dev server with the proxy:

```sh
cd web && DUNE_DAEMON_URL=http://127.0.0.1:7420 bun run dev
```

Open `http://localhost:5173`. The Vite proxy forwards `/v1` (HTTP and
WebSocket) to the daemon, so the browser only talks to its own origin. The
daemon sends no CORS headers and the cookie is `SameSite=Strict`: a page on
`localhost:5173` cannot log in to `127.0.0.1:7420` directly. The proxy keeps
the browser's `Origin: http://localhost:5173`, which is why the daemon allows
that origin.

`--insecure-http` is needed because the dev server uses plain HTTP, and a
`Secure` cookie is not kept there. With `DUNE_HTTPS=1` the dev server uses
HTTPS: drop `--insecure-http` and allow `https://localhost:5173` instead.
Use `--insecure-http` only on a trusted network. The server logs a warning at
start.

## Log in

In the browser, send `POST /v1/auth/login` (same origin, through the proxy)
with this JSON body:

```json
{ "password": "<your password>", "device_name": "web-dev" }
```

The answer sets the `dune_device` cookie and returns a `device_id`. The
browser sends the cookie on the WebSocket upgrade by itself.

Clients that are not browsers (scripts, tests, a native app) can skip the
proxy: log in at `http://127.0.0.1:7420/v1/auth/login`, take the token from
the `dune_device` cookie and open `ws://127.0.0.1:7420/v1/ws` with
`Authorization: Bearer <token>` and no `Origin` header.

## Connect

1. Open `/v1/ws` on the page's own origin (`ws://localhost:5173/v1/ws`).
2. Send a text frame:
   `{"type":"hello","protocol":1,"client":"web","resume_from":null,"resume_run":null}`.
3. Read the `welcome` frame. `fixtures` is `true` in this mode. Keep its
   `run_id`.
4. Send commands as `{"type":"command","id":"1","command":{"kind":"project.list"}}`.
5. Read each `result` event. Its `id` matches your command.

## Sequence numbers and resume

Every broadcast event has a `seq` that grows by one. Events meant only for
your connection carry `seq` 0: `result`, `error` and `resync`. Never store
seq 0 as the last seen `seq`.

The `seq` counter restarts at 1 each time the daemon starts, and each start
has a new random `run_id`. To resume after a disconnect, send the last `seq`
you saw as `resume_from` and the `run_id` of the `welcome` it came with as
`resume_run`. The daemon replays what you missed. If `resume_run` is missing
or names another run (the daemon restarted), or the `seq` is too old, the
daemon sends `resync` instead: reload your state with the list commands and
continue from its `head_seq`.

## Protocol evolution

Newer daemons may add values to enums: a new agent status, thread kind, tool
status, inbox kind, work item kind or state, machine kind, message part kind
or event type. Clients must not fail on a value they do not know. Render it
generically (for example a neutral badge with the raw value, or skip an
unknown message part) and keep going. Unknown fields in objects must also be
ignored. The Rust types decode such values as `Unknown`; the TypeScript types
list only the known values, so code that switches on them needs a default
branch.

## Commands

| Command | Reply |
| --- | --- |
| `project.list` | the projects `club-device`, `dune`, `infra`; `pending_for_owner` counts the project's inbox items and `agents_working` its agents with status `working` (derived, so they match `inbox.list` and `team.list`) |
| `team.list` (`project_id`) | teams and agents; only `club-device` has teams |
| `thread.list` (`project_id`) | threads of the project |
| `thread.messages` (`thread_id`, `before`, `limit`) | the newest `limit` messages older than `before`, oldest first, and `has_more` |
| `inbox.list` | three items: plan, deploy, merge |
| `work_item.list` (`project_id`) | work items; `club-device` has one per state |
| `machine.list` | `build-box`, `devbox`, `mac`, `prod` |

Thread ids: `thr-wa-login`, `thr-nginx-rate-limit`, `thr-fuzz-adb`.
Message ids look like `msg-001`.

## Live events

The script publishes events every 2 seconds. Change this with `--fixtures-tick-ms`.

- `machine.updated`: new usage for `build-box` and `devbox`, every tick.
- `agent.updated`: Leo's activity goes `fuzz 3/12` to `fuzz 12/12`, then starts again.
- `work_item.updated`: item `wi-003` (which starts `ready`) goes `in_progress`, `review`, `done`, `ready`, then repeats, so every event is a real change.
- `message.posted`: every 5th tick, a Development agent posts in `thr-wa-login`.
  Two `message.seen` events follow. The messages are kept: `thread.messages` returns them after the static ones (the last 200 per thread; older ones are dropped, and paging `before` an evicted id returns an empty page).

## Types

The generated TypeScript types are in `web/src/lib/proto/`.
Regenerate them with the project gate. Do not edit them by hand.
