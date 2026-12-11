# ADR-0015: Rust Protobuf runtime и разделение message/gRPC crates

- Статус: Заменено ADR-0018
- Дата: 2026-12-11
- Контекст: ADR-0014, Rust backend и Rust/WASM frontend

Первоначальное решение использовало Prost для Protobuf messages и Tonic для backend gRPC. Оно сохранено как историческая запись. Текущий стандарт — Buffa + ConnectRPC согласно ADR-0018.
