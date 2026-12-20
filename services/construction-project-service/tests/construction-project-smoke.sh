#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${CONSTRUCTION_PROJECT_BASE_URL:-http://127.0.0.1:18082}"
PROTO_FILE="proto/hausweis/construction_project/v1/construction_project_service.proto"
PACKAGE="hausweis.construction_project.v1"
SERVICE="${BASE_URL}/${PACKAGE}.ConstructionProjectService"

b64url_file() { openssl base64 -A -in "$1" | tr '+/' '-_' | tr -d '='; }
make_token() {
  local subject="$1" header claims message signature
  header="$(printf '%s' '{"alg":"EdDSA","typ":"JWT","kid":"hausweis-local-1"}' | openssl base64 -A | tr '+/' '-_' | tr -d '=')"
  claims="$(python3 -c 'import json,sys,time; print(json.dumps({"sub":sys.argv[1],"iss":"https://api.hausweis.local","aud":"hausweis-api","iat":int(time.time()),"nbf":int(time.time())-1,"exp":int(time.time())+600},separators=(",",":")))' "$subject" | openssl base64 -A | tr '+/' '-_' | tr -d '=')"
  message="${header}.${claims}"
  printf '%s' "$message" >/tmp/construction-jwt-message
  openssl pkeyutl -sign -inkey /tmp/identity-ed25519.pem -rawin -in /tmp/construction-jwt-message -out /tmp/construction-jwt-signature
  signature="$(b64url_file /tmp/construction-jwt-signature)"
  printf '%s.%s' "$message" "$signature"
}

rpc() {
  local token="$1" method="$2" request_type="$3" response_type="$4" message="$5" expected="$6"
  printf '%s\n' "$message" | protoc -I proto -I /usr/include --encode="${PACKAGE}.${request_type}" "$PROTO_FILE" >/tmp/construction-request.pb
  local status
  status="$(curl -sS -o /tmp/construction-response.pb -w '%{http_code}' -X POST \
    -H 'Content-Type: application/proto' -H "Authorization: Bearer ${token}" \
    --data-binary @/tmp/construction-request.pb "${SERVICE}/${method}")"
  if [[ "$status" != "$expected" ]]; then
    echo "${method}: expected HTTP ${expected}, got ${status}" >&2
    cat /tmp/construction-response.pb >&2
    return 1
  fi
  if [[ "$expected" == "200" ]]; then
    protoc -I proto -I /usr/include --decode="${PACKAGE}.${response_type}" "$PROTO_FILE" </tmp/construction-response.pb
  fi
}

OWNER="$(cat /proc/sys/kernel/random/uuid)"
OTHER="$(cat /proc/sys/kernel/random/uuid)"
OWNER_TOKEN="$(make_token "$OWNER")"
OTHER_TOKEN="$(make_token "$OTHER")"
IDEMPOTENCY="ci-${GITHUB_RUN_ID:-local}-create-1"
CREATE='idempotency_key: "'"$IDEMPOTENCY"'" display_name: "CI pilot house" house_profile: HOUSE_PROFILE_DETACHED_SINGLE_FAMILY site { country_code: "LV" address: "Brivibas iela 1, Riga" municipality: "Riga" latitude: 56.9496 longitude: 24.1052 coordinates_present: true }'

echo "1/9 Reject a site without any plot reference"
INVALID='idempotency_key: "invalid-site" display_name: "Invalid site" house_profile: HOUSE_PROFILE_DETACHED_SINGLE_FAMILY site { country_code: "LV" }'
rpc "$OWNER_TOKEN" CreateConstructionProject CreateConstructionProjectRequest CreateConstructionProjectResponse "$INVALID" 400 >/dev/null

