# hAusWeis SPA — test shell

Минимальный Rust/WASM + Dominator каркас в mock-only режиме. Сборка и dev server используют Rollup по образцу [Dominator TodoMVC](https://github.com/Pauan/rust-dominator/tree/master/examples/todomvc).

## Требования

- Rust toolchain из корневого `rust-toolchain.toml`
- target `wasm32-unknown-unknown`
- Node.js и npm

## Запуск

Из каталога `apps/hausweis-spa`:

```bash
rustup target add wasm32-unknown-unknown
npm ci
npm run watch
```

Rollup dev server обслуживает приложение и включает livereload.

## Production build

```bash
npm ci
npm run build
```

Готовые статические файлы находятся в `dist/`.

## Проверки Rust

Из корня workspace:

```bash
cargo test -p hausweis-spa
cargo check -p hausweis-spa --target wasm32-unknown-unknown
```

Браузерные smoke-тесты (нужны Chrome, ChromeDriver и `wasm-bindgen-test-runner` версии из `Cargo.lock`):

```bash
cargo install wasm-bindgen-cli --version <версия wasm-bindgen из Cargo.lock>
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
  cargo test -p hausweis-spa --target wasm32-unknown-unknown --test smoke
```

Сетевых вызовов, авторизации и сохранения организации пока нет: приложение целиком работает на локальном mock-провайдере.
Реализованы shell с навигацией и 404, экраны Organizations (список, создание, карточка) с состояниями
loading/empty/error/success и дедлайном запросов.

## Mock-only граница

SPA не выполняет сетевых запросов. UI и use-cases зависят только от порта `api::OrganizationApi`
(`src/api/mod.rs`), единственная реализация — локальный `api::mock::MockOrganizationApi`.
Провайдер выбирается в composition root — функции `start()` в `src/lib.rs`. Когда контракт
`OrganizationService` стабилизируется, adapter поверх сгенерированных Protobuf-биндингов и
ConnectRPC реализует тот же trait и подставляется там же; экраны и use-cases не меняются.
Типы в `src/domain.rs` — внутренние типы SPA, а не backend-контракт.
Точка подключения adapter, соответствие порта будущим RPC и mapping ошибок —
в [`docs/frontend/backend-integration.md`](../../docs/frontend/backend-integration.md).

Сценарий mock задаётся параметрами адреса при открытии приложения:

| Параметр | Значение |
|---|---|
| `?mock=success` | данные по умолчанию |
| `?mock=empty` | пустой список, создание работает |
| `?mock=error` | все операции завершаются ошибкой |
| `?mock=flaky` | первая попытка каждой операции неудачна, повтор проходит |
| `?mock=hang` | операции не завершаются; через 10 с срабатывает таймаут (`ApiError::Timeout`) |
| `&latency=<мс>` | искусственная задержка, по умолчанию 400, максимум 5000 |

Созданные организации живут только в памяти и пропадают при перезагрузке страницы.

## Структура

- `src/route.rs`, `src/nav.rs`, `src/domain.rs` — чистая логика (маршруты, решение по клику, валидация, селекторы);
- `src/api/` — порт и mock-провайдер;
- `src/usecase.rs` — модели состояний экранов; владеют асинхронными эффектами;
- `src/frp.rs` — владение задачами, таймер, дедлайн (`timeout`) и сигнальные операторы;
- `src/page_meta.rs` — чистые названия разделов и заголовок вкладки;
- `src/ui.rs`, `src/pages.rs`, `src/app.rs`, `src/platform.rs` — компоненты, экраны, оболочка и мосты к браузерным API (только wasm);
- `tests/smoke.rs` — браузерные smoke-тесты;
- `src/styles.rs` — глобальные стили (design tokens, reset, layout, компоненты): `dominator::stylesheet!`, регистрируются один раз в `start()` (только wasm). Правила `@media` и `@keyframes` `stylesheet!` выразить не может — они лежат строкой `AT_RULES` в том же файле.

Всё, кроме `ui`, `pages`, `app`, `platform` и `styles`, тестируется нативным `cargo test`.

## FRP-соглашения

Инструкция для LLM-агентов (правила, примеры, проверки перед сдачей): [`docs/frontend/LLM.md`](../../docs/frontend/LLM.md).

Поток: **факты → чистые производные (сигналы) → DOM, привязанный к сигналам.**

- `Mutable` хранит только самостоятельные факты. Маршрут не хранится: он выводится из URL
  (`routing::url()`) чистой функцией `Route::from_href`.
- Модель экрана открывает наружу только *входные* факты, которые пишет view (поля формы, фильтры),
  и сигналы. Результаты загрузки и отправки (`load`, `phase`) закрыты и меняются лишь эффектами модели.
- Экран владеет своими фактами и эффектами (`usecase.rs`); эффект живёт, пока жива модель
  (`frp::Task`), либо явно отсоединён (`spawn_detached`).
- Каждый вызов API выполняется под дедлайном (`REQUEST_TIMEOUT_MS`).
- Чистая логика (`route`, `nav`, `domain`, `page_meta`) не знает про DOM и ввод-вывод.

Осознанные исключения, где используется платформенный API (других быть не должно):

| Место | Что | Почему допустимо |
|---|---|---|
| `ui::modal` | `showModal()` на вставке `<dialog>` | нативный focus trap, Esc и inert-фон; факт «открыто» остаётся в `Mutable<bool>` |
| `ui::text_field`, `select_field`, `checkbox` | чтение `element.value()`/`checked()` в обработчике события | двусторонняя привязка: событие → факт; значение в DOM задаётся сигналом (`prop_signal`) |
| `ui::route_link` | `routing::go_to_url` в обработчике клика | решение принимает чистая `nav::decide`; обработчик лишь применяет его |
| `app::render` | `document.title` и фокус на `<main>` | эффекты, привязанные к сигналу маршрута и принадлежащие оболочке; сам вызов — в `platform.rs` |
