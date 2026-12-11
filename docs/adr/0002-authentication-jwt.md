# ADR-0002: JWT authentication и локальная проверка

- Статус: Принято

## Решение

Identity выпускает короткоживущие access JWT и управляет refresh sessions/rotation/revocation. Gateway и каждый доменный сервис локально проверяют подпись JWT через общий Rust crate `auth-context`, используя кэшируемые JWKS. Проверяются algorithm allowlist, signature, issuer, audience, exp, nbf и необходимые claims. Identity не вызывается на каждом запросе.

Токен несёт минимальный verified actor context и грубые scoped claims, но не полный изменчивый список разрешений на каждый ресурс. Секреты подписи и refresh credentials не логируются.

## Отзыв и актуальность

Для критичных операций используются короткий TTL, session/authz version и/или актуальная проверка ACL. Ротация ключей поддерживает overlap старого и нового JWKS key id. Gateway не является единственной границей проверки: сервис обязан повторить локальную проверку.

## Последствия

- Нет Identity network hop в request hot path.
- Общий crate стандартизирует валидацию и предотвращает расхождение реализаций.
- Политика немедленного отзыва требует отдельного решения по риску/операции.
