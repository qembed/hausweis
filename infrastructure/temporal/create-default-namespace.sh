#!/bin/sh
set -eu

: "${TEMPORAL_ADDRESS:?TEMPORAL_ADDRESS is required}"

# The default namespace is not created by a self-hosted Temporal Server.
# Keep this step idempotent so recreating the one-shot container is safe.
if temporal operator namespace describe --namespace default >/dev/null 2>&1; then
  echo "Temporal namespace 'default' already exists."
else
  temporal operator namespace create --namespace default --retention 7d
fi
