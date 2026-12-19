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

Сетевых вызовов, авторизации и сохранения организации пока нет. Routes — pure model; полноценный router и экраны добавляются после стабилизации backend-контракта.

## Mock-only граница

SPA не выполняет сетевых запросов. UI и use-cases зависят только от порта `api::OrganizationApi`
(`src/api/mod.rs`), единственная реализация — локальный `api::mock::MockOrganizationApi`.
Провайдер выбирается в composition root — функции `start()` в `src/lib.rs`. Когда контракт
`OrganizationService` стабилизируется, adapter поверх сгенерированных Protobuf-биндингов и
ConnectRPC реализует тот же trait и подставляется там же; экраны и use-cases не меняются.
Типы в `src/domain.rs` — внутренние типы SPA, а не backend-контракт.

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
- `src/frp.rs` — владение задачами и таймер;
- `src/ui.rs`, `src/pages.rs`, `src/app.rs` — компоненты, экраны и оболочка (только wasm);
- `styles/` — design tokens, reset, layout, компоненты.

Всё, кроме `ui`, `pages` и `app`, тестируется нативным `cargo test`.
