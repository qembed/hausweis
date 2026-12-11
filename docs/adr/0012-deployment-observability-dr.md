# ADR-0012: Deployment, secrets, observability и disaster recovery

- Статус: Принято

## Решение

Локальная разработка и ранние интеграционные среды используют Docker Compose. Production начинается с контейнерного deployment; Kubernetes/service mesh вводятся только при измеримой эксплуатационной необходимости.

Конфигурация typed и передаётся через environment/config; secrets находятся вне Git и image. Сервисы обрабатывают SIGTERM, имеют liveness/readiness и resource bounds. Логи — structured JSON, traces — OpenTelemetry/W3C context, метрики — Prometheus. Correlation IDs проходят через HTTP, events и Temporal.

Для каждой БД, JetStream и Temporal persistence определяются backup/restore, retention и проверяемые restore drills до production. Temporal server, admin-tools и schema version обновляются согласованно.
