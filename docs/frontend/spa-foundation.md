# SPA foundation — техническое задание

**Статус:** согласованное направление реализации; текущая реализация остаётся тестовым каркасом.  
**Область:** browser SPA hAusWeis.  
**Ограничение текущего этапа:** mock-only, без подключения backend.

## 1. Цель

Подготовить устойчивый frontend-фундамент, на котором можно разрабатывать интерфейс и пользовательские сценарии независимо от готовности backend-контрактов.

После стабилизации backend-контрактов должна заменяться реализация API adapter/port, а не переписываться UI и доменная модель приложения.

## 2. Зафиксированный технологический стек

- Rust → WebAssembly (wasm32-unknown-unknown).
- Dominator для декларативного построения DOM.
- futures-signals для FRP и реактивного состояния.
- Rollup и @wasm-tool/rollup-plugin-rust для сборки.
- CSS с централизованными design tokens.
- На текущем этапе — только локальный mock provider.
- В дальнейшем — сгенерированные Protobuf-типы и ConnectRPC over HTTP(S).
- Realtime в дальнейшем — Centrifugo по WebSocket; не использовать WebSocket для обычных API.

Версии инструментов должны соответствовать закреплённым в репозитории toolchain и lock-файлам. Не обновлять зависимости произвольно в рамках реализации экранов.

## 3. Архитектурные границы

### Сейчас

- SPA не вызывает backend и не делает сетевых запросов.
- Mock provider возвращает детерминированные локальные данные.
- Не вводить временный REST/JSON API и не имитировать backend-контракт.
- Не создавать frontend DTO, выдаваемые за окончательные Protobuf-контракты.
- UI зависит от frontend API port, а не от конкретной mock-реализации.

### После стабилизации backend

- Реализовать adapter для сгенерированных Protobuf bindings и ConnectRPC.
- Сохранить UI и доменные сценарии; заменить provider через composition/configuration.
- Не добавлять Gateway/BFF между браузером и сервисами.
- Не переносить обычные RPC на WebSocket.

Frontend API port — внутренняя граница SPA, а не альтернативный источник истины для backend-контракта.

## 4. Обязательные правила FRP

Архитектура строится по потоку:

~~~text
authoritative facts → pure signal derivations → signal-bound DOM
~~~

1. **Единственный источник истины.** В Mutable хранить только самостоятельные факты состояния.
2. **Derived state не дублировать.** Вычисляемые значения получать через SignalExt (map, map_ref, dedupe и другие подходящие операторы). Не заводить Mutable для значения, которое можно вывести из другого состояния.
3. **DOM декларативен.** Обновление интерфейса выполняется через signal bindings Dominator. Не использовать imperative DOM mutation.
4. **Views не выполняют эффекты.** Компоненты отображают сигналы и отправляют события; сеть, таймеры и иные побочные действия находятся за пределами view.
5. **Чистые преобразования остаются чистыми.** Reducers, selectors, route parsing и validation не выполняют I/O и не меняют внешнее состояние.
6. **Эффекты имеют владельца.** Для каждого async effect определить owner/lifecycle, состояние выполнения, обработку ошибки, timeout и cancellation policy там, где это применимо.
7. **Явные переходы состояния.** Не моделировать один процесс набором потенциально противоречивых bool-флагов.

Рекомендуемая организация: facts/state отдельно, pure derivations/selectors отдельно, effects/use-cases отдельно, view/components отдельно. Это логические границы; не нужно создавать файлы ради файлов.

## 5. Каркас приложения и навигация

Реализовать адаптивный application shell:

- sidebar/navigation;
- topbar;
- основная область контента;
- область уведомлений;
- состояния загрузки, пустого результата и ошибки;
- not-found экран.

Минимальный набор маршрутов:

| Route | Назначение |
|---|---|
| / | Главная / redirect или landing |
| /dashboard | Dashboard |
| /organizations | Список организаций |
| /organizations/new | Создание организации |
| /organizations/:id | Карточка организации |
| /profile | Профиль |
| /settings | Настройки |

Требования к навигации:

