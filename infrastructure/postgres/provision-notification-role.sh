#!/bin/sh
set -eu

: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${PGPASSWORD:?PGPASSWORD is required}"
: "${IDENTITY_NOTIFICATION_DB_PASSWORD:?IDENTITY_NOTIFICATION_DB_PASSWORD is required}"

until pg_isready --host "${PGHOST:-postgres}" --port "${PGPORT:-5432}" --username "$POSTGRES_USER" >/dev/null 2>&1; do
    sleep 2
done

psql --host "${PGHOST:-postgres}" --username "$POSTGRES_USER" --dbname postgres \
    --set=notification_password="$IDENTITY_NOTIFICATION_DB_PASSWORD" <<'SQL'
SELECT format(
    'CREATE ROLE identity_notification_app LOGIN PASSWORD %L NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT',
    :'notification_password'
)
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'identity_notification_app')
\gexec

ALTER ROLE identity_notification_app
    LOGIN PASSWORD :'notification_password'
    NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT;
GRANT CONNECT ON DATABASE identity_db TO identity_notification_app;
SQL

psql --host "${PGHOST:-postgres}" --username "$POSTGRES_USER" --dbname identity_db \
    -c "GRANT USAGE ON SCHEMA public TO identity_notification_app"
