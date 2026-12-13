# ADR-0023: Прямой ConnectRPC-доступ браузера к backend

- **Статус:** Принято
- **Дата:** 2026-12-14
- **Уточняет:** ADR-0018
- **Заменяет:** архитектурную роль API Gateway из ADR-0019; ADR-0019 сохраняется как историческая запись

## Контекст

hAusWeis использует Protobuf как единый формат контрактов и ConnectRPC + Buffa как Rust RPC/Protobuf runtime. Отдельный WebSocket Gateway, преобразующий браузерные сообщения в RPC-вызовы, создавал бы лишний транспортный слой и дублировал бы возможности ConnectRPC.

## Решение

1. Браузерный SPA (Rust/WASM) вызывает backend services **напрямую по ConnectRPC over HTTP**. Для новых browser-to-backend RPC не используется WebSocket-транспорт.
2. Межсервисные вызовы также выполняются через ConnectRPC. Контракты и сообщения определяются в `proto/`; Buffa — единый Rust Protobuf runtime, ConnectRPC — RPC framework.
3. **Отдельный прикладной Gateway/BFF-сервис не создаётся.** Нет промежуточного сервиса, который принимает browser WebSocket frames, декодирует Protobuf envelopes и преобразует их в ConnectRPC calls.
4. NGINX остаётся edge reverse proxy: TLS termination, маршрутизация HTTP/ConnectRPC к соответствующему backend service, базовые ограничения размера/соединений и edge rate limits. Он не является отдельным RPC-приложением и не меняет ConnectRPC payloads.
5. Каждый backend service сохраняет собственную аутентификацию и авторизацию; локальная проверка JWT через общий `hausweis-auth-context` и доменные ACL остаются обязательными. NGINX не принимает решений о правах доступа.
6. Realtime — отдельная задача: Centrifugo сохраняет собственный WebSocket endpoint/protocol для realtime fan-out, подписок и доставки событий. Это не транспорт обычных запросов SPA к backend.
7. Внешние webhook endpoints (например, Unisender) остаются HTTP endpoints соответствующих сервисов и маршрутизируются NGINX; это не основание вводить общий Gateway service.
8. ADR-0008 (WebSocket/MessagePack) остаётся отменённым. ADR-0014 (Protobuf), ADR-0017 (Centrifugo) и ADR-0018 (ConnectRPC + Buffa) продолжают действовать.

## Последствия

- Browser SPA и backend используют generated Protobuf contracts и ConnectRPC без WebSocket-to-RPC adapter.
- Каждый доменный сервис публикует только свои ConnectRPC routes за NGINX.
- NGINX — инфраструктурный reverse proxy/edge, а не самостоятельный application gateway.
- WebSocket используется только там, где он нужен realtime-системе Centrifugo.
- Никакой новый Gateway service или WebSocket transport не добавляется без отдельного ADR.
