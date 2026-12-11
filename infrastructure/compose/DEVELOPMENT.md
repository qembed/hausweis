# Local infrastructure

From repository root:

```bash
cp .env.example .env
# Replace every local placeholder password in .env before starting.
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml config
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml up -d --build
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml ps
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml logs -f temporal temporal-ui workflow-worker
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml down
```

Endpoints bound to localhost:
- PostgreSQL: `127.0.0.1:5432`
- NATS client: `127.0.0.1:4222`
- NATS monitoring: `http://127.0.0.1:8222/healthz`
- Temporal gRPC: `127.0.0.1:7233`
- Temporal UI: `http://127.0.0.1:8080`

PostgreSQL initialization creates isolated databases and roles for Identity, Organization, Access Control and Temporal. Runtime roles have DML permissions only; migration roles own their databases. Temporal core and visibility schemas are installed by a version-matched `temporalio/admin-tools` one-shot container.

**Destructive reset:** initialization scripts run only for an empty volume. To recreate local databases and JetStream state from scratch:

```bash
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml down -v
docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml up -d --build
```

Changing passwords in `.env` does not rotate passwords in an existing PostgreSQL volume. Use SQL role password rotation for an existing volume; do not delete the volume unless its data is disposable.

The Temporal server, schema tool and admin-tools image must use matching versions. Do not use the deprecated `temporalio/auto-setup` image. This Compose file is a local development baseline, not a production HA deployment.
