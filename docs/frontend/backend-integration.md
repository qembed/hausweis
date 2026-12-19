# SPA ↔ backend: точка интеграции и mapping ошибок

**Статус:** подготовка (Итерация 4 из `spa-foundation.md`). Сетевой клиент **не** реализован,
контракт `OrganizationService` не стабилен. Документ описывает, *куда* и *как* подключится adapter,
и не определяет сам контракт.

## 1. Граница

UI и use-cases зависят только от порта `api::OrganizationApi` (`apps/hausweis-spa/src/api/mod.rs`):

~~~text
pages / app  →  usecase (модели экранов)  →  Api = Rc<dyn OrganizationApi>  →  провайдер
                                                                               ├─ api::mock (сейчас)
                                                                               └─ adapter Protobuf/ConnectRPC (потом)
~~~

Провайдер выбирается в одном месте — composition root `start()` в `src/lib.rs`. Замена mock на adapter
меняет эту функцию и не затрагивает `pages`, `app`, `usecase`, `domain`.

## 2. Соответствие порта будущим RPC

Порт описывает операции по смыслу. Имена RPC, типы запросов и ответов определит контракт
`OrganizationService`; frontend их не предвосхищает.

| Операция порта | Смысл | Идемпотентность | Повтор после ошибки |
|---|---|---|---|
| `list_organizations()` | список организаций, видимых пользователю | да (чтение) | безопасен |
| `get_organization(id)` | карточка по идентификатору | да (чтение) | безопасен |
| `create_organization(new)` | создание организации | **нет**, пока контракт не вводит ключ идемпотентности | после таймаута результат неизвестен |

Типы `domain::{Organization, NewOrganization, OrganizationId, ...}` — внутренние типы SPA. Adapter
преобразует сгенерированные Protobuf-типы в них и обратно; обратное не допускается.

## 3. Политика выполнения запросов

- Каждый вызов порта из use-case выполняется под дедлайном `usecase::REQUEST_TIMEOUT_MS` (10 с).
  По истечении запрос отменяется (future отбрасывается), а модель получает `ApiError::Timeout`.
- Чтение: ошибка `Timeout`/`Unavailable` → alert с действием «Повторить».
- Запись (`create_organization`): после `Timeout` сообщение предупреждает, что операция могла быть
  выполнена (`ApiError::user_message_for_write`); повтор остаётся доступным, но пользователю
  предлагается сначала проверить результат. Окончательно проблему закроет ключ идемпотентности в контракте.
- Отправка формы выполняется отсоединённо (`spawn_detached`): уход с экрана не обрывает уже
  отправленный запрос, итог сообщается через уведомление.

## 4. Mapping ошибок transport → `ApiError`

Adapter обязан свести любую транспортную ошибку к `ApiError`. Подробности (тексты сервера, коды,
trace id) в UI не попадают.

| Источник | `ApiError` | Комментарий |
|---|---|---|
| Connect `not_found` | `NotFound` | |
| Connect `unavailable`, сбой сети, нет ответа | `Unavailable` | повтор допустим |
| Connect `deadline_exceeded`, клиентский дедлайн (`frp::timeout`) | `Timeout` | повтор допустим, для записи см. §3 |
| Connect `resource_exhausted`, `aborted` | `Unavailable` | при необходимости позже отдельный вариант |
| Connect `internal`, `unknown`, `data_loss`, `unimplemented` | `Unavailable` | детали только в логе |
| Connect `canceled` | не отображается | отмену инициирует владелец задачи (`Task` отброшен) |
| Connect `invalid_argument`, `failed_precondition`, `already_exists`, `out_of_range` | **нет в модели** | понадобится вариант вроде `Rejected` с ошибками по полям; сервер остаётся источником истины (§6.2 спеки), `ApiError` перестанет быть `Copy` |
| Connect `unauthenticated`, `permission_denied` | **нет в модели** | вне объёма до появления auth (§13 спеки) |

Таблицу нужно сверить с контрактом и security gates, когда он стабилизируется.

## 5. Чек-лист подключения adapter

1. Сгенерированные Protobuf-типы и ConnectRPC-клиент подключаются отдельным модулем в `src/api/`.
2. Adapter реализует `OrganizationApi`, используя маппинг из §4 и преобразование типов из §2.
3. `start()` выбирает провайдер по конфигурации сборки или окружения без условных ветвлений в UI.
4. Mock остаётся для тестов и демонстрации сценариев (`?mock=…`).
5. Smoke-тесты (`tests/smoke.rs`) продолжают работать на mock; adapter проверяется отдельно.
