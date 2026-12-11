#!/usr/bin/env bash
set -Eeuo pipefail

: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${TEMPORAL_DB_PASSWORD:?TEMPORAL_DB_PASSWORD is required}"
: "${TEMPORAL_MIGRATOR_PASSWORD:?TEMPORAL_MIGRATOR_PASSWORD is required}"

psql --username "$POSTGRES_USER" --dbname postgres \
  --set=temporal_password="$TEMPORAL_DB_PASSWORD" \
  --set=temporal_migrator_password="$TEMPORAL_MIGRATOR_PASSWORD" <<'SQL'
CREATE ROLE temporal_app LOGIN PASSWORD :'temporal_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE temporal_migrator LOGIN PASSWORD :'temporal_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;

CREATE DATABASE temporal OWNER temporal_migrator;
CREATE DATABASE temporal_visibility OWNER temporal_migrator;

REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE temporal FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE temporal_visibility FROM PUBLIC;
GRANT CONNECT, TEMPORARY ON DATABASE temporal TO temporal_app, temporal_migrator;
GRANT CONNECT, TEMPORARY ON DATABASE temporal_visibility TO temporal_app, temporal_migrator;
SQL

for database in temporal temporal_visibility; do
  psql --username "$POSTGRES_USER" --dbname "$database" <<'SQL'
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO temporal_app;
ALTER DEFAULT PRIVILEGES FOR ROLE temporal_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO temporal_app;
ALTER DEFAULT PRIVILEGES FOR ROLE temporal_migrator IN SCHEMA public
  GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO temporal_app;
SQL
done
