# ADR-0016: Независимый runtime доменных сервисов

- Статус: Принято; транспортная часть заменена ADR-0018

## Контекст
Identity, Organization и Access Control должны быть независимо развёртываемыми сервисами с отдельными процессами, образами, конфигурацией и PostgreSQL database-per-service. Повторение транспортного runtime не должно приводить к разным health/readiness и RPC runtime контрактам.

## Решение
Каждый сервис имеет собственный Cargo package и бинарник, собственные миграции и DATABASE_URL. Общий crate hausweis-service-runtime предоставляет инфраструктурный runtime: Axum /healthz и /readyz, ConnectRPC RuntimeService и один HTTP listener. Доменная логика, схемы данных и контракты принадлежат сервисам.

Межсервисные API описываются Protobuf и вызываются через ConnectRPC. Браузер вызывает Connect endpoints через HTTP; WebSocket зарезервирован для Realtime через Centrifugo. Outbox/Inbox таблицы являются частью локальной транзакционной модели; публикация и обработчики событий добавляются вместе с доменными use cases.

## Последствия
- Сервисы могут выпускаться и масштабироваться независимо.
- Общий runtime не является shared database или shared domain layer.
- Сервис обязан проверять локальные инварианты и доступность собственной БД.
