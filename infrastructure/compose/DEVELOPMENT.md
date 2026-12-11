# Local infrastructure

Prerequisites: Docker Engine and Docker Compose v2.24.0 or newer (recommended CLI release: 5.7.0).

From repository root:

```bash
cp .env.example .env
# Replace every local placeholder password in .env before starting.
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml config
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml up -d --build
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml ps
# End-to-end Temporal smoke workflow (worker is started by Compose):
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml --profile tools run --rm workflow-probe
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml logs -f temporal temporal-ui workflow-worker
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml down
```

Endpoints bound to localhost:
- Business PostgreSQL 18.7: `127.0.0.1:5432`
- Temporal PostgreSQL 16.16: private Compose network only; not published to host
- NATS client: `127.0.0.1:4222`
- NATS monitoring: `http://127.0.0.1:8222/healthz`
- Temporal gRPC: `127.0.0.1:7233`
- Temporal UI: `http://127.0.0.1:8080`

Business PostgreSQL 18.7 initializes isolated databases for Identity, Organization and Access Control. Temporal runs on a separate PostgreSQL 16.16 cluster because that major is included in Temporal's published tested-version matrix; its core and visibility databases are initialized independently. Runtime roles have DML permissions only; migration roles own their databases. Temporal core and visibility schemas are installed by a version-matched `temporalio/admin-tools` one-shot container. Temporal Server loads the explicit development-only SQL dynamic config from `infrastructure/temporal/dynamicconfig/`. A second idempotent one-shot container registers the `default` namespace (7-day local history retention) before the worker starts. Local Temporal uses `NUM_HISTORY_SHARDS=4` for development only; production shard count must be sized before the first start because it cannot be changed in place.

**Destructive reset:** initialization scripts run only for an empty volume. To recreate local databases and JetStream state from scratch:

```bash
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml down -v
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml up -d --build
```

Changing passwords in `.env` does not rotate passwords in an existing PostgreSQL volume. Use SQL role password rotation for an existing volume; do not delete the volume unless its data is disposable.

The Temporal server, schema tool and admin-tools image must use matching versions. Do not use the deprecated `temporalio/auto-setup` image. This Compose file is a local development baseline, not a production HA deployment.
