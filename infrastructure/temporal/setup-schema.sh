#!/bin/sh
set -eu

: "${POSTGRES_SEEDS:?POSTGRES_SEEDS is required}"
: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${SQL_PASSWORD:?SQL_PASSWORD is required}"

wait_for_postgres() {
  echo "Waiting for PostgreSQL..."
  attempt=0
  until nc -z -w 2 "$POSTGRES_SEEDS" "${DB_PORT:-5432}"; do
    attempt=$((attempt + 1))
    if [ "$attempt" -ge 60 ]; then
      echo "PostgreSQL did not become ready in time." >&2
      exit 1
    fi
    sleep 2
  done
}

update_or_bootstrap_schema() {
  database="$1"
  schema_dir="$2"

  # update-schema is safe for an already initialized database and applies
  # pending migrations. On a fresh database it fails because version tables
  # do not exist; only then do we create the initial schema version.
  if temporal-sql-tool --plugin postgres12 --ep "$POSTGRES_SEEDS" -u "$POSTGRES_USER" -p "${DB_PORT:-5432}" --db "$database" update-schema -d "$schema_dir"; then
    echo "Schema for '$database' is present and up to date."
  else
    echo "Schema for '$database' is not initialized; bootstrapping."
    temporal-sql-tool --plugin postgres12 --ep "$POSTGRES_SEEDS" -u "$POSTGRES_USER" -p "${DB_PORT:-5432}" --db "$database" setup-schema -v 0.0
    temporal-sql-tool --plugin postgres12 --ep "$POSTGRES_SEEDS" -u "$POSTGRES_USER" -p "${DB_PORT:-5432}" --db "$database" update-schema -d "$schema_dir"
  fi
}

wait_for_postgres
update_or_bootstrap_schema temporal /etc/temporal/schema/postgresql/v12/temporal/versioned
update_or_bootstrap_schema temporal_visibility /etc/temporal/schema/postgresql/v12/visibility/versioned

echo "Temporal schemas are ready."
