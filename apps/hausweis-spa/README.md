# hAusWeis SPA — test shell

Минимальный Rust/WASM + Dominator каркас в mock-only режиме.

## Запуск

Установить Trunk и wasm target для toolchain из корневого rust-toolchain.toml, затем из каталога apps/hausweis-spa:

~~~bash
rustup target add wasm32-unknown-unknown
cargo install trunk
trunk serve
~~~

## Проверки из корня

~~~bash
cargo test -p hausweis-spa
cargo check -p hausweis-spa --target wasm32-unknown-unknown
~~~

Сетевых вызовов, авторизации и сохранения организации пока нет. Routes — pure model; полноценный router и экраны добавляются после стабилизации backend-контракта.
