#!/bin/sh
set -eu
exec gosu 10001:10001 /usr/local/bin/hausweis-construction-project-service
