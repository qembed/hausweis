#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${IDENTITY_BASE_URL:-http://127.0.0.1:18081}"
PROTO_FILE="proto/hausweis/identity/v1/identity_service.proto"
PACKAGE="hausweis.identity.v1"
SERVICE="${BASE_URL}/hausweis.identity.v1.IdentityService"
COMPOSE=(docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml -f /tmp/identity-ci.override.yml)
EMAIL="ci-${GITHUB_RUN_ID:-local}@example.test"
PASSWORD="initial secure passphrase 2026"
NEW_PASSWORD="replacement secure passphrase 2026"

rpc() {
  local method="$1" request_type="$2" response_type="$3" message="$4" expected="$5"
  printf '%s\n' "$message" | protoc -I proto --encode="${PACKAGE}.${request_type}" "$PROTO_FILE" > /tmp/identity-request.pb
  local status
  status="$(curl -sS -o /tmp/identity-response.pb -w '%{http_code}' -X POST \
    -H 'Content-Type: application/proto' \
    --data-binary @/tmp/identity-request.pb "${SERVICE}/${method}")"
  if [[ "$status" != "$expected" ]]; then
    echo "Identity RPC ${method}: expected HTTP ${expected}, got ${status}" >&2
    cat /tmp/identity-response.pb >&2
    return 1
  fi
  if [[ "$expected" == "200" ]]; then
    protoc -I proto --decode="${PACKAGE}.${response_type}" "$PROTO_FILE" < /tmp/identity-response.pb
  fi
}

outbox_token() {
  local event_type="$1"
  local encoded decoded
  encoded="$("${COMPOSE[@]}" exec -T -e "SQL=SELECT encode(payload, 'base64') FROM outbox_events WHERE event_type = '$event_type' ORDER BY occurred_at DESC LIMIT 1" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
