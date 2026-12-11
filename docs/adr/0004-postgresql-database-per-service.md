# ADR-0004: PostgreSQL database-per-service и роли

- Статус: Принято

## Решение

Каждый бизнес-сервис владеет отдельной PostgreSQL database и отдельными runtime/migrator roles. В локальной среде базы могут быть в одном PostgreSQL cluster. Межсервисные JOIN, foreign keys и чтение чужих таблиц запрещены.

Runtime role не является superuser, database owner или schema owner; получает только CONNECT, USAGE и необходимые DML/sequence grants. Migrator role владеет только своей БД. Для всех application DB выполняется `REVOKE CONNECT ON DATABASE ... FROM PUBLIC`; schema privileges закрыты от PUBLIC. Temporal persistence также изолирована в двух инфраструктурных DB и не смешивается с бизнес-БД.

## Последствия

- DB credentials разделены и ротируются независимо.
- Backup/restore boundary соответствует владельцу данных.
- Локальный кластер — только deployment convenience, не общая транзакционная БД.
