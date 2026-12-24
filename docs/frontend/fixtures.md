# Fixtures mode for the frontend

`dune serve --fixtures` serves fake but live data over the real protocol.
It is the scenario of `docs/design/reference/main-screen-v9.html`.
All names and texts are invented. Nothing is stored or real.

## Run it

```sh
dune owner set-password --data-dir /tmp/dune-fixtures
dune serve --fixtures --data-dir /tmp/dune-fixtures \
  --listen 127.0.0.1:7420 \
  --allowed-origin http://localhost:5173 \
  --insecure-http
```

`--insecure-http` is needed because the dev server uses plain HTTP.
Use it only on a trusted network. The server logs a warning at start.

## Log in

Send `POST /v1/auth/login` with this JSON body:

```json
{ "password": "<your password>", "device_name": "web-dev" }
```

The answer sets the `dune_device` cookie and returns a `device_id`.
Use the cookie, or send `Authorization: Bearer <token>`, on the WebSocket.

## Connect

1. Open `ws://127.0.0.1:7420/v1/ws`.
2. Send a text frame: `{"type":"hello","protocol":1,"client":"web","resume_from":null}`.
3. Read the `welcome` frame. `fixtures` is `true` in this mode.
4. Send commands as `{"type":"command","id":"1","command":{"kind":"project.list"}}`.
5. Read each `result` event. Its `id` matches your command.

To resume after a disconnect, send the last `seq` you saw as `resume_from`.
A `resync` event means you must reload your state.

## Commands

| Command | Reply |
| --- | --- |
| `project.list` | the projects `club-device`, `dune`, `infra` |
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
- `work_item.updated`: item `wi-003` goes `ready`, `in_progress`, `review`, `done`, then resets.
- `message.posted`: every 5th tick, a Development agent posts in `thr-wa-login`.
  Two `message.seen` events follow. These messages are not kept: `thread.messages` does not return them.

## Types

The generated TypeScript types are in `web/src/lib/proto/`.
Regenerate them with the project gate. Do not edit them by hand.
