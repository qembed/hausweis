#!/usr/bin/env bash
set -Eeuo pipefail

: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${IDENTITY_DB_PASSWORD:?IDENTITY_DB_PASSWORD is required}"
: "${IDENTITY_MIGRATOR_PASSWORD:?IDENTITY_MIGRATOR_PASSWORD is required}"
: "${IDENTITY_NOTIFICATION_DB_PASSWORD:?IDENTITY_NOTIFICATION_DB_PASSWORD is required}"
: "${ORGANIZATION_DB_PASSWORD:?ORGANIZATION_DB_PASSWORD is required}"
: "${ORGANIZATION_MIGRATOR_PASSWORD:?ORGANIZATION_MIGRATOR_PASSWORD is required}"
: "${ACCESS_DB_PASSWORD:?ACCESS_DB_PASSWORD is required}"
: "${ACCESS_MIGRATOR_PASSWORD:?ACCESS_MIGRATOR_PASSWORD is required}"
: "${HOUSE_PASSPORT_DB_PASSWORD:?HOUSE_PASSPORT_DB_PASSWORD is required}"
: "${HOUSE_PASSPORT_MIGRATOR_PASSWORD:?HOUSE_PASSPORT_MIGRATOR_PASSWORD is required}"
: "${CONSTRUCTION_PROJECT_DB_PASSWORD:?CONSTRUCTION_PROJECT_DB_PASSWORD is required}"
: "${CONSTRUCTION_PROJECT_MIGRATOR_PASSWORD:?CONSTRUCTION_PROJECT_MIGRATOR_PASSWORD is required}"

psql --username "$POSTGRES_USER" --dbname postgres \
  --set=identity_password="$IDENTITY_DB_PASSWORD" \
  --set=identity_migrator_password="$IDENTITY_MIGRATOR_PASSWORD" \
  --set=identity_notification_password="$IDENTITY_NOTIFICATION_DB_PASSWORD" \
  --set=organization_password="$ORGANIZATION_DB_PASSWORD" \
  --set=organization_migrator_password="$ORGANIZATION_MIGRATOR_PASSWORD" \
  --set=access_password="$ACCESS_DB_PASSWORD" \
  --set=access_migrator_password="$ACCESS_MIGRATOR_PASSWORD" \
  --set=passport_password="$HOUSE_PASSPORT_DB_PASSWORD" \
  --set=passport_migrator_password="$HOUSE_PASSPORT_MIGRATOR_PASSWORD" \
  --set=construction_project_password="$CONSTRUCTION_PROJECT_DB_PASSWORD" \
  --set=construction_project_migrator_password="$CONSTRUCTION_PROJECT_MIGRATOR_PASSWORD" <<'SQL'
CREATE ROLE identity_app LOGIN PASSWORD :'identity_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE identity_migrator LOGIN PASSWORD :'identity_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE identity_notification_app LOGIN PASSWORD :'identity_notification_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE organization_app LOGIN PASSWORD :'organization_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE organization_migrator LOGIN PASSWORD :'organization_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE access_app LOGIN PASSWORD :'access_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE access_migrator LOGIN PASSWORD :'access_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE house_passport_app LOGIN PASSWORD :'passport_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE house_passport_migrator LOGIN PASSWORD :'passport_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE construction_project_app LOGIN PASSWORD :'construction_project_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE construction_project_migrator LOGIN PASSWORD :'construction_project_migrator_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE DATABASE identity_db OWNER identity_migrator;
CREATE DATABASE organization_db OWNER organization_migrator;
CREATE DATABASE access_db OWNER access_migrator;
CREATE DATABASE house_passport_db OWNER house_passport_migrator;
CREATE DATABASE construction_project_db OWNER construction_project_migrator;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE identity_db FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE organization_db FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE access_db FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE house_passport_db FROM PUBLIC;
REVOKE CONNECT, CREATE, TEMPORARY ON DATABASE construction_project_db FROM PUBLIC;
GRANT CONNECT, TEMPORARY ON DATABASE identity_db TO identity_app, identity_migrator, identity_notification_app;
GRANT CONNECT, TEMPORARY ON DATABASE organization_db TO organization_app, organization_migrator;
GRANT CONNECT, TEMPORARY ON DATABASE access_db TO access_app, access_migrator;
GRANT CONNECT, TEMPORARY ON DATABASE house_passport_db TO house_passport_app, house_passport_migrator;
GRANT CONNECT, TEMPORARY ON DATABASE construction_project_db TO construction_project_app, construction_project_migrator;
SQL

psql --username "$POSTGRES_USER" --dbname identity_db <<'SQL'
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO identity_app, identity_notification_app;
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



psql --username "$POSTGRES_USER" --dbname house_passport_db <<'SQL'
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO house_passport_app;
ALTER DEFAULT PRIVILEGES FOR ROLE house_passport_migrator IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO house_passport_app;
ALTER DEFAULT PRIVILEGES FOR ROLE house_passport_migrator IN SCHEMA public GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO house_passport_app;
SQL


psql --username "$POSTGRES_USER" --dbname construction_project_db <<'SQL'
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO construction_project_app;
ALTER DEFAULT PRIVILEGES FOR ROLE construction_project_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO construction_project_app;
ALTER DEFAULT PRIVILEGES FOR ROLE construction_project_migrator IN SCHEMA public
  GRANT USAGE, SELECT, UPDATE ON SEQUENCES TO construction_project_app;
SQL
