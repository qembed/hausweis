#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${IDENTITY_BASE_URL:-http://127.0.0.1:18081}"
PROTO_FILE="proto/hausweis/identity/v1/identity_service.proto"
PACKAGE="hausweis.identity.v1"
SERVICE="${BASE_URL}/hausweis.identity.v1.IdentityService"
EMAIL="ci-${GITHUB_RUN_ID:-local}@example.test"
PASSWORD="attacker chosen passphrase 2026"
OWNER_PASSWORD="mailbox owner chosen passphrase 2026"
NEW_PASSWORD="replacement secure passphrase 2026"
CLIENT_IP="198.51.100.10"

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
    --data-binary @/tmp/identity-request.pb -H "X-Forwarded-For: ${CLIENT_IP}" "${SERVICE}/${method}")"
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

echo "1/9 Register account without disclosing or mutating existing accounts"
rpc Register RegisterRequest RegisterResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\" display_name: \"CI Smoke attacker\"" 200 >/tmp/register.txt
grep -q 'ACCOUNT_STATUS_PENDING_VERIFICATION' /tmp/register.txt
USER_ID_SQL="SELECT id FROM accounts WHERE email_normalized='${EMAIL}'"
USER_ID="$(compose exec -T -e "SQL=$USER_ID_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -v ON_ERROR_STOP=1 -Atc "$SQL"')"
[[ -n "$USER_ID" ]]
OLD_VERIFY_TOKEN="ci-old-verification-token-${GITHUB_RUN_ID:-local}"
seed_test_token email_verification_tokens "$OLD_VERIFY_TOKEN" "$USER_ID" 86400
ACTIVE_TOKENS_SQL="SELECT count(*) FROM email_verification_tokens WHERE user_id='${USER_ID}'::uuid AND consumed_at IS NULL"
ACTIVE_TOKENS_BEFORE="$(compose exec -T -e "SQL=$ACTIVE_TOKENS_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
rpc Register RegisterRequest RegisterResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\" display_name: \"CI Smoke owner\"" 200 >/tmp/register-retry.txt
grep -q 'ACCOUNT_STATUS_PENDING_VERIFICATION' /tmp/register-retry.txt
! grep -q '^user_id:' /tmp/register-retry.txt
ACTIVE_TOKENS_AFTER="$(compose exec -T -e "SQL=$ACTIVE_TOKENS_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
[[ "$ACTIVE_TOKENS_BEFORE" == "$ACTIVE_TOKENS_AFTER" ]]
DISPLAY_NAME_SQL="SELECT display_name FROM accounts WHERE id='${USER_ID}'::uuid"
DISPLAY_NAME="$(compose exec -T -e "SQL=$DISPLAY_NAME_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
[[ "$DISPLAY_NAME" == "CI Smoke attacker" ]]
DELIVERY_BYTES="$(compose exec -T postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "SELECT octet_length(encrypted_payload) FROM identity_notification_deliveries WHERE delivery_type = '\''email_verification'\'' ORDER BY created_at DESC LIMIT 1"')"
[[ "$DELIVERY_BYTES" -ge 28 ]]

echo "2/9 Reject login until the mailbox owner verifies the address"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${NEW_PASSWORD}\"" 401 >/dev/null

echo "3/9 Resend verification refreshes pending-account lifetime without disclosing account existence"
PENDING_AGE_SQL="UPDATE accounts SET updated_at=now()-interval '47 hours' WHERE id='${USER_ID}'::uuid"
compose exec -T -e "SQL=$PENDING_AGE_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -v ON_ERROR_STOP=1 -c "$SQL"'
rpc ResendVerification ResendVerificationRequest ResendVerificationResponse "email: \"${EMAIL}\"" 200 | grep -q 'accepted: true'
rpc ResendVerification ResendVerificationRequest ResendVerificationResponse "email: \"unknown-${EMAIL}\"" 200 | grep -q 'accepted: true'
# The resend replaces the stale queued verification message; an immediate
# repeat is accepted generically but must not add another delivery.
rpc ResendVerification ResendVerificationRequest ResendVerificationResponse "email: \"${EMAIL}\"" 200 | grep -q 'accepted: true'
DELIVERY_COUNT="$(compose exec -T postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "SELECT count(*) FROM identity_notification_deliveries WHERE delivery_type = '\''email_verification'\'' AND delivered_at IS NULL AND expires_at>now()"')"
[[ "$DELIVERY_COUNT" == 1 ]]
PENDING_AGE_SQL="SELECT extract(epoch FROM (now()-updated_at))::bigint FROM accounts WHERE id='${USER_ID}'::uuid"
PENDING_AGE_SECONDS="$(compose exec -T -e "SQL=$PENDING_AGE_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -v ON_ERROR_STOP=1 -Atc "$SQL"')"
[[ "$PENDING_AGE_SECONDS" -ge 0 && "$PENDING_AGE_SECONDS" -lt 60 ]]

