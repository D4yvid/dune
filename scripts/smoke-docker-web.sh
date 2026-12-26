#!/usr/bin/env bash
# Web checks for scripts/smoke-docker.sh, which sources this file after
# scripts/smoke-docker-worktrees.sh and provides `in_dune` and the owner password
# `smoke-test-pw`. The stack publishes port 17420 and allows the origin
# http://127.0.0.1:17420 (DUNE_ALLOWED_ORIGINS); the checks run inside the container.

web_base=http://127.0.0.1:7420
web_origin=http://127.0.0.1:17420

# Prints the status line and lower-cased headers of a GET of $1 (a path).
web_head() {
  in_dune dune curl -sS -o /dev/null -D - "$web_base$1" | tr -d '\r' | tr '[:upper:]' '[:lower:]'
}

# Fails unless the response head $2 of $1 has the line $3 (a fixed string).
web_expect() {
  grep -qFx -- "$3" <<< "$2" \
    || { echo "smoke failed: $1: expected '$3', got: $2" >&2; exit 1; }
}

# Prints the status code of a WebSocket upgrade from $1 (an origin) with the
# extra curl arguments after it. A 101 keeps the connection open, so curl is
# cut after two seconds; the code is still reported.
web_upgrade() {
  local origin=$1

  shift
  in_dune dune curl -s -o /dev/null -m 2 -w '%{http_code}' \
    -H "Origin: $origin" -H 'Connection: Upgrade' -H 'Upgrade: websocket' \
    -H 'Sec-WebSocket-Version: 13' -H 'Sec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==' \
    "$@" "$web_base/v1/ws" || true
}

check_web() {
  local page head asset cookie status code has_worker

  echo "==> the daemon serves the PWA with cache headers"
  page=$(in_dune dune curl -fsS "$web_base/")
  head=$(web_head /)
  web_expect / "$head" 'http/1.1 200 ok'
  grep -q '^content-type: text/html' <<< "$head" \
    || { echo "smoke failed: / is not text/html: $head" >&2; exit 1; }
  web_expect / "$head" 'cache-control: no-cache'

  asset=$(grep -o '/_app/immutable/[^"'"'"' )]*' <<< "$page" | head -n 1)
  [ -n "$asset" ] || { echo "smoke failed: no /_app/immutable URL in /" >&2; exit 1; }
  web_expect "$asset" "$(web_head "$asset")" \
    'cache-control: public, max-age=31536000, immutable'

  has_worker=$(in_dune dune sh -c 'test -f /usr/share/dune/web/service-worker.js && echo yes || echo no') \
    || { echo "smoke failed: cannot look for the service worker" >&2; exit 1; }
  case "$has_worker" in yes | no) ;; *) echo "smoke failed: service worker probe said '$has_worker'" >&2; exit 1 ;; esac
  if [ "$has_worker" = yes ]; then
    head=$(web_head /service-worker.js)
    web_expect /service-worker.js "$head" 'http/1.1 200 ok'
    web_expect /service-worker.js "$head" 'cache-control: no-cache'
  else
    echo "no service worker in this build, skipped"
  fi

  head=$(web_head /p/smoke/docs)
  web_expect /p/smoke/docs "$head" 'http/1.1 200 ok'
  grep -q '^content-type: text/html' <<< "$head" \
    || { echo "smoke failed: /p/smoke/docs is not text/html: $head" >&2; exit 1; }

  head=$(web_head /_app/immutable/missing.js)
  web_expect /_app/immutable/missing.js "$head" 'http/1.1 404 not found'

  echo "==> the session check and the WebSocket origin check"
  cookie=$(in_dune dune curl -sS -o /dev/null -D - -H 'content-type: application/json' \
    -d '{"password":"smoke-test-pw","device_name":"smoke-web"}' "$web_base/v1/auth/login" \
    | tr -d '\r' | sed -n 's/^[Ss]et-[Cc]ookie: \(dune_device=[^;]*\).*/\1/p')
  [ -n "$cookie" ] || { echo "smoke failed: no device cookie for the web checks" >&2; exit 1; }
  status=$(in_dune dune curl -sS -o /dev/null -w '%{http_code}' -H "Cookie: $cookie" \
    "$web_base/v1/auth/session")
  [ "$status" = 200 ] || { echo "smoke failed: /v1/auth/session is $status" >&2; exit 1; }

  code=$(web_upgrade http://evil.invalid -H "Cookie: $cookie")
  [ "$code" = 403 ] || { echo "smoke failed: an unlisted origin got $code, not 403" >&2; exit 1; }
  code=$(web_upgrade "$web_origin" -H "Cookie: $cookie")
  [ "$code" = 101 ] || { echo "smoke failed: the allowed origin got $code, not 101" >&2; exit 1; }
  echo "origin check: evil.invalid 403, $web_origin 101"
}
