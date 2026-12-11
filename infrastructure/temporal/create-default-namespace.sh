#!/bin/sh
set -eu

: "${TEMPORAL_ADDRESS:?TEMPORAL_ADDRESS is required}"

# The default namespace is not created by a self-hosted Temporal Server.
# Keep this step idempotent so recreating the one-shot container is safe.
if temporal operator namespace describe --namespace default --address "$TEMPORAL_ADDRESS" >/dev/null 2>&1; then
  echo "Temporal namespace 'default' already exists."
else
  temporal operator namespace create --namespace default --retention 7d --address "$TEMPORAL_ADDRESS"
fi

# Registration may take several seconds to become visible to clients.
attempt=0
until temporal operator namespace describe --namespace default >/dev/null 2>&1; do
  attempt=$((attempt + 1))
  if [ "$attempt" -ge 30 ]; then
    echo "Temporal namespace 'default' did not become ready in time." >&2
    exit 1
  fi
  sleep 1
done
