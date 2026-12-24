# Frontend engineering rules — Dominator + FRP

**Для LLM-агентов:** рабочая инструкция с проверяемыми правилами и примерами из кода — [`docs/frontend/LLM.md`](frontend/LLM.md).

**Нормативный источник:** переданный проектом файл FRP_DOMINATOR_RULES_3.md. Этот документ фиксирует архитектурные ограничения для всего frontend hAusWeis; подробные правила API и code-review остаются в исходном документе.

**Стек:** Rust → WebAssembly, dominator 0.5.38, futures-signals 0.3.34, wasm-bindgen. Перед использованием API сверять сигнатуры с закреплёнными версиями crate.

## 1. Обязательная парадигма

Frontend — Functional Reactive Programming, а не imperative DOM application.

~~~text
user / network events
        |
        v
thin handler or owned driver
        |
        v
Mutable state (facts; single source of truth)
        |
        v
pure derivations (signals)
        |
        v
Dominator DOM bindings
~~~

1. Факты хранятся в Mutable<T>, MutableVec<T>, MutableBTreeMap<K,V>.
2. Вычисляемые значения — signals; нельзя зеркалировать derived state в отдельные Mutable.
3. DOM properties один раз связываются с signals; запрещены ручной redraw и imperative DOM mutation.
4. Бизнес-решения — pure functions над обычными значениями.
5. I/O, timers и async work находятся на effect boundary и имеют явного владельца/правило отмены.

## 2. Границы слоёв

| Слой | Разрешено | Запрещено |
|---|---|---|
| Pure model / route / rules | Structs, enums, pure functions, validation, deterministic transitions | Mutable, Signal, Dom, web_sys, async, I/O |
| State | Владеть Mutable, предоставлять named transition methods | Views, DOM APIs, unmanaged tasks |
| Derivation | Signal combinators с pure closures | Mutations, I/O, task spawning, hidden reads через get() |
| View | Строить Dom, bind signals, thin handlers, element-scoped futures | I/O, domain branching, imperative DOM, get() для меняющихся значений |
| Handler | Прочитать snapshot/event element и вызвать один named method | Бизнес-логика, spawn_local, lock across await |
| Effect / driver | Async I/O, наблюдение signals, запись через state methods | Build Dom, query DOM, захват собственного Rc task owner |
| Router | Pure URL parsing, Dominator routing APIs | Mirrored route Mutable, прямое изменение window/history |

Dependency direction: pure ← state ← api/task ← nav ← components ← screens ← app ← lib. Нижние слои не импортируют верхние.

## 3. State и decisions

- У каждого факта ровно один владелец.
- Взаимоисключающие состояния моделируются enum, а не набором bool/Option.
- Изменения состояния выполняются через именованные методы, чтобы инварианты были централизованы.
- Разные по смыслу идентификаторы получают разные newtypes.
- Pure decision functions возвращают явные enum outcomes; match должен быть exhaustive.
- Время, ID и randomness передаются в pure function аргументами.
- Один и тот же pure predicate управляет UI affordance и проверкой команды.
- Derived value никогда не хранится во втором Mutable с ручной синхронизацией.

## 4. Signals и DOM

- Использовать map, map_ref!, switch, map_future, dedupe и signal-vector combinators.
- Перед child_signal обязательно dedupe: child_signal заменяет дочерний DOM при каждом emission.
- Для реактивных коллекций использовать children_signal_vec.
- Сохранять identity строк через MutableVec<Rc<Row>>; менять Mutable-поля строки, не заменять row node.
- Меняющиеся значения связывать через *_signal bindings.
- Для input value/checked/disabled использовать DOM properties (prop_signal), а не путать их с HTML attributes.
- Не использовать imperative DOM lookup/mutation.
- CSS classes создавать один раз, не при каждом render.
- visible_signal сохраняет node и subscriptions; child_signal создаёт/уничтожает subtree. Выбор осознанный.

## 5. Events, async и ownership

- Event handlers тонкие: извлечь нужные данные и вызвать один named method.
- Не запускать unmanaged futures из view или event handler.
- У каждой future есть владелец и lifecycle/cancellation policy: element-scoped future, task slot/scope или screen-owned driver.
- Не держать mutable lock через await.
- Latest-wins отмена подходит для поиска/перезагрузки; ordered command channel — для команд, которые нельзя пропускать.
- Защищать non-idempotent submit от двойного запуска.
- prevent_default требует preventable event options.
- Не захватывать Rc владельца в task, хранящийся самим этим владельцем.

## 6. Routing