- внутренние переходы не должны приводить к полной перезагрузке страницы;
- поддержать browser back/forward;
- разбор URL в route model — чистая функция;
- неизвестный маршрут отображает 404;
- прямое открытие поддерживаемого URL должно корректно обрабатываться приложением и dev/prod hosting configuration.

Не реализовывать сложный router самостоятельно, если для выбранного стека появится подходящая стабильная библиотека; решение должно сохранять FRP-подход и тестируемость route model.

## 6. Первый демонстрационный доменный сценарий: Organizations

Реализовать три экрана на mock data.

### 6.1. Список организаций

Отображать название, тип организации, статус, дату создания и действие «Создать организацию».

Дополнительно:
- локальный поиск/фильтрация;
- empty state;
- loading/error state, даже если mock provider использует искусственную задержку;
- повтор операции после ошибки.

### 6.2. Создание организации

Поля:
- отображаемое название;
- тип организации;
- регистрационный номер — если применимо к выбранному типу.

Поведение:
- локальная проверка обязательных полей и очевидных ограничений формы;
- понятные сообщения об ошибках;
- состояния idle/submitting/success/error;
- защита от повторной отправки во время выполнения;
- результат mock-операции должен быть явно обозначен как тестовый.

Не дублировать во frontend окончательные бизнес-правила и backend validation. Сервер останется источником истины.

### 6.3. Карточка организации

Отображать название, тип, статус, mock-информацию о владельце и секцию участников как placeholder.

Не реализовывать полноценное управление участниками до появления соответствующих backend-контрактов.

## 7. Frontend API port и mock provider

UI и use-cases должны зависеть от абстракции операций, а не от конкретного mock provider.

Ориентировочная граница для первого сценария:
- получить список организаций;
- создать организацию;
- получить организацию по идентификатору.

Конкретные Rust-типы и сигнатуры выбрать с учётом async/FRP модели приложения. Эти интерфейсы не являются backend-контрактом и могут быть адаптированы при генерации Protobuf bindings.

Mock provider должен:
- работать полностью локально, без fetch/XHR и других сетевых вызовов;
- возвращать детерминированные данные;
- поддерживать сценарии success, empty и error;
- при необходимости имитировать задержку;
- не использовать реальные персональные данные;
- быть заменяемым через composition/configuration, без условных ветвлений по всему UI.

Не показывать mock-успех как подтверждение реальной серверной операции.

## 8. Модель состояний интерфейса

Для каждого асинхронного сценария определить исчерпывающие состояния. Например:
- Idle;
- Loading;
- Success(data);
- Empty;
- Error(error);
- Submitting;
- Created(result).

Не все состояния обязаны находиться в одном enum: модель должна отражать реальный жизненный цикл конкретного use-case и не допускать невозможных комбинаций.

Для ошибок предусмотреть безопасное пользовательское сообщение и действие retry там, где повтор операции корректен.

## 9. UI foundation и дизайн-система

Создать базовые CSS tokens:
- цвета и семантические роли цветов;
- типографика;
- spacing scale;
- радиусы;
- тени;
- breakpoints;
- размеры и состояния интерактивных элементов.

Минимальный набор переиспользуемых компонентов:
- Button;
- Input;
- Select;
- Checkbox;
- Modal;
- Card;
- Badge;
- Table;
- Alert;
- Spinner;
- EmptyState.

Компоненты должны быть presentation-level: без доменной бизнес-логики и прямого обращения к API. Обеспечить клавиатурную навигацию, видимый focus state, семантическую разметку и базовую доступность форм.

## 10. Рекомендуемая структура

Структура ниже — ориентир, а не требование создавать пустые модули заранее:

~~~text
apps/hausweis-spa/
├── Cargo.toml
├── package.json
├── package-lock.json
├── rollup.config.mjs
├── index.html
├── src/
│   ├── main.rs
│   ├── app.rs
│   ├── app/
│   │   ├── state.rs
│   │   ├── routes.rs
│   │   ├── shell.rs
│   │   └── components/
│   ├── domain/
│   │   └── organization/
│   ├── frp/
│   │   ├── effects.rs
│   │   └── selectors.rs
│   ├── api/
│   │   ├── port.rs
│   │   └── mock/
│   └── ui/
│       ├── layout.rs
│       └── components/
├── styles/
│   ├── reset.css
│   ├── tokens.css
│   ├── layout.css
│   └── components.css
└── tests/
~~~

