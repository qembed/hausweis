# Local infrastructure commands

From repository root:

```bash
cp .env.example .env
# Edit .env and replace local placeholder passwords.
docker compose --env-file .env -f infrastructure/compose/docker-compose.yml config
docker compose --env-file .env -f infrastructure/compose/docker-compose.yml up -d
docker compose --env-file .env -f infrastructure/compose/docker-compose.yml ps
docker compose --env-file .env -f infrastructure/compose/docker-compose.yml down
```

To remove local database and broker data as well (destructive):

```bash
docker compose --env-file .env -f infrastructure/compose/docker-compose.yml down -v
```

PostgreSQL initialization scripts run only when the data volume is empty. Changing passwords in `.env` does not rotate passwords in an existing volume.