- URL — единственный источник истины для текущего route.
- Route::parse / from_href / to_url — pure; round-trip tests обязательны.
- Один общий route signal; screen выводится из route + auth state.
- Access guards — pure decisions; redirect выполняется owned driver.
- Навигация через dominator::routing::go_to_url / replace_url; не обращаться напрямую к window.location/history.
- Ссылки сохраняют реальный href и поведение ctrl/cmd/shift/alt/middle click.
- Shell остаётся смонтированным, меняется только область страницы.

## 7. Рекомендуемая структура SPA

~~~text
src/
  lib.rs
  prelude.rs
  model/       # pure frontend value types
  route/       # pure URL parsing and route types
  rules/       # pure access/presentation decisions
  state/       # app/session state and transitions
  api/         # async HTTP / websocket boundary
  task/        # task slots, scopes, cancellation
  nav/         # one router signal and navigation helpers
  components/  # reusable Dominator views
  screens/     # screen-specific state and views
  app.rs       # shell and route-to-screen binding
~~~

У каждого SPA собственные app state и route tree. Можно разделять design tokens, low-level widgets и generated API/event contracts, но не единый глобальный Mutable state между customer, contractor и admin.

## 8. Сетевой API и Protobuf

- Обычные API-вызовы из браузера идут напрямую в backend services через ConnectRPC over HTTP(S); NGINX выполняет только edge routing и TLS termination.
- SPA использует сгенерированные Protobuf-типы и ConnectRPC client bindings из общего каталога proto; wire-модели вручную не дублируются.
- Access token передаётся через ConnectRPC HTTP transport; обработка UNAUTHENTICATED, PERMISSION_DENIED, INVALID_ARGUMENT и сетевых ошибок централизуется в API boundary.
- WebSocket не используется для обычных RPC. Он остаётся отдельным каналом realtime через Centrifugo; бинарные Protobuf-сообщения определяются realtime-контрактами.
- API driver владеет async lifecycle, cancellation, timeout и обработкой ошибок; retry допускается только для безопасных/idempotent операций.
- JSON допускается для внешних интеграций и диагностических представлений, но не как внутренний wire format прикладных сервисов.

## 9. Testing и Definition of Done

- Native unit tests покрывают все ветви pure route, validation, access и transition functions.
- Обязательные route parse/serialize round-trip tests.
- Signal derivations от Mutable тестируются native futures executor там, где возможно.
- API effects тестируются на success/failure/cancellation/duplicate submit.
- WASM compile checks выполняются на закреплённом toolchain.
- Перед завершением feature: нет mirrored derived state; нет mutations в signal combinators; нет imperative DOM; child_signal inputs deduped; у каждой future есть owner; route decisions pure; enum matches exhaustive; fmt/test/wasm check/clippy проходят.

## 10. Визуальная система

Светлая «чертёжная доска» hAusWeis: едва заметная сетка (24 и 120 px) на холодном светлом фоне, бирюзовое и фиолетовое свечение в углах, белые карточки с крупным скруглением (20 px) и мягкой синей тенью. Главное действие — градиент «синий → фиолетовый», остальные кнопки белые с тонкой рамкой. Шрифты: Manrope (текст) и JetBrains Mono (подписи и служебные метки).

Все значения — design tokens в `apps/hausweis-spa/src/styles.rs`; компоненты берут только токены. Визуальный слой не нарушает FRP: все состояния представляются через bindings. Контраст текста WCAG AA, keyboard navigation, visible focus, reduced motion.

## 11. Порядок реализации feature

1. Определить facts, derived values, decisions, effects и routes.
2. Добавить newtypes/enums.
3. Реализовать pure rules и native tests.
4. Добавить state с named transition methods.
5. Добавить signal derivations.
6. Построить leaf components и screens.
7. Добавить thin event handlers.
8. Добавить owned async effects.
9. Добавить routes и round-trip tests.
10. Провести review по полному FRP_DOMINATOR_RULES_3.md.


## 12. Тестовый SPA-каркас

В репозитории есть отдельный workspace crate apps/hausweis-spa (Rust/WASM + Dominator). Сейчас он намеренно работает в mock-only режиме. UI показывает shell и состояние тестового подключения; State содержит только факты, а отображаемые значения выводятся через signals. CreateOrganization не вызывает backend и не имитирует успешную запись в БД. API boundary обозначает место будущего ConnectRPC клиента. Полноценные экраны начинаются после согласования request/response, auth и error semantics.

~~~bash
cargo test -p hausweis-spa
cargo check -p hausweis-spa --target wasm32-unknown-unknown
~~~
