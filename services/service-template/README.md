# Service template

Minimal deployable baseline for future domain services.

- Axum HTTP server with a `/healthz` endpoint.
- SQLx PostgreSQL pool helper; each service receives only its own `DATABASE_URL`.
- JSON structured logs via `tracing-subscriber`.
- The package is a template, not a shared runtime service; domain services should copy its structure and keep their own models, migrations and database roles.

Run locally:

```bash
HTTP_ADDR=127.0.0.1:8080 cargo run -p hausweis-service-template
```
