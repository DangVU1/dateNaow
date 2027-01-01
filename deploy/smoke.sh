#!/usr/bin/env bash
# Starts the production stack from two local images and checks it from outside:
#   ./deploy/smoke.sh [--keep] <backend-image> <web-image> <tag>
# It uses its own Compose project (datenaow-smoke), throwaway secrets and
# volumes, and needs ports 80 and 443. --keep leaves the stack running.
set -euo pipefail

# Git Bash on Windows would rewrite container paths such as /assets.
export MSYS_NO_PATHCONV=1

keep=false
if [[ ${1:-} == --keep ]]; then
  keep=true
  shift
fi
if [[ $# -ne 3 ]]; then
  echo "usage: $0 [--keep] <backend-image> <web-image> <tag>" >&2
  exit 2
fi

cd "$(dirname "$0")"
project=datenaow-smoke
clients=("$project-client-a" "$project-client-b")
curl_image=curlimages/curl:8.24.0
# Ignored by Git (.env.*). A relative path also works for docker.exe.
env_file=.env.smoke
base=https://localhost
export COMPOSE_PROJECT_NAME=$project COMPOSE_ENV_FILES=$env_file

# A value exported in the caller's shell would win over the files used here.
unset COMPOSE_FILE COMPOSE_PROFILES APP_DOMAIN IMAGE_TAG BACKEND_IMAGE WEB_IMAGE HSTS_MAX_AGE POSTGRES_PASSWORD \
  JWT_SECRET KEYWORD_USER_SECRET SMTP_HOST SMTP_PORT SMTP_TLS SMTP_USERNAME \
  SMTP_PASSWORD SMTP_FROM

fail() {
  echo "FAIL: $*" >&2
  exit 1
}
ok() { echo "ok: $*"; }

# Removes only what this script made. -f: a missing container is no error.
remove_stack() {
  docker rm -f "${clients[@]}" >/dev/null 2>&1 || true
  docker compose --progress quiet down --volumes --remove-orphans
}

finish() {
  local code=$?
  trap - EXIT
  if [[ $code -ne 0 ]]; then
    docker compose ps -a >&2 || true
    docker compose logs --no-color --tail 40 >&2 || true
  fi
  if $keep && [[ $code -eq 0 ]]; then
    docker rm -f "${clients[@]}" >/dev/null 2>&1 || true
    echo "The stack is still running. To use it, from deploy/:"
    echo "  export COMPOSE_PROJECT_NAME=$project COMPOSE_ENV_FILES=$env_file"
    echo "  docker compose down --volumes && rm $env_file   # when finished"
  elif remove_stack; then
    rm -f "$env_file"
  else
    # `down` needs the file, so it stays.
    echo "Could not remove $project; see the lines above. Kept deploy/$env_file." >&2
    [[ $code -ne 0 ]] || code=1
  fi
  exit "$code"
}

(
  umask 077
  cat >"$env_file" <<EOF
APP_DOMAIN=localhost
IMAGE_TAG=$3
BACKEND_IMAGE=$1
WEB_IMAGE=$2
# 0: a browser must not force http://localhost:5173 to HTTPS later.
HSTS_MAX_AGE=0
POSTGRES_PASSWORD=$(openssl rand -hex 32)
JWT_SECRET=$(openssl rand -hex 32)
KEYWORD_USER_SECRET=$(openssl rand -hex 32)
SMTP_HOST=smtp.invalid
SMTP_PORT=587
SMTP_TLS=starttls
SMTP_USERNAME=smoke
SMTP_PASSWORD=smoke
SMTP_FROM=no-reply@example.test
EOF
)
trap finish EXIT
# Commands that stop the script without a message of their own.
trap 'echo "FAIL: line $LINENO: $BASH_COMMAND" >&2' ERR
# Left over from an earlier --keep or an interrupted run.
remove_stack

for port in 80 443; do
  if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
    fail "port $port is in use; stop that program yourself, then run this again"
  fi
done

docker compose --progress quiet up -d --wait --wait-timeout 180

# Response headers and status line without CR, then the body.
get() { curl -sSk -i --max-time 20 "$@" | tr -d '\r'; }
status() { sed -n '1s/^[^ ]* \([0-9]*\).*/\1/p' <<<"$1"; }
has() { grep -qiE -- "$2" <<<"$1"; }

expect_status() { # name, response, status
  [[ $(status "$2") == "$3" ]] || fail "$1: expected $3, got: $(head -n 1 <<<"$2")"
}
expect_has() { # name, response, regex
  has "$2" "$3" || fail "$1: missing $3"
}
expect_security_headers() { # name, response
  local header
  for header in \
    '^strict-transport-security: max-age=0$' \
    "^content-security-policy: default-src 'self';.*frame-ancestors 'none'" \
    '^x-content-type-options: nosniff$' \
    '^referrer-policy: same-origin$' \
    '^permissions-policy: geolocation=\(self\)' \
    '^x-robots-tag: noindex$'; do
    expect_has "$1" "$2" "$header"
  done
}

# 1. Health, and plain HTTP goes to HTTPS.
res=$(get "$base/api/v1/health")
expect_status health "$res" 200
res=$(get http://localhost/)
expect_status 'http redirect' "$res" 308
expect_has 'http redirect' "$res" '^location: https://localhost/'
ok 'health and the HTTPS redirect'

# 2. The app, also on a deep link.
for path in / /date-plans/abc; do
  res=$(get "$base$path")
  expect_status "$path" "$res" 200
  expect_has "$path" "$res" '^content-type: text/html'
  expect_has "$path" "$res" '^cache-control: no-cache$'
  expect_has "$path" "$res" '<div id="root">'
  expect_security_headers "$path" "$res"
done
asset=$(grep -oE '/assets/[^"]+\.js' <<<"$res" | head -n 1) || true
[[ -n $asset ]] || fail 'index.html names no script'
ok 'index.html and deep links'

# 3. Assets: a missing one is a 404, never the HTML page.
res=$(get "$base/assets/khong-co.js")
expect_status 'missing asset' "$res" 404
! has "$res" '<html|^content-type: text/html' || fail 'missing asset: got HTML'
expect_security_headers 'missing asset' "$res"
# -I: headers only, the file itself is large.
res=$(get -I "$base$asset")
expect_status "$asset" "$res" 200
expect_has "$asset" "$res" '^cache-control: .*immutable'
ok 'assets'

# 4. Unknown API path and photo.
res=$(get "$base/api/v1/khong-co")
expect_status 'unknown API path' "$res" 404
expect_has 'unknown API path' "$res" '"code":"not_found"'
res=$(get "$base/media/places/x")
expect_status 'unknown photo' "$res" 404
ok 'unknown API path and photo'

# 5. The sign-in cookie.
json='Content-Type: application/json'
res=$(get "$base/api/v1/auth/register" -H "$json" \
  -d "{\"email\":\"smoke@example.test\",\"password\":\"$(openssl rand -hex 12)\"}")
expect_status register "$res" 201
cookie=$(grep -i '^set-cookie:' <<<"$res") || fail 'register: no cookie'
for flag in Secure HttpOnly SameSite=Strict; do
  has "$cookie" "; *$flag(;|\$)" || fail "cookie: missing $flag"
done
ok 'cookie flags'

# 6. Sign-in limits count the real client address (P73). Both clients run at
# the same time, so Docker cannot give them the same address.
for client in "${clients[@]}"; do
  docker run -d --name "$client" --network "${project}_edge" \
    --entrypoint sleep "$curl_image" 300 >/dev/null
done
sign_in() { # client, forged address
  docker exec "$1" curl -sSk -o /dev/null -w '%{http_code}' --max-time 20 \
    --connect-to localhost:443:web:443 "$base/api/v1/auth/login" \
    -H "$json" -H "X-Forwarded-For: $2" \
    -d '{"email":"nobody@example.test","password":"wrong-password"}'
}
for i in 1 2 3 4 5; do
  code=$(sign_in "${clients[0]}" "203.0.113.$i")
  [[ $code == 401 ]] || fail "client A, attempt $i: expected 401, got $code"
done
code=$(sign_in "${clients[0]}" 203.0.113.6)
[[ $code == 429 ]] || fail "client A, attempt 6: expected 429, got $code (forged address accepted?)"
code=$(sign_in "${clients[1]}" 203.0.113.1)
[[ $code == 401 ]] || fail "client B: expected 401, got $code (do all clients share one address?)"
ok 'sign-in limit per real client address'

# 7. WebSocket handshake. curl keeps an accepted one open until --max-time.
handshake() {
  get --http1.1 --max-time 3 -H "Origin: $1" \
    -H 'Connection: Upgrade' -H 'Upgrade: websocket' \
    -H 'Sec-WebSocket-Version: 13' -H 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==' \
    "$base/api/v1/date-plans/01900000-0000-7000-8000-000000000000/ws" 2>/dev/null |
    tr -d '\0' || true
}
res=$(handshake "$base")
expect_status 'WebSocket, own origin' "$res" 101
res=$(handshake https://evil.example)
expect_status 'WebSocket, foreign origin' "$res" 403
ok 'WebSocket origin'

# 8. Only the web server is reachable from outside (P70).
for service in postgres backend; do
  ports=$(docker inspect -f '{{len .HostConfig.PortBindings}}' "$(docker compose ps -q "$service")")
  [[ $ports == 0 ]] || fail "$service publishes a port"
done
internal=$(docker network inspect -f '{{.Internal}}' "${project}_data")
[[ $internal == true ]] || fail 'the data network is not internal'
nets=$(docker inspect -f '{{range $name, $_ := .NetworkSettings.Networks}}{{$name}} {{end}}' \
  "$(docker compose ps -q postgres)")
[[ $nets == "${project}_data " ]] || fail "postgres is on other networks: $nets"
ok 'no published database or backend port'

# 9. make_admin is the real program, not the build stub.
code=0
out=$(docker compose exec -T backend make_admin 2>&1) || code=$?
[[ $code == 1 ]] || fail "make_admin: expected exit 1, got $code"
expect_has make_admin "$out" 'make_admin <email>'
ok 'make_admin'

# 10. Photos can be saved: the volume must belong to the backend's user.
docker compose exec -T backend \
  bash -c 'f=/app/uploads/places/.smoke; : >"$f" && rm "$f"' || fail 'uploads is not writable'
ok 'uploads is writable'

# 11. Backend down: a JSON error, and a log line without private data (P76).
docker compose --progress quiet stop backend
res=$(get "$base/api/v1/places?q=CANARYLOG&code=MEO-AAAAAA")
expect_status 'backend down' "$res" 502
expect_has 'backend down' "$res" '^content-type: application/json'
expect_has 'backend down' "$res" '"error":\{"code":"unavailable"'
# The log driver may write the line a moment after the response.
for _ in 1 2 3 4 5; do
  logs=$(docker compose logs --no-color web 2>&1)
  ! has "$logs" '/api/v1/places\?REDACTED' || break
  sleep 1
done
expect_has 'web log' "$logs" '/api/v1/places\?REDACTED'
! has "$logs" 'CANARYLOG|MEO-AAAAAA' || fail 'web log: holds the query'
ok 'backend down: JSON error and a clean log'

if $keep; then
  docker compose --progress quiet up -d --wait --wait-timeout 180
fi
echo 'Smoke test passed.'
