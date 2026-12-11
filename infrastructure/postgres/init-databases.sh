#!/usr/bin/env bash
set -Eeuo pipefail
psql --username "$POSTGRES_USER" --dbname postgres \
  --set=identity_password="$IDENTITY_DB_PASSWORD" \
  --set=organization_password="$ORGANIZATION_DB_PASSWORD" \
  --set=access_password="$ACCESS_DB_PASSWORD" <<'SQL'
CREATE ROLE identity_app LOGIN PASSWORD :'identity_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE organization_app LOGIN PASSWORD :'organization_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE ROLE access_app LOGIN PASSWORD :'access_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
CREATE DATABASE identity_db OWNER identity_app;
CREATE DATABASE organization_db OWNER organization_app;
CREATE DATABASE access_db OWNER access_app;
SQL
