# ADR-0009: S3-compatible Object Storage и Document Service

- Статус: Принято; внедрение по этапу upload

## Решение

Document Service владеет метаданными, версиями, классификацией и access grants. Бинарные объекты хранятся в приватном S3-compatible Object Storage. Браузер загружает/скачивает по ограниченным presigned URLs; credentials bucket не передаются клиенту.

Обязательны checksum, size/type validation, malware scanning/quarantine, versioning и аудит доступа. Сервисы хранят ссылки на документы, не копии бинарных данных.

## Последствия

- Object storage не требуется в базовом bootstrap до первого upload vertical slice.
- Документы и их метаданные имеют независимый lifecycle.
