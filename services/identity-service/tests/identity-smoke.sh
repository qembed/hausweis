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

seed_test_token() {
  local table="$1" token="$2" user_id="$3" ttl="$4"
  local token_digest sql
  token_digest="$(printf '%s' "$token" | sha256sum | awk '{print $1}')"
  sql="INSERT INTO ${table} (id,user_id,token_hash,expires_at) VALUES (md5(random()::text)::uuid, '${user_id}'::uuid, decode('${token_digest}', 'hex'), now() + make_interval(secs => ${ttl}::int))"
  compose exec -T -e "SQL=$sql" postgres sh -ec '
    PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -v ON_ERROR_STOP=1 -c "$SQL"
  '
}

echo "1/8 Register account"
rpc Register RegisterRequest RegisterResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\" display_name: \"CI Smoke\"" 200 >/tmp/register.txt
grep -q 'ACCOUNT_STATUS_PENDING_VERIFICATION' /tmp/register.txt
USER_ID="$(sed -n 's/^user_id: "\(.*\)"$/\1/p' /tmp/register.txt)"
[[ -n "$USER_ID" ]]
DELIVERY_BYTES="$(compose exec -T postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "SELECT octet_length(encrypted_payload) FROM identity_notification_deliveries WHERE delivery_type = '\''email_verification'\'' ORDER BY created_at DESC LIMIT 1"')"
[[ "$DELIVERY_BYTES" -ge 28 ]]

echo "2/8 Reject login until email verification"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 401 >/dev/null

echo "3/8 Verify email using an isolated test token fixture"
VERIFY_TOKEN="ci-verification-token-${GITHUB_RUN_ID:-local}"
seed_test_token email_verification_tokens "$VERIFY_TOKEN" "$USER_ID" 86400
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

echo "7/8 Reset password using an isolated test token fixture"
RESET_TOKEN="ci-password-reset-token-${GITHUB_RUN_ID:-local}"
seed_test_token password_reset_tokens "$RESET_TOKEN" "$USER_ID" 1800
rpc ResetPassword ResetPasswordRequest ResetPasswordResponse "token: \"${RESET_TOKEN}\" new_password: \"${NEW_PASSWORD}\"" 200 | grep -q 'reset: true'

echo "8/8 Verify old password rejected and new password accepted"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 401 >/dev/null
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${NEW_PASSWORD}\"" 200 >/dev/null

echo "Identity lifecycle smoke test passed."