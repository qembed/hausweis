# ADR-0018: ConnectRPC + Buffa как Rust RPC и Protobuf runtime

- Статус: Принято
- Дата: 2026-12-12
- Заменяет транспортную и runtime-части ADR-0015 и ADR-0016
- Сохраняет ADR-0014: Protobuf остаётся единым внутренним контрактным стандартом

## Контекст

Первоначальная реализация использовала Prost + Tonic для генерации Protobuf types и gRPC transport. Архитектурно hAusWeis требует единый Protobuf runtime для backend и Rust/WASM frontend, а также browser-friendly RPC без отдельного Gateway-преобразования в WebSocket RPC.

## Решение

1. Protobuf остаётся единственным языком внутренних контрактов. Каталог proto/ — source of truth; существующие wire schemas и field numbers сохраняются.
2. Buffa заменяет Prost как Rust Protobuf runtime и генератор сообщений. Generated owned messages и zero-copy views доступны из общего hausweis-proto.
3. ConnectRPC заменяет Tonic как RPC framework. Connect protocol over HTTP является стандартным транспортом SPA/Gateway и межсервисных вызовов. Connect сервер может также принимать gRPC и gRPC-Web для совместимости, но новые клиенты используют Connect.
4. Один HTTP listener на сервис. Axum обслуживает health/readiness endpoints и монтирует ConnectRPC router. Отдельный gRPC port/listener не открывается.
5. hausweis-proto генерирует Buffa messages и Connect service bindings из одного набора .proto с помощью connectrpc-build. Generated code находится в OUT_DIR, не редактируется вручную.
6. hausweis-rpc остаётся тонким compatibility façade над общими сгенерированными контрактами; Tonic/Prost dependencies и отдельная генерация RPC types удаляются.
7. ConnectRPC runtime в общем контрактном crate собирается без сетевых/server features, чтобы crate оставался пригоден для wasm32-unknown-unknown. Backend runtime включает Axum integration.
8. JSON message codec не включается в генерацию/runtime: внутренние RPC используют binary Protobuf. JSON допустим только на внешних интеграционных границах, когда этого требует провайдер.
9. WebSocket остаётся только для Realtime через Centrifugo. NATS JetStream events и Temporal business payloads продолжают использовать Buffa-generated Protobuf messages; собственный протокол Temporal не меняется.
10. В CI обязательны Buf lint/wire-compatibility, Rust fmt/clippy/tests, native build и WASM compile check.

## Закреплённые версии на дату решения

| Crate | Version |
|---|---:|
| connectrpc | 0.9.1 |
| connectrpc-build | 0.9.0 |
| buffa | 0.9.2 |
| buffa-types | 0.9.2 |

ConnectRPC и Buffa находятся в pre-1.0/0.x API line. Версии закрепляются exact pins и Cargo.lock; обновление выполняется отдельным проверяемым изменением.

## Последствия

- Browser SPA и backend используют совместимые generated Protobuf types и Connect contracts.
- Сервисам достаточно одного HTTP listener; нет параллельного Tonic stack.
- ConnectRPC поддерживает Connect, gRPC и gRPC-Web ingress, но Connect является внутренним стандартом hAusWeis.
- Изменение RPC framework не реализует автоматически бизнес-обработчики Identity, Organization или ACL: их методы остаются отдельными доменными вертикальными срезами.