echo "2/9 Create a project and its first immutable baseline"
rpc "$OWNER_TOKEN" CreateConstructionProject CreateConstructionProjectRequest CreateConstructionProjectResponse "$CREATE" 200 >/tmp/construction-created.txt
grep -q 'version: 1' /tmp/construction-created.txt
PROJECT_ID="$(sed -n 's/^  project_id: "\([^"]*\)"$/\1/p' /tmp/construction-created.txt | head -n1)"
[[ -n "$PROJECT_ID" ]]

echo "3/9 Idempotent retry returns the same project"
rpc "$OWNER_TOKEN" CreateConstructionProject CreateConstructionProjectRequest CreateConstructionProjectResponse "$CREATE" 200 >/tmp/construction-retry.txt
grep -q "$PROJECT_ID" /tmp/construction-retry.txt

echo "4/9 Reusing the idempotency key with different content conflicts"
CHANGED="${CREATE/CI pilot house/Changed request}"
rpc "$OWNER_TOKEN" CreateConstructionProject CreateConstructionProjectRequest CreateConstructionProjectResponse "$CHANGED" 409 >/dev/null

echo "5/9 Project access is scoped to the verified owner"
rpc "$OWNER_TOKEN" GetConstructionProject GetConstructionProjectRequest GetConstructionProjectResponse "project_id: \"$PROJECT_ID\"" 200 >/tmp/construction-get.txt
rpc "$OTHER_TOKEN" GetConstructionProject GetConstructionProjectRequest GetConstructionProjectResponse "project_id: \"$PROJECT_ID\"" 404 >/dev/null

echo "6/9 Publish baseline v2 and preserve v1"
PUBLISH="project_id: \"$PROJECT_ID\" expected_current_version: 1 change_reason: \"Updated pilot brief\" display_name: \"CI pilot house v2\" house_profile: HOUSE_PROFILE_DETACHED_SINGLE_FAMILY site { country_code: \"LV\" address: \"Brivibas iela 1, Riga\" municipality: \"Riga\" }"
rpc "$OWNER_TOKEN" PublishProjectBaseline PublishProjectBaselineRequest PublishProjectBaselineResponse "$PUBLISH" 200 >/tmp/construction-v2.txt
grep -q 'version: 2' /tmp/construction-v2.txt
rpc "$OWNER_TOKEN" GetProjectBaseline GetProjectBaselineRequest GetProjectBaselineResponse "project_id: \"$PROJECT_ID\" version: 1" 200 >/tmp/construction-v1.txt
grep -q 'CI pilot house' /tmp/construction-v1.txt

echo "7/9 Reject stale baseline publication"
rpc "$OWNER_TOKEN" PublishProjectBaseline PublishProjectBaselineRequest PublishProjectBaselineResponse "$PUBLISH" 409 >/dev/null

echo "8/9 List only projects owned by the authenticated actor"
rpc "$OWNER_TOKEN" ListMyConstructionProjects ListMyConstructionProjectsRequest ListMyConstructionProjectsResponse "" 200 >/tmp/construction-list.txt
grep -q "$PROJECT_ID" /tmp/construction-list.txt
rpc "$OTHER_TOKEN" ListMyConstructionProjects ListMyConstructionProjectsRequest ListMyConstructionProjectsResponse "" 200 >/tmp/construction-other-list.txt
! grep -q "$PROJECT_ID" /tmp/construction-other-list.txt

echo "9/9 Verify audit and outbox were committed with domain state"
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml exec -T postgres sh -ec "
  PGPASSWORD=\"\$CONSTRUCTION_PROJECT_DB_PASSWORD\" psql -h 127.0.0.1 -U construction_project_app -d construction_project_db -v ON_ERROR_STOP=1 -c \"SELECT 1 FROM construction_projects WHERE id='$PROJECT_ID'\"
  test \"\$(PGPASSWORD=\"\$CONSTRUCTION_PROJECT_DB_PASSWORD\" psql -h 127.0.0.1 -U construction_project_app -d construction_project_db -Atc \"SELECT count(*) FROM project_baselines WHERE project_id='$PROJECT_ID'\")\" = 2
  test \"\$(PGPASSWORD=\"\$CONSTRUCTION_PROJECT_DB_PASSWORD\" psql -h 127.0.0.1 -U construction_project_app -d construction_project_db -Atc \"SELECT count(*) FROM project_audit_events WHERE project_id='$PROJECT_ID'\")\" = 2
  test \"\$(PGPASSWORD=\"\$CONSTRUCTION_PROJECT_DB_PASSWORD\" psql -h 127.0.0.1 -U construction_project_app -d construction_project_db -Atc \"SELECT count(*) FROM outbox_events WHERE aggregate_id='$PROJECT_ID'\")\" = 2
"

echo "Construction Project ConnectRPC integration smoke test passed."
