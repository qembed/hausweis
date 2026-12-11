# ADR-0003: RBAC и resource-based authorization через ACL

- Статус: Принято

## Решение

Access Control — самостоятельный deployable с собственной БД, role bindings, permission catalog, delegation rules и policy evaluator. Авторизация сочетает RBAC, scope и проверки отношений с ресурсом.

ACL возвращает decision вместе с `policy_version`. Domain services могут кэшировать decisions по actor/action/resource/context и версии политики. События изменения прав/политик инвалидируют или обновляют кэш. Для чувствительных действий, cache miss и требований немедленного отзыва допускается online decision API.

Каждый доменный сервис дополнительно проверяет принадлежность ресурса, его состояние и локальные инварианты. Положительное решение ACL не заменяет эти проверки.

## Последствия

- ACL не становится синхронной зависимостью каждого HTTP request.
- Кэш обязан учитывать tenant/scope/resource и policy version.
- Ошибки и недоступность ACL обрабатываются fail-closed для защищённых операций.
