#!/usr/bin/env bash
set -Eeuo pipefail

psql --username "$POSTGRES_USER" --dbname postgres \
  --set=identity_password="$IDENTITY_DB_PASSWORD" \
  --set=organization_password="$ORGANIZATION_DB_PASSWORD" \
  --set=access_password="$ACCESS_DB_PASSWORD" <<'SQL'
CREATE ROLE identity_app LOGIN PASSWORD :'identity_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE organization_app LOGIN PASSWORD :'organization_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE access_app LOGIN PASSWORD :'access_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;

CREATE ROLE identity_migrator LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE organization_migrator LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE access_migrator LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;

CREATE DATABASE identity_db OWNER identity_migrator;
CREATE DATABASE organization_db OWNER organization_migrator;
CREATE DATABASE access_db OWNER access_migrator;
SQL

psql --username "$POSTGRES_USER" --dbname identity_db <<'SQL'
GRANT CONNECT ON DATABASE identity_db TO identity_app;
GRANT USAGE ON SCHEMA public TO identity_app;
ALTER DEFAULT PRIVILEGES FOR ROLE identity_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO identity_app;
ALTER DEFAULT PRIVILEGES FOR ROLE identity_migrator IN SCHEMA public
  GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO identity_app;
SQL

psql --username "$POSTGRES_USER" --dbname organization_db <<'SQL'
GRANT CONNECT ON DATABASE organization_db TO organization_app;
GRANT USAGE ON SCHEMA public TO organization_app;
ALTER DEFAULT PRIVILEGES FOR ROLE organization_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO organization_app;
ALTER DEFAULT PRIVILEGES FOR ROLE organization_migrator IN SCHEMA public
  GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO organization_app;
SQL

psql --username "$POSTGRES_USER" --dbname access_db <<'SQL'
GRANT CONNECT ON DATABASE access_db TO access_app;
GRANT USAGE ON SCHEMA public TO access_app;
ALTER DEFAULT PRIVILEGES FOR ROLE access_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO access_app;
ALTER DEFAULT PRIVILEGES FOR ROLE access_migrator IN SCHEMA public
  GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO access_app;
SQL
