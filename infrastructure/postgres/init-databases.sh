#!/usr/bin/env bash
set -Eeuo pipefail

: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${IDENTITY_DB_PASSWORD:?IDENTITY_DB_PASSWORD is required}"
: "${IDENTITY_MIGRATOR_PASSWORD:?IDENTITY_MIGRATOR_PASSWORD is required}"
: "${ORGANIZATION_DB_PASSWORD:?ORGANIZATION_DB_PASSWORD is required}"
: "${ORGANIZATION_MIGRATOR_PASSWORD:?ORGANIZATION_MIGRATOR_PASSWORD is required}"
: "${ACCESS_DB_PASSWORD:?ACCESS_DB_PASSWORD is required}"
: "${ACCESS_MIGRATOR_PASSWORD:?ACCESS_MIGRATOR_PASSWORD is required}"
: "${TEMPORAL_DB_PASSWORD:?TEMPORAL_DB_PASSWORD is required}"
: "${TEMPORAL_MIGRATOR_PASSWORD:?TEMPORAL_MIGRATOR_PASSWORD is required}"

psql --username "$POSTGRES_USER" --dbname postgres \
  --set=identity_password="$IDENTITY_DB_PASSWORD" \
  --set=identity_migrator_password="$IDENTITY_MIGRATOR_PASSWORD" \
  --set=organization_password="$ORGANIZATION_DB_PASSWORD" \
  --set=organization_migrator_password="$ORGANIZATION_MIGRATOR_PASSWORD" \
  --set=access_password="$ACCESS_DB_PASSWORD" \
  --set=access_migrator_password="$ACCESS_MIGRATOR_PASSWORD" \
  --set=temporal_password="$TEMPORAL_DB_PASSWORD" \
  --set=temporal_migrator_password="$TEMPORAL_MIGRATOR_PASSWORD" <<'SQL'
CREATE ROLE identity_app LOGIN PASSWORD :'identity_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE identity_migrator LOGIN PASSWORD :'identity_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE organization_app LOGIN PASSWORD :'organization_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE organization_migrator LOGIN PASSWORD :'organization_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE access_app LOGIN PASSWORD :'access_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE access_migrator LOGIN PASSWORD :'access_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE temporal_app LOGIN PASSWORD :'temporal_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE temporal_migrator LOGIN PASSWORD :'temporal_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;

CREATE DATABASE identity_db OWNER identity_migrator;
CREATE DATABASE organization_db OWNER organization_migrator;
CREATE DATABASE access_db OWNER access_migrator;
CREATE DATABASE temporal OWNER temporal_migrator;
CREATE DATABASE temporal_visibility OWNER temporal_migrator;

REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE identity_db FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE organization_db FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE access_db FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE temporal FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE temporal_visibility FROM PUBLIC;
GRANT CONNECT, TEMPORARY ON DATABASE identity_db TO identity_app, identity_migrator;
GRANT CONNECT, TEMPORARY ON DATABASE organization_db TO organization_app, organization_migrator;
GRANT CONNECT, TEMPORARY ON DATABASE access_db TO access_app, access_migrator;
GRANT CONNECT, TEMPORARY ON DATABASE temporal TO temporal_app, temporal_migrator;
GRANT CONNECT, TEMPORARY ON DATABASE temporal_visibility TO temporal_app, temporal_migrator;
SQL

psql --username "$POSTGRES_USER" --dbname identity_db <<'SQL'
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO identity_app;
ALTER DEFAULT PRIVILEGES FOR ROLE identity_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO identity_app;
ALTER DEFAULT PRIVILEGES FOR ROLE identity_migrator IN SCHEMA public
  GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO identity_app;
SQL

psql --username "$POSTGRES_USER" --dbname organization_db <<'SQL'
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO organization_app;
ALTER DEFAULT PRIVILEGES FOR ROLE organization_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO organization_app;
ALTER DEFAULT PRIVILEGES FOR ROLE organization_migrator IN SCHEMA public
  GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO organization_app;
SQL

psql --username "$POSTGRES_USER" --dbname access_db <<'SQL'
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO access_app;
ALTER DEFAULT PRIVILEGES FOR ROLE access_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO access_app;
ALTER DEFAULT PRIVILEGES FOR ROLE access_migrator IN SCHEMA public
  GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO access_app;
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