Организовывать код по реальным границам ответственности и не дробить простые модули без необходимости.

## 11. Тестирование и качество

### Unit tests
- pure route parsing и route serialization;
- pure selectors/derived transformations;
- переходы состояний use-cases;
- frontend validation;
- mock provider: success, empty, error.

### Integration / smoke
- переходы между основными маршрутами;
- создание организации через UI → frontend port → mock provider;
- отображение loading/success/error/empty;
- обработка неизвестного маршрута;
- production build и загрузка WASM bundle.

### Build/CI
- Rust checks для wasm target;
- cargo fmt --check;
- cargo clippy и тесты в согласованном workspace scope;
- npm dependency installation через npm ci при наличии lock-файла;
- Rollup production build;
- не включать production source maps без отдельной необходимости;
- не коммитить node_modules/ и build artifacts.

## 12. Этапы реализации

### Итерация 1 — Foundation
- проверить и стабилизировать текущий shell;
- определить authoritative app state и FRP conventions;
- реализовать базовую навигацию и 404;
- подготовить design tokens и адаптивный layout.

**Результат:** приложение запускается, навигация работает, архитектурные FRP-правила соблюдены.

### Итерация 2 — Organizations mock scenario
- определить frontend API port;
- реализовать mock provider;
- реализовать список, создание и карточку организации;
- добавить состояния loading/empty/error/success.

**Результат:** демонстрационный сценарий проходит целиком без backend и без сетевых вызовов.

### Итерация 3 — Quality
- unit tests и UI smoke/integration tests;
- responsive layout;
- доступность форм и компонентов;
- проверить отсутствие mirrored derived state и imperative DOM;
- проверить production build.

**Результат:** воспроизводимый mock-only SPA foundation с проверяемыми критериями качества.

### Итерация 4 — Backend integration readiness
- описать соответствие frontend port будущим RPC;
- определить место подключения generated Protobuf/ConnectRPC adapter;
- зафиксировать mapping transport errors → UI errors;
- подготовить переключение provider через composition/configuration.

**Результат:** понятная точка интеграции без преждевременной реализации сетевого клиента.

Подключать реальный backend только после согласования и стабилизации OrganizationService contract и прохождения соответствующих security gates.

## 13. Явно вне объёма текущего этапа

- реальная регистрация, login и session management;
- JWT, refresh tokens и хранение токенов;
- реальный ConnectRPC client до стабилизации контракта;
- предварительное создание Protobuf DTO/контрактов организации на стороне SPA;
- реальные CRUD-операции и persistence;
- Centrifugo, WebSocket subscriptions и presence;
- Temporal workflows;
- offline-first и синхронизация;
- полноценный RBAC/ACL management UI;
- реальные персональные данные.

## 14. Definition of Done

- [ ] SPA локально запускается в mock-only режиме.
- [ ] Production Rollup build создаёт рабочий Rust/WASM bundle.
- [ ] Есть shell, основные маршруты, browser back/forward и 404.
- [ ] Реализованы list/create/detail для Organizations.
- [ ] UI использует frontend API port; mock provider изолирован от UI.
- [ ] Mock provider не выполняет сетевых запросов и поддерживает success/empty/error.
- [ ] Для async use-cases определены состояния, owner и error handling.
- [ ] Derived state вычисляется сигналами и не дублируется в Mutable.
- [ ] DOM обновляется декларативно через signal bindings; imperative DOM mutation отсутствует.
- [ ] Pure transformations не содержат side effects.
- [ ] Есть unit tests для pure logic и mock provider.
- [ ] Есть smoke/integration coverage основных пользовательских сценариев.
- [ ] UI адаптивен и имеет базовую клавиатурную доступность.
- [ ] CI проверяет Rust/WASM и production frontend build.
- [ ] Документация явно фиксирует mock-only границу и точку будущей ConnectRPC интеграции.

---

**Ключевое правило:** до готовности backend-контракта разрабатываем полноценный интерфейс и локальные сценарии, но не придумываем сетевой контракт. Когда backend будет готов, подключаем Protobuf/ConnectRPC adapter за уже существующим frontend API port.
