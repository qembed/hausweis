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
npm install
npm run watch
```

Rollup dev server обслуживает приложение и включает livereload.

## Production build

```bash
npm install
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
