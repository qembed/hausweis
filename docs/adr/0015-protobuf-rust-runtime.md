# ADR-0015: Rust Protobuf runtime и разделение message/gRPC crates

- Статус: Принято
- Дата: 2026-12-11
- Контекст: ADR-0014, Rust backend и Rust/WASM frontend

## Решение

1. `crates/hausweis-proto` — общий crate с generated Protobuf message types и generic encode/decode helpers. Он не зависит от Tokio, Axum, Tonic или NATS и должен собираться для `wasm32-unknown-unknown`.
2. `crates/hausweis-rpc` — backend-only crate с generated Tonic clients/servers. Он ссылается на message types из `hausweis-proto`; generated message structs не дублируются.
3. Protobuf source of truth остаётся в корневом каталоге `proto/`. Rust code generation выполняется build scripts при Cargo build и помещает generated output в `OUT_DIR`; generated code не коммитится и не редактируется вручную.
4. Prost обеспечивает message encoding/decoding. Tonic + tonic-prost обеспечивают gRPC transport и Protobuf codec. Axum остаётся внешним HTTP/WebSocket runtime и не подменяет gRPC.
5. Сервисные контракты вводятся отдельными versioned packages. Первый infrastructure contract — `RuntimeService` для build info/readiness; Identity contract включает Register, Login, RefreshSession и Logout. Их бизнес-реализации вводятся в соответствующих deployables, а не в shared crates.
6. WebSocket frames и NATS EventEnvelope сериализуются через общие Protobuf helpers. NATS client, Outbox/Inbox, acknowledgements и retry policy остаются в messaging adapter и не входят в `hausweis-proto`.
7. CI проверяет Buf lint/wire compatibility, Rust formatting/lint/tests и native + WASM compilation общего message crate.

## Закреплённые версии

| Crate | Version |
|---|---:|
| prost / prost-types / prost-build | 0.14.6 |
| tonic / tonic-prost / tonic-prost-build | 0.14.10 |

Все версии фиксируются exact pins в workspace dependencies и Cargo.lock. Tonic и generated RPC stubs не входят в WASM dependency graph.

## Последствия

- Frontend и backend используют одни и те же generated message types.
- Серверный gRPC runtime отделён от browser/WASM bundle.
- Сервисные контракты генерируют совместимые client/server interfaces из одного IDL.
- Generated output не дрейфует относительно `proto/`, поскольку создаётся заново при каждой сборке.
- Реализация доменных use cases, NATS adapters и Identity persistence остаются следующими вертикальными срезами.
