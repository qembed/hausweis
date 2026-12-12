#!/bin/sh
set -eu

KEY_SOURCE="${IDENTITY_ED25519_PKCS8_PATH:-}"
if [ -z "$KEY_SOURCE" ] || [ ! -r "$KEY_SOURCE" ]; then
  echo "IDENTITY_ED25519_PKCS8_PATH must point to a readable mounted PKCS#8 key" >&2
  exit 1
fi

install -d -o 10001 -g 10001 -m 0700 /run/hausweis
install -o 10001 -g 10001 -m 0400 "$KEY_SOURCE" /run/hausweis/identity-ed25519.pk8
DELIVERY_KEY_SOURCE="${IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH:-}"
if [ -z "$DELIVERY_KEY_SOURCE" ] || [ ! -r "$DELIVERY_KEY_SOURCE" ]; then
  echo "IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH must point to a readable mounted key" >&2
  exit 1
fi
install -o 10001 -g 10001 -m 0400 "$DELIVERY_KEY_SOURCE" /run/hausweis/identity-delivery-encryption-key.base64
export IDENTITY_ED25519_PKCS8_PATH=/run/hausweis/identity-ed25519.pk8
export IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH=/run/hausweis/identity-delivery-encryption-key.base64

# Read the root-owned Docker secret, then run the service as the dedicated
# unprivileged application UID/GID. The copied key lives only in /run.
exec gosu 10001:10001 /usr/local/bin/hausweis-identity-service
