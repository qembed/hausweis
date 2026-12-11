#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${IDENTITY_BASE_URL:-http://127.0.0.1:18081}"
PROTO_FILE="proto/hausweis/identity/v1/identity_service.proto"
PACKAGE="hausweis.identity.v1"
SERVICE="${BASE_URL}/hausweis.identity.v1.IdentityService"
EMAIL="ci-${GITHUB_RUN_ID:-local}@example.test"
PASSWORD="initial secure passphrase 2026"
NEW_PASSWORD="replacement secure passphrase 2026"

compose() {
  docker compose --env-file .env --env-file infrastructure/versions.env \
    -f infrastructure/compose/docker-compose.yml \
    -f /tmp/identity-ci.override.yml "$@"
}

rpc() {
  local method="$1" request_type="$2" response_type="$3" message="$4" expected="$5"
  printf '%s\n' "$message" | protoc -I proto -I /usr/include --encode="${PACKAGE}.${request_type}" "$PROTO_FILE" > /tmp/identity-request.pb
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
    protoc -I proto -I /usr/include --decode="${PACKAGE}.${response_type}" "$PROTO_FILE" < /tmp/identity-response.pb
  fi
}

outbox_token() {
  local event_type="$1"
  local encoded decoded
  encoded="$(compose exec -T -e "SQL=SELECT encode(payload, 'base64') FROM outbox_events WHERE event_type = '${event_type}' ORDER BY occurred_at DESC LIMIT 1" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
  [[ -n "$encoded" ]] || { echo "missing outbox event: ${event_type}" >&2; return 1; }
  decoded="$(printf '%s' "$encoded" | base64 -d | protoc -I proto -I /usr/include --decode="${PACKAGE}.IdentityOutboxPayload" "$PROTO_FILE")"
  printf '%s\n' "$decoded" | sed -n 's/^token: "\(.*\)"$/\1/p'
}

echo "1/8 Register account"
rpc Register RegisterRequest RegisterResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\" display_name: \"CI Smoke\"" 200 >/tmp/register.txt
grep -q 'ACCOUNT_STATUS_PENDING_VERIFICATION' /tmp/register.txt

echo "2/8 Reject login until email verification"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 401 >/dev/null

echo "3/8 Verify email from transactional outbox"
VERIFY_TOKEN="$(outbox_token identity.email_verification.requested)"
[[ -n "$VERIFY_TOKEN" ]]
rpc VerifyEmail VerifyEmailRequest VerifyEmailResponse "token: \"${VERIFY_TOKEN}\"" 200 | grep -q 'verified: true'

echo "4/8 Login and rotate refresh token"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 200 >/tmp/login.txt
REFRESH_TOKEN="$(sed -n 's/^refresh_token: "\(.*\)"$/\1/p' /tmp/login.txt)"
[[ -n "$REFRESH_TOKEN" ]]
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${REFRESH_TOKEN}\"" 200 >/tmp/refresh.txt
ROTATED_TOKEN="$(sed -n 's/^refresh_token: "\(.*\)"$/\1/p' /tmp/refresh.txt)"
[[ -n "$ROTATED_TOKEN" ]]
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${REFRESH_TOKEN}\"" 401 >/dev/null
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${ROTATED_TOKEN}\"" 401 >/dev/null

echo "5/8 Create a fresh session and logout"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 200 >/tmp/login2.txt
LOGOUT_TOKEN="$(sed -n 's/^refresh_token: "\(.*\)"$/\1/p' /tmp/login2.txt)"
[[ -n "$LOGOUT_TOKEN" ]]
rpc Logout LogoutRequest LogoutResponse "refresh_token: \"${LOGOUT_TOKEN}\"" 200 | grep -q 'revoked: true'

echo "6/8 Request password reset without account disclosure"
rpc RequestPasswordReset RequestPasswordResetRequest RequestPasswordResetResponse "email: \"${EMAIL}\"" 200 | grep -q 'accepted: true'

echo "7/8 Reset password from transactional outbox"
RESET_TOKEN="$(outbox_token identity.password_reset.requested)"
[[ -n "$RESET_TOKEN" ]]
rpc ResetPassword ResetPasswordRequest ResetPasswordResponse "token: \"${RESET_TOKEN}\" new_password: \"${NEW_PASSWORD}\"" 200 | grep -q 'reset: true'

echo "8/8 Verify old password rejected and new password accepted"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 401 >/dev/null
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${NEW_PASSWORD}\"" 200 >/dev/null

echo "Identity lifecycle smoke test passed."