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

echo "1/9 Register account and safely replace unverified credentials"
rpc Register RegisterRequest RegisterResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\" display_name: \"CI Smoke attacker\"" 200 >/tmp/register.txt
grep -q 'accepted: true' /tmp/register.txt
USER_ID="$(compose exec -T -e "SQL=SELECT id FROM accounts WHERE email_normalized='${EMAIL}'" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
[[ -n "$USER_ID" ]]
OLD_VERIFY_TOKEN="ci-old-verification-token-${GITHUB_RUN_ID:-local}"
seed_test_token email_verification_tokens "$OLD_VERIFY_TOKEN" "$USER_ID" 86400
rpc Register RegisterRequest RegisterResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\" display_name: \"CI Smoke owner\"" 200 >/tmp/register-retry.txt
grep -q 'accepted: true' /tmp/register-retry.txt
rpc VerifyEmail VerifyEmailRequest VerifyEmailResponse "token: \"$OLD_VERIFY_TOKEN\"" 400 >/dev/null
DELIVERY_BYTES="$(compose exec -T postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "SELECT octet_length(encrypted_payload) FROM identity_notification_deliveries WHERE delivery_type = '\''email_verification'\'' ORDER BY created_at DESC LIMIT 1"')"
[[ "$DELIVERY_BYTES" -ge 28 ]]

echo "2/9 Reject login until the replacement email verification is completed"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${NEW_PASSWORD}\"" 401 >/dev/null

echo "3/9 Resend verification refreshes pending-account lifetime without disclosing account existence"
PENDING_AGE_SQL="UPDATE accounts SET updated_at=now()-interval '47 hours' WHERE id='${USER_ID}'::uuid"
compose exec -T -e "SQL=$PENDING_AGE_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -v ON_ERROR_STOP=1 -c "$SQL"'
rpc ResendVerification ResendVerificationRequest ResendVerificationResponse "email: \"${EMAIL}\"" 200 | grep -q 'accepted: true'
rpc ResendVerification ResendVerificationRequest ResendVerificationResponse "email: \"unknown-${EMAIL}\"" 200 | grep -q 'accepted: true'
DELIVERY_COUNT="$(compose exec -T postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "SELECT count(*) FROM identity_notification_deliveries WHERE delivery_type = '\''email_verification'\''"')"
[[ "$DELIVERY_COUNT" -ge 2 ]]
PENDING_AGE_SQL="SELECT extract(epoch FROM (now()-updated_at))::bigint FROM accounts WHERE id='${USER_ID}'::uuid"
PENDING_AGE_SECONDS="$(compose exec -T -e "SQL=$PENDING_AGE_SQL" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -v ON_ERROR_STOP=1 -Atc "$SQL"')"
[[ "$PENDING_AGE_SECONDS" -ge 0 && "$PENDING_AGE_SECONDS" -lt 60 ]]

echo "4/9 Verify email using an isolated test token fixture"
VERIFY_TOKEN="ci-verification-token-${GITHUB_RUN_ID:-local}"
seed_test_token email_verification_tokens "$VERIFY_TOKEN" "$USER_ID" 86400
rpc VerifyEmail VerifyEmailRequest VerifyEmailResponse "token: \"${VERIFY_TOKEN}\" password: \"${OWNER_PASSWORD}\"" 200 | grep -q 'verified: true'


echo "5/11 Register is enumeration-safe and has application-level email/IP limits"
rpc Register RegisterRequest RegisterResponse "email: \"${EMAIL}\" display_name: \"CI Active Account\"" 200 >/tmp/register-active.txt
echo "Active-account Register response:"
cat /tmp/register-active.txt
grep -q 'accepted: true' /tmp/register-active.txt
! grep -Eq 'user_id:|account_status:|created_at:' /tmp/register-active.txt
echo "Active-account generic response verified."
LIMIT_EMAIL="register-limit-${GITHUB_RUN_ID:-local}@example.test"
for attempt in $(seq 1 4); do
  echo "Registration email throttle attempt ${attempt}"
  rpc Register RegisterRequest RegisterResponse "email: \"${LIMIT_EMAIL}\" display_name: \"CI Rate Limit\"" 200 | grep -q 'accepted: true'
