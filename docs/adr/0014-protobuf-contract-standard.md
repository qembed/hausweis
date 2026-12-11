# ADR-0014: Protobuf как единый внутренний контрактный стандарт

- Статус: Принято
- Дата: 2026-12-11
- Контекст: hAusWeis, Rust/WASM frontend и backend microservices

## Контекст

hAusWeis использует браузерный realtime, синхронные межсервисные вызовы, асинхронные доменные события и Temporal Workflows. Отдельные схемы и сериализаторы для каждого канала создают дублирование моделей и неоднозначность эволюции контрактов.

## Решение

**Protocol Buffers (Protobuf) — единый формат сериализации всех внутренних прикладных сообщений hAusWeis.** Каталог `proto/` — единый источник истины. JSON Schema и MessagePack не используются как внутренние runtime-контракты.

| Участок | Транспорт | Формат |
|---|---|---|
| Rust/WASM frontend ↔ Gateway/Realtime | WebSocket binary frames | Protobuf |
| Gateway ↔ backend services | gRPC | Protobuf |
| Асинхронные события между сервисами | NATS JetStream | Protobuf |
| Temporal Worker ↔ Temporal Server | Temporal Protocol | Protobuf (собственный протокол Temporal) |
| Бизнес-payload Workflow/Activity | Temporal payload conversion / data converter | Версионируемые типизированные Protobuf messages |
| Источник контрактов | `proto/**/*.proto` | Protobuf IDL |

## Нормативные правила

1. Контракты хранятся в одном каталоге `proto/`; package names включают major version, например `hausweis.transport.v1`.
2. Rust-типы генерируются из общих `.proto` для backend и WASM. Generated code не редактируется вручную.
3. Синхронные внутренние вызовы выполняются по gRPC/Tonic; внутренние REST API не вводятся.
4. Frontend использует WebSocket с binary frames и Protobuf envelopes, а не gRPC-Web. Каждая frame содержит одно сериализованное envelope-сообщение.
5. WebSocket envelope включает message ID, request ID, correlation ID, message type, protocol version и opaque payload bytes. Спецификация transport также определяет handshake/auth, heartbeat, multiplexing, reconnect/resume, cancellation, limits и backpressure.
6. NATS subjects отвечают за маршрутизацию; event envelope и payload — Protobuf. События версионируются и содержат event/correlation/causation IDs и W3C trace context.
7. Temporal's internal service protocol не подменяется прикладными контрактами. Workflow/Activity payload types — отдельные Protobuf messages с правилами совместимости, учитывающими replay старой Workflow History.
8. Поля Protobuf не переиспользуют номера; удалённые номера и имена объявляются `reserved`. Изменения проходят Buf lint и wire-compatibility check в CI.
9. JSON допускается только на внешних интеграционных границах, если этого требует сторонний API. Внутренние runtime JSON и MessagePack запрещены.

## Инструментарий

- Buf CLI — lint и проверка wire compatibility.
- Tonic — gRPC transport и generated server/client stubs.
- Protobuf Rust code generation — единый build-time pipeline для native и WASM consumers; конкретная реализация генерации фиксируется в workspace build tooling.
- Generated artifacts не становятся альтернативным источником истины.

## Последствия

Положительные:
- единые типы и wire semantics на всех внутренних границах;
- меньше ручного mapping между frontend, gateway, services и event consumers;
- формальная проверка backward compatibility;
- единая стратегия версионирования.

Затраты и ограничения:
- требуется дисциплина эволюции Protobuf-схем;
- браузерный WebSocket envelope и multiplexing — прикладной протокол, который нужно тестировать независимо от gRPC;
- Temporal payload compatibility требует особой осторожности: старые workflow executions могут воспроизводиться на новой версии worker;
- Protobuf не отменяет необходимость валидации бизнес-инвариантов на стороне сервиса-владельца.
