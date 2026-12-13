# ADR-0019: NGINX API Gateway (историческое решение)

- **Статус:** Заменено ADR-0023 от 2026-12-14
- **Дата исходного решения:** 2026-12-12

## Историческое решение

Первоначально NGINX был определён как самостоятельный edge/API Gateway hAusWeis, маршрутизирующий ConnectRPC по Protobuf service path, ограничивающий размер тела, частоту запросов и число соединений. Предполагалось, что наружу публикуется Gateway, а backend ports не публикуются на host.

## Что сохраняется

- NGINX завершает TLS в production и работает как edge reverse proxy.
- NGINX маршрутизирует ConnectRPC HTTP requests к соответствующим backend services и применяет инфраструктурные ограничения.
- Backend services не публикуются напрямую на host в Compose.
- NGINX не выпускает JWT, не принимает ACL-решения и не заменяет авторизацию в backend.
- Каждый Rust backend service локально проверяет JWT через общий `hausweis-auth-context`.
- Identity владеет Ed25519 signing keys и публикует публичные ключи через `/.well-known/jwks.json`; key ID обязателен, ротация выполняется с overlap.
- Centrifugo остаётся отдельной Realtime точкой входа со своим WebSocket protocol.

## Что отменено

NGINX больше не рассматривается как отдельный прикладной RPC Gateway/BFF. Не создаётся промежуточный Gateway service между браузером и доменными backend services. Браузерный SPA обращается к backend напрямую по ConnectRPC over HTTP; NGINX только прозрачно проксирует HTTP traffic.

Подробное актуальное решение: [ADR-0023](./0023-browser-connectrpc-direct.md).

Production TLS certificates и Identity private signing key поставляются secret manager/secret mounts, не Git. Локальный dev signing key допустим только в локальном профиле и CI. Edge rate limiting не заменяет application quotas.