done
echo "Registration email throttle requests completed."
REGISTRATION_DELIVERIES="$(compose exec -T -e "SQL=SELECT count(*) FROM identity_notification_deliveries WHERE delivery_type='email_verification' AND recipient='${LIMIT_EMAIL}'" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
echo "Registration deliveries for limited email: $REGISTRATION_DELIVERIES"
[[ "$REGISTRATION_DELIVERIES" == "3" ]]
CLIENT_IP="198.51.100.13"
for attempt in $(seq 1 21); do
  echo "Registration IP throttle attempt ${attempt}"
  rpc Register RegisterRequest RegisterResponse "email: \"register-ip-${attempt}-${GITHUB_RUN_ID:-local}@example.test\" display_name: \"CI IP Limit\"" 200 | grep -q 'accepted: true'
done
LAST_IP_EMAIL="register-ip-21-${GITHUB_RUN_ID:-local}@example.test"
LAST_IP_ACCOUNT="$(compose exec -T -e "SQL=SELECT count(*) FROM accounts WHERE email_normalized='${LAST_IP_EMAIL}'" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
[[ "$LAST_IP_ACCOUNT" == "0" ]]
CLIENT_IP="198.51.100.10"

echo "6/11 Aggregate email and IP spraying throttles do not permanently lock out the account"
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

echo "7/11 Replay revokes only the affected device family"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${OWNER_PASSWORD}\"" 200 >/tmp/login2.txt
OTHER_DEVICE_TOKEN="$(sed -n 's/^refresh_token: \"\(.*\)\"$/\1/p' /tmp/login2.txt)"
[[ -n "$OTHER_DEVICE_TOKEN" ]]
sleep 16
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${REFRESH_TOKEN}\"" 401 >/dev/null
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${ROTATED_TOKEN}\"" 401 >/dev/null
rpc RefreshSession RefreshSessionRequest RefreshSessionResponse "refresh_token: \"${OTHER_DEVICE_TOKEN}\"" 200 >/tmp/other-device-refresh.txt
OTHER_DEVICE_ROTATED="$(sed -n 's/^refresh_token: \"\(.*\)\"$/\1/p' /tmp/other-device-refresh.txt)"
rpc Logout LogoutRequest LogoutResponse "refresh_token: \"${OTHER_DEVICE_ROTATED}\"" 200 | grep -q 'revoked: true'

echo "8/11 Request password reset is throttled by email and source IP"
for attempt in $(seq 1 4); do
  rpc RequestPasswordReset RequestPasswordResetRequest RequestPasswordResetResponse "email: \"${EMAIL}\"" 200 | grep -q 'accepted: true'
done
RESET_DELIVERIES="$(compose exec -T -e "SQL=SELECT count(*) FROM identity_notification_deliveries WHERE delivery_type='password_reset' AND recipient='${EMAIL}'" postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "$SQL"')"
[[ "$RESET_DELIVERIES" == "3" ]]
CLIENT_IP="198.51.100.14"
for attempt in $(seq 1 11); do
  rpc RequestPasswordReset RequestPasswordResetRequest RequestPasswordResetResponse "email: \"reset-ip-${attempt}-${GITHUB_RUN_ID:-local}@example.test\"" 200 | grep -q 'accepted: true'
done
RESET_IP_REQUESTS="$(compose exec -T postgres sh -ec 'PGPASSWORD="$IDENTITY_DB_PASSWORD" psql -h 127.0.0.1 -U identity_app -d identity_db -Atc "SELECT max(requests) FROM identity_request_limits WHERE scope=4"')"
[[ "$RESET_IP_REQUESTS" == "10" ]]
CLIENT_IP="198.51.100.10"

echo "9/11 Reset password using an isolated test token fixture"
RESET_TOKEN="ci-password-reset-token-${GITHUB_RUN_ID:-local}"
seed_test_token password_reset_tokens "$RESET_TOKEN" "$USER_ID" 1800
rpc ResetPassword ResetPasswordRequest ResetPasswordResponse "token: \"${RESET_TOKEN}\" new_password: \"${NEW_PASSWORD}\"" 200 | grep -q 'reset: true'

echo "10/11 Verify replaced and reset passwords"
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${PASSWORD}\"" 401 >/dev/null
rpc Login LoginRequest LoginResponse "email: \"${EMAIL}\" password: \"${NEW_PASSWORD}\"" 200 >/dev/null

echo "11/11 Identity lifecycle smoke test passed."
