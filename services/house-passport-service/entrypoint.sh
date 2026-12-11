#!/bin/sh
set -eu
install -d -o 10001 -g 10001 -m 0700 /run/hausweis
exec gosu 10001:10001 /usr/local/bin/hausweis-house-passport-service
