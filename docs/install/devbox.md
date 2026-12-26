# Deploying on a devbox with a domain and TLS

This recipe puts Caddy on the host in front of the dune container, so you
reach the PWA at `https://<domain>` from your phone and laptop. Caddy gets and
renews the certificate by itself. Placeholders: `<domain>` is your domain,
`<devbox>` is the machine that runs Docker.

Read `docs/install/docker.md` first: it covers the compose stack, the owner
password and the settings used below.

## 1. DNS

Add an A record (and an AAAA record if the devbox has IPv6) for `<domain>`
that points at `<devbox>`. Open ports 80 and 443 on the devbox: Let's Encrypt
reaches port 80 or 443 to issue the certificate.

## 2. Caddy on the host

Install Caddy from your distribution's package. Put this in
`/etc/caddy/Caddyfile`, then run `sudo systemctl reload caddy`:

```
<domain> {
    reverse_proxy 127.0.0.1:7420
    header Strict-Transport-Security "max-age=31536000"
}
```

Caddy gets and renews the certificate, upgrades WebSockets, and sets
`X-Forwarded-For`.

## 3. dune's `.env`

In a `.env` file next to `compose.yaml`:

```sh
DUNE_BIND=127.0.0.1
DUNE_ALLOWED_ORIGINS=https://<domain>
DUNE_TRUSTED_PROXIES=172.30.42.1
```

Leave `DUNE_INSECURE_HTTP` unset: the page is on HTTPS, so the device cookie
keeps its `Secure` flag. `172.30.42.1` is the gateway of the `dune` network,
which is where connections through the published port come from; change it if
you changed `DUNE_GATEWAY`. Then:

```sh
docker compose up -d --build
```

The image builds the PWA and the daemon serves it from `DUNE_WEB_DIR`.

## 4. Check it

```sh
curl -sI https://<domain>/
```

Expect `200` and `cache-control: no-cache`. Then the WebSocket, from your
domain's origin and with no token:

```sh
curl -si -H 'Origin: https://<domain>' -H 'Connection: Upgrade' \
  -H 'Upgrade: websocket' -H 'Sec-WebSocket-Version: 13' \
  -H 'Sec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==' --http1.1 https://<domain>/v1/ws
```

`--http1.1` matters: over HTTP/2 curl drops the `Connection` and `Upgrade`
headers and dune answers `400` whatever the origin. Expect `401`: the origin is
allowed and only the token is missing, so the setup is fine. A `403` means the
origin is not in `DUNE_ALLOWED_ORIGINS`. A `400` means the upgrade headers did
not reach dune (a proxy problem).

## 5. Engines and profiles

Until the PWA has screens for them:

- Install Claude Code and Codex by hand (the commands in `docker.md`, "Install
  an engine"; through the API once plan 3 Task 13 lands).
- Log in to each with the account `default`.
- Create a profile for each with `dune client`, for example:

  ```json
  {"kind":"engine.profile.add","name":"claude-code","engine":"claude-code","account":"default","model":null,"command":null}
  ```

  and the same with `codex` for the name and the engine. `docker.md`, "Create
  a profile and a session", has the exact `docker compose exec -T -u dune dune
  dune client …` lines.

## 6. What is live in this build

The daemon serves the PWA and the sign-in works against it. The PWA still
runs on its local demo adapters: Home, projects, teams, machines and settings
show demo data, and onboarding is simulated and kept in the browser. Live
conversations with real agents arrive with the next skeleton task.

## 7. Troubleshooting

- The page says "offline" forever: run the WebSocket check above. A `403`
  means the origin is not listed in `DUNE_ALLOWED_ORIGINS`; a `400` means the
  proxy drops the upgrade headers; `401` means the setup is fine.
- A login that does not stick: the page is not on HTTPS, and the cookie is
  `Secure`.
- Every client looks like the proxy in the logs and shares one rate-limit
  budget: set `DUNE_TRUSTED_PROXIES` to the gateway address.