echo "4/9 Verify email using an isolated test token fixture"
VERIFY_TOKEN="ci-verification-token-${GITHUB_RUN_ID:-local}"
seed_test_token email_verification_tokens "$VERIFY_TOKEN" "$USER_ID" 86400
rpc VerifyEmail VerifyEmailRequest VerifyEmailResponse "token: \"${VERIFY_TOKEN}\" password: \"${OWNER_PASSWORD}\"" 200 | grep -q 'verified: true'

echo "5/9 Aggregate email and IP spraying throttles do not permanently lock out the account"
for attempt in $(seq 1 6); do
  rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 401 >/dev/null
done
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${OWNER_PASSWORD}\"" 401 >/dev/null
# A different source cannot bypass the short email-wide cooldown immediately.
sleep 6
CLIENT_IP="198.51.100.11"
# Spray many distinct email addresses from one source to exercise the IP-wide counter.
for attempt in $(seq 1 31); do
  rpc Login LoginRequest LoginResponse "email: \"spray-${attempt}-${GITHUB_RUN_ID:-local}@example.test\" password: \"${PASSWORD}\"" 401 >/dev/null
done
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${OWNER_PASSWORD}\"" 401 >/dev/null
CLIENT_IP="198.51.100.12"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${OWNER_PASSWORD}\"" 200 >/tmp/login.txt
REFRESH_TOKEN="$(sed -n 's/^refresh_token: \"\(.*\)\"$/\1/p' /tmp/login.txt)"
[[ -n "$REFRESH_TOKEN" ]]
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${REFRESH_TOKEN}\"" 200 >/tmp/refresh.txt
ROTATED_TOKEN="$(sed -n 's/^refresh_token: \"\(.*\)\"$/\1/p' /tmp/refresh.txt)"
[[ -n "$ROTATED_TOKEN" ]]
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${REFRESH_TOKEN}\"" 200 >/tmp/refresh-retry.txt
RETRY_TOKEN="$(sed -n 's/^refresh_token: \"\(.*\)\"$/\1/p' /tmp/refresh-retry.txt)"
[[ "$RETRY_TOKEN" == "$ROTATED_TOKEN" ]]

echo "6/9 Replay revokes only the affected device family"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${OWNER_PASSWORD}\"" 200 >/tmp/login2.txt
OTHER_DEVICE_TOKEN="$(sed -n 's/^refresh_token: \"\(.*\)\"$/\1/p' /tmp/login2.txt)"
[[ -n "$OTHER_DEVICE_TOKEN" ]]
sleep 16
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${REFRESH_TOKEN}\"" 401 >/dev/null
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${ROTATED_TOKEN}\"" 401 >/dev/null
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${OTHER_DEVICE_TOKEN}\"" 200 >/tmp/other-device-refresh.txt
OTHER_DEVICE_ROTATED="$(sed -n 's/^refresh_token: \"\(.*\)\"$/\1/p' /tmp/other-device-refresh.txt)"
rpc Logout LogoutRequest LogoutResponse "refresh_token: \"${OTHER_DEVICE_ROTATED}\"" 200 | grep -q 'revoked: true'

echo "7/9 Request password reset without account disclosure or invalidating prior links"
PRIOR_RESET_TOKEN="ci-prior-password-reset-token-${GITHUB_RUN_ID:-local}"
seed_test_token password_reset_tokens "$PRIOR_RESET_TOKEN" "$USER_ID" 1800
rpc RequestPasswordReset RequestPasswordResetRequest RequestPasswordResetResponse "email: \"${EMAIL}\"" 200 | grep -q 'accepted: true'
rpc RequestPasswordReset RequestPasswordResetRequest RequestPasswordResetResponse "email: \"unknown-${EMAIL}\"" 200 | grep -q 'accepted: true'
PRIOR_RESET_SQL="SELECT consumed_at IS NULL FROM password_reset_tokens WHERE token_hash=decode('$(printf '%s' "$PRIOR_RESET_TOKEN" | sha256sum | awk '{print $1}')','hex')"
PRIOR_RESET_ACTIVE="$(compose exec -T -e "SQL=$PRIOR_RESET_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
[[ "$PRIOR_RESET_ACTIVE" == "t" ]]

echo "8/9 Reset password using an isolated test token fixture"
RESET_TOKEN="ci-password-reset-token-${GITHUB_RUN_ID:-local}"
seed_test_token password_reset_tokens "$RESET_TOKEN" "$USER_ID" 1800
rpc ResetPassword ResetPasswordRequest ResetPasswordResponse "token: \"${RESET_TOKEN}\" new_password: \"${NEW_PASSWORD}\"" 200 | grep -q 'reset: true'

echo "9/9 Verify replaced and reset passwords"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 401 >/dev/null
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${NEW_PASSWORD}\"" 200 >/dev/null

echo "Identity lifecycle smoke test passed."
