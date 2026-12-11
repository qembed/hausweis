# ADR-0019: NGINX как официальный API Gateway

- **Статус:** Принято
- **Дата:** 2026-12-12

## Решение
1. NGINX — официальный самостоятельный edge/API Gateway hAusWeis.
2. Gateway маршрутизирует ConnectRPC по Protobuf service path, ограничивает размер тела, частоту запросов и число соединений. TLS завершается на NGINX в production.
3. NGINX не выпускает JWT, не принимает ACL-решения и не заменяет авторизацию в backend.
4. Каждый Rust backend service обязан локально проверять JWT через общий `hausweis-auth-context`.
5. Identity владеет Ed25519 signing keys и публикует публичные ключи через `/.well-known/jwks.json`; key ID обязателен, ротация выполняется с overlap.
6. Centrifugo остаётся отдельной Realtime точкой входа и использует собственный WebSocket protocol.
7. Compose не публикует backend ports на host; наружу выведены только Gateway и отдельный Centrifugo endpoint.

Production TLS certificates и Identity private signing key поставляются secret manager/secret mounts, не Git. Локальный dev signing key допустим только в локальном профиле и CI. Rate limiting на Gateway не заменяет application quotas.
