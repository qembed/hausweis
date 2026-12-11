# ADR-0008: Realtime через WebSocket и MessagePack

- Статус: Заменено ADR-0014 (Protobuf contract standard)

## Решение (историческое; больше не применяется)

Realtime — edge delivery service, использующий WebSocket over TLS и MessagePack/Serde. Он не владеет доменными фактами. Подписка авторизуется при установке и повторно при reconnect; клиент хранит cursor и восстанавливает подписки после переподключения.

Активные connections и ephemeral subscriptions находятся в памяти экземпляра. Durable consumer offsets принадлежат JetStream. PostgreSQL используется только для долговременных уведомлений, если это отдельная продуктовая функция Notification Service, а не для socket state.

Delivery — at-least-once с дедупликацией; snapshot refresh выполняется через HTTP API при потере доступного диапазона событий.


> Это ADR сохранено как историческая запись. Решение о MessagePack отменено ADR-0014: WebSocket использует binary frames с Protobuf envelopes и типизированными Protobuf payloads.
