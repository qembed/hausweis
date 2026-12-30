# Rust + Dominator + FRP — универсальный Longread для LLM

Это проектно-независимое руководство для LLM-агентов и разработчиков, работающих с Rust, Dominator и FRP. Оно описывает общие правила построения реактивного интерфейса, практические паттерны и антипаттерны, работу со списками и роутингом.

Документ не задаёт архитектуру конкретного продукта, backend, API, дизайн-систему или структуру репозитория. Эти решения определяются отдельно в каждом проекте. Сигнатуры API и поведение макросов необходимо сверять с версиями crate, закреплёнными в конкретном workspace.

## Оглавление

- [I. Общая модель и правила разработки](#i-общая-модель-и-правила-разработки)
  - [Назначение и базовая модель](#1-назначение-документа)
  - [Ключевые принципы](#3-ключевые-принципы)
  - [Обязательные правила Dominator](#4-обязательные-правила)
  - [Архитектура состояния](#5-архитектура-состояния)
  - [Компоненты и обработчики событий](#6-правила-для-компонентов)
  - [Асинхронность и жизненный цикл](#8-асинхронность)
  - [Производительность, формы, стили и тестирование](#10-производительность)
  - [Антипаттерны общего уровня](#14-антипаттерны)
  - [Структура кода и чеклист](#15-рекомендуемая-структура-кода)
- [II. Реактивные списки: паттерны и антипаттерны](#ii-реактивные-списки-паттерны-и-антипаттерны)
  - [Модель SignalVec](#2-базовая-модель-списков-в-dominator)
  - [Паттерны списков](#4-паттерны)
  - [Антипаттерны списков](#5-антипаттерны)
  - [Чеклист списков](#6-проверочный-чеклист)
- [III. Роутинг](#iii-роутинг)
  - [URL как единственный источник маршрута](#url-единственный-источник-маршрута)
  - [Чистый разбор и сериализация маршрутов](#чистый-разбор-и-сериализация-маршрутов)
  - [Навигация и ссылки](#навигация-и-ссылки)
  - [Route signal и жизненный цикл shell](#route-signal-и-жизненный-цикл-shell)
  - [Тестирование маршрутов](#тестирование-маршрутов)

---

## Оглавление

- [I. Общая модель и правила разработки](#i-общая-модель-и-правила-разработки)
  - [Назначение и базовая модель](#1-назначение-документа)
  - [Ключевые принципы](#3-ключевые-принципы)
  - [Обязательные правила Dominator](#4-обязательные-правила)
  - [Архитектура состояния](#5-архитектура-состояния)
  - [Компоненты и обработчики событий](#6-правила-для-компонентов)
  - [Асинхронность и жизненный цикл](#8-асинхронность)
  - [Производительность, формы, стили и тестирование](#10-производительность)
  - [Антипаттерны общего уровня](#14-антипаттерны)
  - [Структура кода и чеклист](#15-рекомендуемая-структура-кода)
- [II. Реактивные списки: паттерны и антипаттерны](#ii-реактивные-списки-паттерны-и-антипаттерны)
  - [Модель SignalVec](#2-базовая-модель-списков-в-dominator)
  - [Паттерны списков](#4-паттерны)
  - [Антипаттерны списков](#5-антипаттерны)
  - [Чеклист списков](#6-проверочный-чеклист)
- [III. Роутинг](#iii-роутинг)
  - [URL как единственный источник маршрута](#url-единственный-источник-маршрута)
  - [Чистый разбор и сериализация маршрутов](#чистый-разбор-и-сериализация-маршрутов)
  - [Навигация и ссылки](#навигация-и-ссылки)
  - [Route signal и жизненный цикл shell](#route-signal-и-жизненный-цикл-shell)
  - [Тестирование маршрутов](#тестирование-маршрутов)

---

# I. Общая модель и правила разработки

# Правила написания фронтенд-кода на Rust Dominator в парадигме FRP

## 1. Назначение документа

Этот документ описывает правила и рекомендации для написания фронтенд-кода на Rust с использованием фреймворка **Dominator** в парадигме **FRP / Functional Reactive Programming**.

Цель правил — получить код, который:

- декларативен;
- реактивен;
- не содержит ручных манипуляций DOM;
- имеет предсказуемый поток данных;
- легко тестируется;
- использует сильные стороны Rust и Dominator;
- избегает избыточного состояния и побочных эффектов в view-слое.

---

## 2. Базовая модель приложения

Приложение на Dominator в стиле FRP должно строиться по схеме:

```text
Событие → Изменение состояния → Сигнал → Обновление DOM
```

Или более развернуто:

```text
Пользовательское событие
    ↓
Обработчик события
    ↓
Изменение источника состояния
    ↓
Производный сигнал
    ↓
Декларативное обновление DOM
```

Запрещено строить логику по схеме:

```text
Событие → Прямое изменение DOM
```

Dominator работает с реальным DOM, но делать это нужно через сигналы и декларативные методы, а не через ручной поиск и изменение элементов.

---

## 3. Ключевые принципы

### 3.1. Состояние — источник правды

Весь изменяемый интерфейс должен быть представлен через состояние.

Примеры источников состояния:

```rust
Mutable<bool>
Mutable<i32>
Mutable<String>
Mutable<Option<User>>
Mutable<AppState>
```

Состояние не должно храниться в DOM-элементах.

Неправильно:

```text
Считать текст из input, потом вручную менять другой div.
```

Правильно:

```text
Хранить значение в сигнале, а DOM отображать из этого сигнала.
```

---

### 3.2. DOM — функция от состояния

View-слой должен быть производным от состояния.

Правильная ментальная модель:

```rust
DOM = f(State)
```

Если состояние меняется, соответствующие части DOM должны автоматически обновляться через сигналы.

---

### 3.3. События только меняют состояние

Обработчики событий должны:

- менять состояние;
- вызывать функции обновления состояния;
- запускать побочные эффекты, если это необходимо;
- но не манипулировать DOM напрямую.

Пример:

```rust
.event({
    let state = state.clone();
    move |_: events::Click| {
        state.set(true);
    }
})
```

Нежелательно:

```rust
.event(move |_: events::Click| {
    // вручную находить элемент и менять текст
})
```

---

### 3.4. Производные данные должны быть сигналами

Если одно значение можно вычислить из другого, не нужно хранить его в отдельном `Mutable`, если только это не требуется для производительности или кэширования.

Неправильно:

```rust
let first_name = Mutable::new(String::new());
let full_name = Mutable::new(String::new());
```

Лучше:

```rust
let first_name = Mutable::new(String::new());
let last_name = Mutable::new(String::new());

let full_name = first_name.signal().map(|first| {
    format!("{} {}", first, last_name.get_cloned())
});
```

Если производное значение используется во многих местах и вычисление дорогое, можно отдельно рассмотреть кэширование, но по умолчанию предпочтение отдаётся производным сигналам.

---

## 4. Обязательные правила

### 4.1. Использовать декларативный `html!`

Для создания DOM использовать макрос `html!` из Dominator.

Пример:

```rust
html!("div",
    .text("Hello, world!")
)
```

Не использовать ручной DOM-монтаж через `document.create_element`, если это не вызвано особой необходимостью интеграции с внешней JS-библиотекой.

---

### 4.2. Использовать сигнальные методы для динамических значений

Для статических значений:

```rust
.text("Static text")
.attribute("type", "button")
.class("button")
```

Для динамических значений использовать сигнальные варианты:

```rust
.text_signal(...)
.attribute_signal(...)
.class_signal(...)
.child_signal(...)
```

Если точное имя метода в текущей версии Dominator отличается, следует использовать соответствующий реактивный метод из документации, но принцип остаётся тем же:

```text
Динамическое значение → сигнал
```

---

### 4.3. Условный рендеринг через `Option<Dom>`

Для условного отображения элементов использовать сигнал, возвращающий `Option<Dom>`.

Для `bool` предпочтителен функциональный стиль:

```rust
.child_signal(
    visible
        .signal()
        .map(|visible| visible.then(|| html!("p", .text("Hello"))))
)
```

Для перечислений использовать `match`:

```rust
.child_signal(
    state
        .signal()
        .map(|state| match state {
            ViewState::Hidden => None,
            ViewState::Visible => Some(html!("p", .text("Hello"))),
        })
)
```

Не использовать пустые строки или `display: none` как основной способ условного рендеринга, если элемент действительно должен добавляться и удаляться из DOM.

---

### 4.4. Не использовать `then_some` для дорогого DOM

Плохо:

```rust
visible.then_some(html!("div", .text("Hello")))
```

Почему плохо:

```rust
html!("div", .text("Hello"))
```

будет создан до вызова `then_some`, даже если `visible == false`.

Правильно:

```rust
visible.then(|| html!("div", .text("Hello")))
```

Это лениво создаст DOM только когда условие истинно.

---

### 4.5. Обработчики событий должны клонировать нужные дескрипторы состояния

В замыканиях событий нельзя захватывать короткие ссылки. Нужно клонировать дескрипторы состояния.

Пример:

```rust
.event({
    let counter = counter.clone();
    move |_: events::Click| {
        counter.set(counter.get() + 1);
    }
})
```

Если доступна и уместна макрос-форма клонирования из Dominator, можно использовать её, но ручное клонирование тоже нормально и часто понятнее.

---

### 4.6. Не делать побочные эффекты внутри `map`

Методы вроде `map` должны быть чистыми.

Плохо:

```rust
.map(|value| {
    fetch_data();
    log_to_console();
    write_to_local_storage();
    value + 1
})
```

Хорошо:

```rust
.map(|value| value + 1)
```

Побочные эффекты следует выполнять:

- в обработчиках событий;
- в отдельных функциях эффектов;
- в асинхронных задачах;
- вне view-слоя.

---

### 4.7. Не паниковать во view-слое

Избегать:

```rust
.unwrap()
.expect("...")
panic!()
```

в коде, который участвует в рендеринге.

Лучше использовать:

```rust
Option
Result
enum Loadable<T>
```

и отображать состояния:

- загрузка;
- ошибка;
- пустое состояние;
- данные.

Пример:

```rust
enum LoadState<T> {
    Idle,
    Loading,
    Loaded(T),
    Failed(String),
}
```

---

## 5. Архитектура состояния

### 5.1. Маленькие сигналы лучше одного огромного объекта, если это упрощает реактивность

Если приложение небольшое, допустимо использовать несколько отдельных `Mutable`:

```rust
let user_name = Mutable::new(String::new());
let is_logged_in = Mutable::new(false);
let unread_count = Mutable::new(0);
```

Если состояние логически связано, можно объединить его в структуру:

```rust
struct AppState {
    user_name: Mutable<String>,
    is_logged_in: Mutable<bool>,
    unread_count: Mutable<i32>,
}
```

Но не следует без необходимости засовывать всё приложение в один большой `Mutable<EntireAppState>`, если это приводит к чрезмерному перерендериванию или неудобным обновлениям.

---

### 5.2. Состояние должно быть нормализованным

Не хранить одно и то же значение в нескольких независимых источниках, если одно можно получить из другого.

Неправильно:

```rust
let items_count = Mutable::new(0);
let items = Mutable::new(Vec::new());
```

Если `items_count` всегда равен длине `items`, лучше вычислять:

```rust
items.signal().map(|items| items.len())
```

Исключение: если отдельное хранение действительно нужно для производительности или специфической логики.

---

### 5.3. Для сложных состояний использовать перечисления

Для состояний интерфейса лучше использовать `enum`, а не набор флагов, если состояния взаимоисключающие.

Не очень хорошо:

```rust
let is_loading = Mutable::new(false);
let is_error = Mutable::new(false);
let is_success = Mutable::new(false);
```

Лучше:

```rust
enum RequestState {
    Idle,
    Loading,
    Success,
    Error(String),
}
```

Это делает невозможным класс некорректных состояний:

```text
одновременно loading = true и error = true
```

---

## 6. Правила для компонентов

### 6.1. Компонент — функция, возвращающая `Dom`

В Dominator компонент обычно представляет собой функцию:

```rust
fn button_view(label: &str) -> Dom {
    html!("button",
        .text(label)
    )
}
```

Для реактивных компонентов функция может принимать сигналы или коллбэки.

---

### 6.2. Компоненты не должны знать лишнего

Компонент должен получать только то, что ему нужно.

Хорошо:

```rust
fn counter_view(count: impl Signal<Item = i32> + 'static) -> Dom
```

Плохо:

```rust
fn counter_view(app_state: AppState) -> Dom
```

если внутри используется только `count`.

---

### 6.3. Дочерние компоненты получают данные вниз, события отправляют наверх

Рекомендуемая модель:

```text
Родитель → дочернему компоненту: данные / сигналы
Дочерний компонент → родителю: события / коллбэки
```

Пример концептуально:

```rust
fn save_button(on_click: impl Fn() + 'static) -> Dom
```

Внутри кнопка не должна сама менять глобальное состояние, если можно передать обработчик из родителя.

---

## 7. Стиль обработки событий

### 7.1. Обработчик должен быть маленьким

Хорошо:

```rust
move |_: events::Click| {
    state.set(true);
}
```

Лучше выносить логику в функцию:

```rust
fn show_hello(state: &Mutable<HelloState>) {
    state.set(HelloState::Visible);
}
```

и использовать:

```rust
.event({
    let state = state.clone();
    move |_: events::Click| {
        show_hello(&state);
    }
})
```

---

### 7.2. Логика обновления состояния должна быть отделена от DOM

Плохо:

```rust
.event(move |_: events::Click| {
    // много бизнес-логики
    // много преобразований
    // много ветвлений
})
```

Хорошо:

```rust
.event({
    let state = state.clone();
    move |_: events::Click| {
        on_show_hello_clicked(&state);
    }
})
```

---

## 8. Асинхронность

### 8.1. Асинхронные операции не должны выполняться внутри рендера

Нельзя делать запросы в сеть внутри `map`, `child_signal`, `text_signal` и других view-комбинаторов.

Правильно:

```text
Клик → запуск задачи → состояние Loading → результат → состояние Loaded/Error
```

---

### 8.2. Использовать состояния загрузки и ошибки

Пример:

```rust
enum UserState {
    Idle,
    Loading,
    Loaded(User),
    Failed(String),
}
```

DOM должен отображать все варианты:

```rust
match state {
    UserState::Idle => None,
    UserState::Loading => Some(html!("p", .text("Загрузка..."))),
    UserState::Loaded(user) => Some(html!("p", .text(&user.name))),
    UserState::Failed(error) => Some(html!("p", .text(&error))),
}
```

---

## 9. Работа со списками

### 9.1. Для динамических списков использовать реактивные списки

Если список элементов меняется, предпочтительно использовать механизмы списочных сигналов, предоставляемые экосистемой:

```text
MutableVec / SignalVec
```

и соответствующие методы рендеринга списков в Dominator.

Цель:

- не пересоздавать весь список целиком при каждом маленьком изменении;
- обновлять элементы гранулярно;
- сохранять производительность.

---

### 9.2. Элемент списка должен быть функцией от элемента данных

Концептуально:

```rust
fn user_row(user: User) -> Dom {
    html!("div",
        .text(&user.name)
    )
}
```

Если элемент зависит от реактивных данных, он должен принимать сигналы или оборачивать состояние в компонент.

---

## 10. Производительность

### 10.1. Не пересоздавать крупные статические части интерфейса

Если часть интерфейса статична, она должна быть создана один раз.

Динамическими должны быть только нужные части:

```rust
.text_signal(...)
.child_signal(...)
.attribute_signal(...)
```

---

### 10.2. Избегать тяжёлых вычислений в `map`

Плохо:

```rust
.map(|items| expensive_sort(items))
```

Если вычисление дорогое, нужно:

- кэшировать результат;
- выносить его в отдельное состояние;
- выполнять по событию;
- использовать асинхронную обработку.

---

### 10.3. Не хранить DOM-узлы в состоянии

Нельзя хранить:

```rust
web_sys::Element
web_sys::HtmlElement
Dom
```

в глобальном состоянии без крайней необходимости.

DOM должен управляться сигналами.

---

## 11. Работа с формами

### 11.1. Использовать контролируемый подход

Для полей ввода рекомендуется:

```text
Значение поля → сигнал
Ввод пользователя → обновление сигнала
Отображение значения → из сигнала
```

Концептуально:

```rust
html!("input",
    .attribute("type", "text")
    .attribute_signal("value", value.signal())
    .event({
        let value = value.clone();
        move |event: events::Input| {
            // обновить value из события
        }
    })
)
```

---

### 11.2. Не читать значение из DOM напрямую

Плохо:

```text
взять input.value из DOM
использовать как источник правды
```

Хорошо:

```text
хранить значение в Mutable<String>
```

---

## 12. Стилизация

### 12.1. Предпочитать классы инлайн-стилям

Для постоянной стилизации использовать классы:

```rust
.class("button")
.class("button--primary")
```

Для динамических стилей можно использовать сигналы:

```rust
.class_signal(...)
.style_signal(...)
```

---

### 12.2. Динамические классы должны быть производными от состояния

Пример концептуально:

```rust
.class_signal(
    is_active
        .signal()
        .map(|active| if active { "active" } else { "" })
)
```

Не переключать классы вручную через DOM API.

---

## 13. Тестируемость

### 13.1. Бизнес-логика должна быть чистой

Функции вида:

```rust
fn next_state(current: State, event: Event) -> State
```

легче тестировать, чем логику, зашитую в обработчики событий.

---

### 13.2. Состояния должны быть проверяемыми

Для `enum` можно писать юнит-тесты:

```rust
assert_eq!(
    next_state(State::Idle, Action::Show),
    State::Visible
);
```

---

### 13.3. View-функции должны быть максимально чистыми

View-функция не должна:

- ходить в сеть;
- менять глобальные переменные;
- писать в localStorage;
- выполнять побочные эффекты.

---

## 14. Антипаттерны

### 14.1. Прямая манипуляция DOM

Неправильно:

```rust
document.get_element_by_id("output")
```

Правильно:

```rust
.child_signal(...)
.text_signal(...)
```

---

### 14.2. Дублирование состояния

Неправильно:

```rust
let is_visible = Mutable::new(false);
let text = Mutable::new("hidden");
```

если `text` всегда зависит от `is_visible`.

Правильно:

```rust
let is_visible = Mutable::new(false);

let text = is_visible.signal().map(|visible| {
    if visible {
        "visible"
    } else {
        "hidden"
    }
});
```

---

### 14.3. Побочные эффекты в производных сигналах

Неправильно:

```rust
.map(|value| {
    log(value);
    value
})
```

Правильно:

```rust
.map(|value| value)
```

Логирование вынести отдельно.

---

### 14.4. Состояние гонки в асинхронных эффектах

Если запускаются асинхронные операции, нужно учитывать:

- отмену предыдущего запроса;
- устаревшие ответы;
- повторные клики;
- состояние загрузки.

---

## 15. Рекомендуемая структура кода

Для небольших приложений:

```text
src/
  lib.rs
```

Для более крупных приложений:

```text
src/
  lib.rs
  app.rs
  state.rs
  events.rs
  views/
    mod.rs
    header.rs
    counter.rs
    hello.rs
```

Где:

- `state.rs` — типы состояния;
- `events.rs` — обработчики и действия;
- `views/` — компоненты и DOM-функции;
- `app.rs` — сборка приложения.

---

## 16. Минимальный эталонный пример

```rust
use dominator::{Dom, html, events};
use futures_signals::signal::{Mutable, SignalExt};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum HelloState {
    Hidden,
    Visible,
}

#[wasm_bindgen(start)]
pub fn start() {
    dominator::replace_body(app());
}

fn app() -> Dom {
    let state = Mutable::new(HelloState::Hidden);

    html!("div",
        .child(html!("button",
            .text("Показать Hello, world!")
            .event({
                let state = state.clone();
                move |_: events::Click| {
                    state.set(HelloState::Visible);
                }
            })
        ))
        .child_signal(
            state
                .signal()
                .map(|state| match state {
                    HelloState::Hidden => None,
                    HelloState::Visible => Some(html!("p", .text("Hello, world!"))),
                })
        )
    )
}
```

Этот пример соответствует правилам:

- состояние хранится в `Mutable`;
- событие клика меняет состояние;
- DOM реагирует на сигнал;
- условный рендеринг выполнен через `Option<Dom>`;
- используется `match`, что хорошо подходит для `enum`;
- нет прямой манипуляции DOM.

---

## 17. Проверочный чеклист перед генерацией или принятием кода

Перед тем как считать код готовым, проверить:

1. Состояние хранится в сигналах, а не в DOM.
2. DOM обновляется через сигнальные методы.
3. Обработчики событий только меняют состояние или вызывают функции обновления.
4. Нет ручных вызовов `document.querySelector`, `appendChild`, `innerHTML` без крайней необходимости.
5. Условный рендеринг использует `Option<Dom>`.
6. Для `bool` предпочтён `then`, для `enum` — `match`.
7. В `map` нет побочных эффектов.
8. Нет `unwrap`/`expect` в реактивном рендеринге.
9. Компоненты не знают больше, чем нужно.
10. Асинхронные состояния моделируются через `enum` или `Option`/`Result`.
11. События и бизнес-логика отделены от разметки.
12. Код компилируется в `wasm32-unknown-unknown`.
13. Используются только необходимые зависимости.
14. Нет дублирующего состояния.
15. Производные данные вычисляются через сигналы, если нет причины для кэширования.

---

## 18. Краткая версия правил

Если нужно очень коротко:

```text
1. Состояние — в сигналах.
2. События меняют состояние, не DOM.
3. DOM — декларативная функция от состояния.
4. Динамические значения — через *_signal.
5. Условный рендер — через Option<Dom>.
6. Для bool — then, для enum — match.
7. map должен быть чистым.
8. Побочные эффекты — вне рендера.
9. Компоненты — чистые функции.
10. Никакого ручного DOM без необходимости.
```

---



 отдельный документ, который можно передать другой модели как системную инструкцию или как внутренний гайдлайн для генерации кода.

---

## Дополнительные архитектурные границы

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

## 5. Events, async и ownership

- Event handlers тонкие: извлечь нужные данные и вызвать один named method.
- Не запускать unmanaged futures из view или event handler.
- У каждой future есть владелец и lifecycle/cancellation policy: element-scoped future, task slot/scope или screen-owned driver.
- Не держать mutable lock через await.
- Latest-wins отмена подходит для поиска/перезагрузки; ordered command channel — для команд, которые нельзя пропускать.
- Защищать non-idempotent submit от двойного запуска.
- prevent_default требует preventable event options.
- Не захватывать Rc владельца в task, хранящийся самим этим владельцем.

# II. Реактивные списки: паттерны и антипаттерны

# Паттерны и антипаттерны работы со списками в Rust Dominator (FRP)

## 1. Назначение документа

Этот документ описывает правила, паттерны и антипаттерны для работы со списками в одностраничных приложениях на Rust с использованием фреймворка **Dominator** в парадигме **FRP / Functional Reactive Programming**.

Списки — одна из самых важных и одновременно сложных частей реактивного интерфейса. Неправильная работа со списками может привести к:
- потере производительности;
- некорректному состоянию элементов;
- утечкам памяти;
- проблемам с идентичностью элементов.

---

## 2. Базовая модель списков в Dominator

В парадигме FRP список — это **реактивная коллекция**, а не статический `Vec<Dom>`.

### Правильная модель:

```text
MutableVec<T> → SignalVec<T> → children_signal_vec → DOM
```

Или развернуто:

```text
Данные изменяются (добавление, удаление, обновление)
    ↓
MutableVec обновляется
    ↓
SignalVec генерирует события изменений
    ↓
children_signal_vec реагирует на изменения
    ↓
Только изменённые DOM-элементы обновляются
```

### Неправильная модель:

```text
Vec<T> изменяется
    ↓
Весь список пересоздаётся
    ↓
Все DOM-элементы удаляются и создаются заново
```

---

## 3. Ключевые принципы

### 3.1. Использовать `MutableVec` для реактивных списков

Для динамических списков использовать `MutableVec` из `futures_signals`.

```rust
use futures_signals::signal_vec::{MutableVec, SignalVec};

let items = MutableVec::new(vec![1, 2, 3]);
```

`MutableVec` предоставляет методы:
- `push_cloned(item)` — добавить элемент;
- `remove(index)` — удалить элемент;
- `set_cloned(index, item)` — обновить элемент;
- `lock_mut()` — получить мутабельный доступ для массовых операций;
- `signal_vec()` — получить `SignalVec` для реактивного рендеринга.

---

### 3.2. Рендерить списки через `children_signal_vec`

Для отображения реактивных списков использовать метод `children_signal_vec`.

```rust
use futures_signals::signal_vec::SignalVecExt;

html!("ul",
    .children_signal_vec(items.signal_vec().map(|item| {
        html!("li", .text(&item.to_string()))
    }))
)
```

`children_signal_vec` автоматически:
- добавляет новые элементы;
- удаляет удалённые элементы;
- обновляет изменённые элементы;
- сохраняет порядок элементов.

Не использовать `child_signal` с `Vec<Dom>` для динамических списков.

---

### 3.3. Идентичность элементов важна

Для корректной работы со списками элементы должны иметь стабильную идентичность.

Плохо:

```rust
struct Item {
    name: String,
}
```

Хорошо:

```rust
struct Item {
    id: i32,
    name: String,
}
```

Идентификатор позволяет:
- корректно обновлять элементы при изменении порядка;
- сохранять состояние элементов (например, фокус ввода);
- избежать пересоздания DOM-элементов.

---

## 4. Паттерны

### 4.1. Простой список

**Задача:** отобразить список элементов.

```rust
use dominator::{Dom, html};
use futures_signals::signal_vec::{MutableVec, SignalVecExt};

fn simple_list() -> Dom {
    let items = MutableVec::new(vec!["Apple", "Banana", "Cherry"]);
    
    html!("ul",
        .children_signal_vec(items.signal_vec().map(|item| {
            html!("li", .text(item))
        }))
    )
}
```

---

### 4.2. Список с добавлением элементов

**Задача:** добавить элемент в список по клику на кнопку.

```rust
use dominator::{Dom, html, events};
use futures_signals::signal_vec::MutableVec;

fn add_item_list() -> Dom {
    let items = MutableVec::new(vec!["Item 1".to_string()]);
    let counter = Mutable::new(1);
    
    html!("div",
        .child(html!("button",
            .text("Add Item")
            .event({
                let items = items.clone();
                let counter = counter.clone();
                move |_: events::Click| {
                    let next_id = counter.get() + 1;
                    counter.set(next_id);
                    items.push_cloned(format!("Item {}", next_id));
                }
            })
        ))
        .child(html!("ul",
            .children_signal_vec(items.signal_vec().map(|item| {
                html!("li", .text(&item))
            }))
        ))
    )
}
```

---

### 4.3. Список с удалением элементов

**Задача:** удалить элемент из списка по клику на кнопку.

```rust
use dominator::{Dom, html, events};
use futures_signals::signal_vec::MutableVec;

fn remove_item_list() -> Dom {
    let items = MutableVec::new(vec![
        Item { id: 1, name: "Item 1".to_string() },
        Item { id: 2, name: "Item 2".to_string() },
        Item { id: 3, name: "Item 3".to_string() },
    ]);
    
    html!("ul",
        .children_signal_vec(items.signal_vec().map(clone!(items => move |item| {
            let item_id = item.id;
            let item_name = item.name.clone();
            
            html!("li",
                .text(&item_name)
                .child(html!("button",
                    .text("Delete")
                    .event({
                        let items = items.clone();
                        move |_: events::Click| {
                            on_delete_item(&items, item_id);
                        }
                    })
                ))
            )
        })))
    )
}

fn on_delete_item(items: &MutableVec<Item>, item_id: i32) {
    let mut lock = items.lock_mut();
    if let Some(index) = lock.iter().position(|item| item.id == item_id) {
        lock.remove(index);
    }
}
```

---

### 4.4. Список с обновлением элементов

**Задача:** обновить элемент в списке.

```rust
use dominator::{Dom, html, events};
use futures_signals::signal_vec::MutableVec;

fn update_item_list() -> Dom {
    let items = MutableVec::new(vec![
        Item { id: 1, name: "Item 1".to_string(), count: 0 },
        Item { id: 2, name: "Item 2".to_string(), count: 0 },
    ]);
    
    html!("ul",
        .children_signal_vec(items.signal_vec().map(clone!(items => move |item| {
            let item_id = item.id;
            let item_name = item.name.clone();
            let item_count = item.count;
            
            html!("li",
                .text(&format!("{} (count: {})", item_name, item_count))
                .child(html!("button",
                    .text("Increment")
                    .event({
                        let items = items.clone();
                        move |_: events::Click| {
                            on_increment_item(&items, item_id);
                        }
                    })
                ))
            )
        })))
    )
}

fn on_increment_item(items: &MutableVec<Item>, item_id: i32) {
    let mut lock = items.lock_mut();
    if let Some(item) = lock.iter_mut().find(|item| item.id == item_id) {
        item.count += 1;
    }
}
```

---

### 4.5. Список с фильтрацией

**Задача:** отфильтровать список по условию.

```rust
use dominator::{Dom, html};
use futures_signals::signal_vec::{MutableVec, SignalVecExt};
use futures_signals::signal::Mutable;

fn filtered_list() -> Dom {
    let items = MutableVec::new(vec![
        Item { id: 1, name: "Apple".to_string(), completed: false },
        Item { id: 2, name: "Banana".to_string(), completed: true },
        Item { id: 3, name: "Cherry".to_string(), completed: false },
    ]);
    
    let show_completed = Mutable::new(false);
    
    let filtered_items = items.signal_vec().filter_signal(show_completed.signal().map(|show| {
        move |item: &Item| {
            if show {
                item.completed
            } else {
                true
            }
        }
    }));
    
    html!("div",
        .child(html!("label",
            .child(html!("input",
                .attr("type", "checkbox")
                .event({
                    let show_completed = show_completed.clone();
                    move |e: events::Change| {
                        show_completed.set(e.checked());
                    }
                })
            ))
            .text("Show only completed")
        ))
        .child(html!("ul",
            .children_signal_vec(filtered_items.map(|item| {
                html!("li", .text(&item.name))
            }))
        ))
    )
}
```

---

### 4.6. Список с сортировкой

**Задача:** отсортировать список.

```rust
use dominator::{Dom, html};
use futures_signals::signal_vec::{MutableVec, SignalVecExt};
use futures_signals::signal::Mutable;

fn sorted_list() -> Dom {
    let items = MutableVec::new(vec![
        Item { id: 1, name: "Cherry".to_string() },
        Item { id: 2, name: "Apple".to_string() },
        Item { id: 3, name: "Banana".to_string() },
    ]);
    
    let sort_order = Mutable::new(SortOrder::Ascending);
    
    let sorted_items = items.signal_vec().sort_by(move |a, b| {
        match sort_order.get() {
            SortOrder::Ascending => a.name.cmp(&b.name),
            SortOrder::Descending => b.name.cmp(&a.name),
        }
    });
    
    html!("div",
        .child(html!("button",
            .text("Toggle Sort Order")
            .event({
                let sort_order = sort_order.clone();
                move |_: events::Click| {
                    let current = sort_order.get();
                    sort_order.set(match current {
                        SortOrder::Ascending => SortOrder::Descending,
                        SortOrder::Descending => SortOrder::Ascending,
                    });
                }
            })
        ))
        .child(html!("ul",
            .children_signal_vec(sorted_items.map(|item| {
                html!("li", .text(&item.name))
            }))
        ))
    )
}

#[derive(Clone, Copy, PartialEq)]
enum SortOrder {
    Ascending,
    Descending,
}
```

---

### 4.7. Список с пагинацией

**Задача:** отобразить только часть списка.

```rust
use dominator::{Dom, html};
use futures_signals::signal_vec::{MutableVec, SignalVecExt};
use futures_signals::signal::{Mutable, SignalExt};

fn paginated_list() -> Dom {
    let items = MutableVec::new((1..=100).collect::<Vec<i32>>());
    let current_page = Mutable::new(1);
    let items_per_page = 10;
    
    let paginated_items = items.signal_vec().filter_signal(current_page.signal().map(move |page| {
        let start = (page - 1) * items_per_page;
        let end = start + items_per_page;
        move |item: &i32| {
            let index = *item - 1;
            index >= start && index < end
        }
    }));
    
    html!("div",
        .child(html!("button",
            .text("Previous Page")
            .event({
                let current_page = current_page.clone();
                move |_: events::Click| {
                    let page = current_page.get();
                    if page > 1 {
                        current_page.set(page - 1);
                    }
                }
            })
        ))
        .child(html!("button",
            .text("Next Page")
            .event({
                let current_page = current_page.clone();
                move |_: events::Click| {
                    let page = current_page.get();
                    current_page.set(page + 1);
                }
            })
        ))
        .child(html!("ul",
            .children_signal_vec(paginated_items.map(|item| {
                html!("li", .text(&item.to_string()))
            }))
        ))
    )
}
```

---

### 4.8. Список с состоянием элементов

**Задача:** каждый элемент списка имеет собственное реактивное состояние.

```rust
use dominator::{Dom, html};
use futures_signals::signal_vec::{MutableVec, SignalVecExt};
use futures_signals::signal::Mutable;

struct TodoItem {
    id: i32,
    text: Mutable<String>,
    completed: Mutable<bool>,
}

fn todo_list() -> Dom {
    let items = MutableVec::new(vec![
        TodoItem {
            id: 1,
            text: Mutable::new("Learn Dominator".to_string()),
            completed: Mutable::new(false),
        },
        TodoItem {
            id: 2,
            text: Mutable::new("Build an app".to_string()),
            completed: Mutable::new(false),
        },
    ]);
    
    html!("ul",
        .children_signal_vec(items.signal_vec().map(|item| {
            todo_item_view(&item)
        }))
    )
}

fn todo_item_view(item: &TodoItem) -> Dom {
    let text_signal = item.text.signal_cloned();
    let completed_signal = item.completed.signal();
    
    html!("li",
        .class_signal(completed_signal.map(|completed| {
            if completed { "completed" } else { "" }
        }))
        .child(html!("input",
            .attr("type", "checkbox")
            .event({
                let completed = item.completed.clone();
                move |e: events::Change| {
                    completed.set(e.checked());
                }
            })
        ))
        .child(html!("span",
            .text_signal(text_signal)
        ))
    )
}
```

---

### 4.9. Список с асинхронной загрузкой

**Задача:** загрузить список данных асинхронно.

```rust
use dominator::{Dom, html};
use futures_signals::signal_vec::MutableVec;
use futures_signals::signal::Mutable;
use wasm_bindgen_futures::spawn_local;

fn async_list() -> Dom {
    let items = MutableVec::new(vec![]);
    let loading = Mutable::new(true);
    let error = Mutable::new(None::<String>);
    
    // Загрузка данных при инициализации
    {
        let items = items.clone();
        let loading = loading.clone();
        let error = error.clone();
        
        spawn_local(async move {
            match fetch_items().await {
                Ok(fetched_items) => {
                    let mut lock = items.lock_mut();
                    lock.extend(fetched_items);
                    loading.set(false);
                }
                Err(e) => {
                    error.set(Some(e));
                    loading.set(false);
                }
            }
        });
    }
    
    html!("div",
        .child_signal(loading.signal().map(|loading| {
            if loading {
                Some(html!("p", .text("Loading...")))
            } else {
                None
            }
        }))
        .child_signal(error.signal().map(|error| {
            error.map(|e| html!("p", .class("error").text(&e)))
        }))
        .child(html!("ul",
            .children_signal_vec(items.signal_vec().map(|item| {
                html!("li", .text(&item.name))
            }))
        ))
    )
}

async fn fetch_items() -> Result<Vec<Item>, String> {
    // Реализация загрузки
    Ok(vec![])
}
```

---

### 4.10. Список с группировкой

**Задача:** сгруппировать элементы по категории.

```rust
use dominator::{Dom, html};
use futures_signals::signal_vec::{MutableVec, SignalVecExt};
use futures_signals::signal::SignalExt;
use std::collections::HashMap;

struct Task {
    id: i32,
    title: String,
    category: String,
}

fn grouped_list() -> Dom {
    let tasks = MutableVec::new(vec![
        Task { id: 1, title: "Task 1".to_string(), category: "Work".to_string() },
        Task { id: 2, title: "Task 2".to_string(), category: "Personal".to_string() },
        Task { id: 3, title: "Task 3".to_string(), category: "Work".to_string() },
    ]);
    
    let grouped_tasks = tasks.signal_vec().map_signal(|task| {
        // Здесь можно преобразовать каждый элемент
        task
    });
    
    // Для группировки нужно использовать signal() вместо signal_vec()
    let groups = tasks.signal_cloned().map(|tasks| {
        let mut groups: HashMap<String, Vec<Task>> = HashMap::new();
        for task in tasks {
            groups.entry(task.category.clone()).or_default().push(task);
        }
        groups
    });
    
    html!("div",
        .child_signal(groups.map(|groups| {
            let mut sorted_groups: Vec<_> = groups.into_iter().collect();
            sorted_groups.sort_by(|a, b| a.0.cmp(&b.0));
            
            Some(html!("div",
                .children(sorted_groups.into_iter().map(|(category, tasks)| {
                    html!("div",
                        .child(html!("h2", .text(&category)))
                        .child(html!("ul",
                            .children(tasks.into_iter().map(|task| {
                                html!("li", .text(&task.title))
                            }))
                        ))
                    )
                }))
            ))
        }))
    )
}
```

---

## 5. Антипаттерны

### 5.1. Пересоздание всего списка при каждом изменении

**Проблема:** каждый раз при изменении данных весь список пересоздаётся.

Неправильно:

```rust
let items = Mutable::new(vec!["Item 1", "Item 2", "Item 3"]);

html!("ul",
    .child_signal(items.signal().map(|items| {
        Some(html!("ul",
            .children(items.iter().map(|item| {
                html!("li", .text(item))
            }))
        ))
    }))
)
```

**Почему плохо:**
- при каждом изменении `items` создаётся новый `<ul>`;
- все дочерние элементы удаляются и создаются заново;
- теряется состояние элементов (фокус, скролл);
- низкая производительность.

Правильно:

```rust
let items = MutableVec::new(vec!["Item 1", "Item 2", "Item 3"]);

html!("ul",
    .children_signal_vec(items.signal_vec().map(|item| {
        html!("li", .text(item))
    }))
)
```

**Почему хорошо:**
- `children_signal_vec` обновляет только изменённые элементы;
- существующие DOM-элементы сохраняются;
- высокая производительность.

---

### 5.2. Использование индекса как идентификатора

**Проблема:** использование индекса массива как идентификатора элемента.

Неправильно:

```rust
let items = MutableVec::new(vec!["Item 1", "Item 2", "Item 3"]);

html!("ul",
    .children_signal_vec(items.signal_vec().enumerate().map(|(index, item)| {
        html!("li",
            .attr("data-id", &index.to_string())
            .text(item)
        )
    }))
)
```

**Почему плохо:**
- при удалении элемента из середины списка индексы всех последующих элементов меняются;
- это приводит к некорректному обновлению DOM;
- состояние элементов может "переехать" на другие позиции.

Правильно:

```rust
struct Item {
    id: i32,
    name: String,
}

let items = MutableVec::new(vec![
    Item { id: 1, name: "Item 1".to_string() },
    Item { id: 2, name: "Item 2".to_string() },
    Item { id: 3, name: "Item 3".to_string() },
]);

html!("ul",
    .children_signal_vec(items.signal_vec().map(|item| {
        html!("li",
            .attr("data-id", &item.id.to_string())
            .text(&item.name)
        )
    }))
)
```

**Почему хорошо:**
- идентификатор стабилен и не зависит от позиции;
- элементы корректно обновляются при изменении порядка;
- состояние элементов сохраняется.

---

### 5.3. Хранение состояния элемента вне элемента

**Проблема:** состояние элемента хранится в отдельном списке или мапе.

Неправильно:

```rust
let items = MutableVec::new(vec!["Item 1", "Item 2"]);
let selected_items = MutableVec::new(vec![]);

// В обработчике:
fn on_item_click(item: &str, selected: &MutableVec<String>) {
    let mut lock = selected.lock_mut();
    if let Some(index) = lock.iter().position(|s| s == item) {
        lock.remove(index);
    } else {
        lock.push_cloned(item.to_string());
    }
}
```

**Почему плохо:**
- состояние разрознено;
- сложно синхронизировать;
- легко получить неконсистентное состояние.

Правильно:

```rust
struct Item {
    id: i32,
    name: String,
    selected: Mutable<bool>,
}

let items = MutableVec::new(vec![
    Item { id: 1, name: "Item 1".to_string(), selected: Mutable::new(false) },
    Item { id: 2, name: "Item 2".to_string(), selected: Mutable::new(false) },
]);

fn on_item_click(item: &Item) {
    item.selected.set(!item.selected.get());
}
```

**Почему хорошо:**
- состояние инкапсулировано в элементе;
- легко синхронизировать;
- невозможно получить неконсистентное состояние.

---

### 5.4. Мутация элементов через `Mutable<Vec<T>>`

**Проблема:** использование `Mutable<Vec<T>>` вместо `MutableVec<T>`.

Неправильно:

```rust
let items = Mutable::new(vec![
    Item { id: 1, name: "Item 1".to_string() },
]);

// Обновление элемента:
let mut lock = items.lock_mut();
if let Some(item) = lock.iter_mut().find(|i| i.id == 1) {
    item.name = "Updated".to_string();
}
```

**Почему плохо:**
- `Mutable<Vec<T>>` не предоставляет гранулярных обновлений;
- при любом изменении весь список считается изменившимся;
- невозможно эффективно отследить, какой элемент изменился.

Правильно:

```rust
let items = MutableVec::new(vec![
    Item { id: 1, name: "Item 1".to_string() },
]);

// Обновление элемента:
let mut lock = items.lock_mut();
if let Some(item) = lock.iter_mut().find(|i| i.id == 1) {
    item.name = "Updated".to_string();
}
```

**Почему хорошо:**
- `MutableVec` отслеживает изменения на уровне элементов;
- `children_signal_vec` обновляет только изменённые элементы;
- высокая производительность.

---

### 5.5. Создание компонентов внутри `map` с побочными эффектами

**Проблема:** создание компонентов с побочными эффектами внутри `map`.

Неправильно:

```rust
html!("ul",
    .children_signal_vec(items.signal_vec().map(|item| {
        // Побочный эффект внутри map!
        log_to_console(&format!("Rendering item {}", item.id));
        
        html!("li", .text(&item.name))
    }))
)
```

**Почему плохо:**
- побочные эффекты в `map` нарушают чистоту функции;
- могут вызываться многократно;
- сложно тестировать.

Правильно:

```rust
html!("ul",
    .children_signal_vec(items.signal_vec().map(|item| {
        item_view(&item)
    }))
)

fn item_view(item: &Item) -> Dom {
    // Чистая функция без побочных эффектов
    html!("li", .text(&item.name))
}
```

---

### 5.6. Использование `child_signal` для списков

**Проблема:** использование `child_signal` с `Vec<Dom>` для динамических списков.

Неправильно:

```rust
let items = MutableVec::new(vec!["Item 1", "Item 2"]);

html!("div",
    .child_signal(items.signal_cloned().map(|items| {
        Some(html!("ul",
            .children(items.iter().map(|item| {
                html!("li", .text(item))
            }))
        ))
    }))
)
```

**Почему плохо:**
- при любом изменении `items` создаётся новый `<ul>`;
- все элементы пересоздаются;
- теряется состояние и производительность.

Правильно:

```rust
html!("ul",
    .children_signal_vec(items.signal_vec().map(|item| {
        html!("li", .text(item))
    }))
)
```

---

### 5.7. Игнорирование идентичности при сортировке

**Проблема:** при сортировке элементы теряют идентичность.

Неправильно:

```rust
let sorted_items = items.signal_vec().sort_by(|a, b| a.name.cmp(&b.name));

html!("ul",
    .children_signal_vec(sorted_items.map(|item| {
        html!("li", .text(&item.name))
    }))
)
```

**Почему может быть плохо:**
- если элементы не имеют стабильного `id`, сортировка может привести к некорректному обновлению.

Правильно:

```rust
struct Item {
    id: i32,
    name: String,
}

let sorted_items = items.signal_vec().sort_by(|a, b| a.name.cmp(&b.name));

html!("ul",
    .children_signal_vec(sorted_items.map(|item| {
        html!("li",
            .attr("data-id", &item.id.to_string())
            .text(&item.name)
        )
    }))
)
```

---

### 5.8. Использование `unwrap()` при работе с индексами

**Проблема:** использование `unwrap()` при доступе к элементам по индексу.

Неправильно:

```rust
fn on_delete_item(items: &MutableVec<Item>, index: usize) {
    items.lock_mut().remove(index); // Может паниковать, если индекс неверный
}
```

Правильно:

```rust
fn on_delete_item(items: &MutableVec<Item>, item_id: i32) {
    let mut lock = items.lock_mut();
    if let Some(index) = lock.iter().position(|item| item.id == item_id) {
        lock.remove(index);
    }
}
```

---

### 5.9. Смешивание реактивных и нереактивных данных

**Проблема:** часть данных в элементе реактивная, часть нет.

Неправильно:

```rust
struct Item {
    id: i32,
    name: String, // Нереактивное поле
    count: Mutable<i32>, // Реактивное поле
}

fn item_view(item: &Item) -> Dom {
    html!("li",
        .text(&item.name) // Не обновится при изменении
        .child(html!("span",
            .text_signal(item.count.signal().map(|c| c.to_string()))
        ))
    )
}
```

**Почему плохо:**
- неконсистентность: часть данных реактивная, часть нет;
- сложно понять, что обновится, а что нет.

Правильно:

```rust
struct Item {
    id: i32,
    name: Mutable<String>,
    count: Mutable<i32>,
}

fn item_view(item: &Item) -> Dom {
    html!("li",
        .text_signal(item.name.signal_cloned())
        .child(html!("span",
            .text_signal(item.count.signal().map(|c| c.to_string()))
        ))
    )
}
```

Или, если `name` не меняется:

```rust
struct Item {
    id: i32,
    name: String, // Не меняется, можно оставить нереактивным
    count: Mutable<i32>,
}
```

Но тогда нужно явно задокументировать, что `name` не изменяется.

---

### 5.10. Утечки памяти через замыкания

**Проблема:** замыкания захватывают ссылки на родительские объекты, создавая циклы.

Неправильно:

```rust
html!("ul",
    .children_signal_vec(items.signal_vec().map({
        let items = items.clone();
        move |item| {
            let items = items.clone();
            html!("li",
                .child(html!("button",
                    .event(move |_: events::Click| {
                        // items захватывается, но не используется
                        // Может создать цикл ссылок
                    })
                ))
            )
        }
    }))
)
```

Правильно:

```rust
html!("ul",
    .children_signal_vec(items.signal_vec().map(clone!(items => move |item| {
        let item_id = item.id;
        html!("li",
            .child(html!("button",
                .event({
                    let items = items.clone();
                    move |_: events::Click| {
                        on_delete_item(&items, item_id);
                    }
                })
            ))
        )
    })))
)
```

---

## 6. Проверочный чеклист

Перед тем как считать работу со списками готовой, проверить:

1. Используется `MutableVec` для динамических списков.
2. Рендеринг выполняется через `children_signal_vec`.
3. Элементы имеют стабильный идентификатор.
4. Нет пересоздания всего списка при изменении одного элемента.
5. Состояние элемента инкапсулировано в самом элементе.
6. Нет побочных эффектов в `map`.
7. Нет `unwrap()` при работе с индексами.
8. Все реактивные поля используют `Mutable`.
9. Нет утечек памяти через замыкания.
10. Используется `dedupe()` для избежания лишних обновлений.
11. Фильтрация и сортировка выполняются через `SignalVecExt`.
12. Асинхронная загрузка обрабатывает состояния загрузки и ошибки.

---

## 7. Краткая версия правил

```text
1. Использовать MutableVec, не Mutable<Vec<T>>.
2. Рендерить через children_signal_vec, не child_signal.
3. Элементы должны иметь стабильный id.
4. Состояние элемента — внутри элемента.
5. Нет побочных эффектов в map.
6. Нет пересоздания всего списка.
7. Фильтрация/сортировка — через SignalVecExt.
8. Асинхронная загрузка — с состояниями.
9. Нет unwrap() при работе с индексами.
10. Тестировать граничные случаи.
```

---

# III. Роутинг

## Routing

- URL — единственный источник истины для текущего route.
- Route::parse / from_href / to_url — pure; round-trip tests обязательны.
- Один общий route signal; screen выводится из route + auth state.
- Access guards — pure decisions; redirect выполняется owned driver.
- Навигация через dominator::routing::go_to_url / replace_url; не обращаться напрямую к window.location/history.
- Ссылки сохраняют реальный href и поведение ctrl/cmd/shift/alt/middle click.
- Shell остаётся смонтированным, меняется только область страницы.

### URL — единственный источник маршрута

Текущий маршрут выводится из URL через Dominator routing; не создавай второе состояние маршрута в Mutable<Route> и не синхронизируй его вручную с popstate.

### Чистый разбор и сериализация маршрутов

parse, from_href и to_path/to_url должны быть чистыми функциями. Они не читают глобальный browser state и не выполняют навигацию. Обязательно проверяй round-trip: сериализованный маршрут должен разбираться обратно в тот же route.

### Навигация и ссылки

Используй API dominator::routing для переходов (go_to_url / replace_url, если они доступны в закреплённой версии). Не изменяй window.location или history напрямую. Ссылки должны сохранять корректный href и стандартное поведение браузера для Ctrl/Cmd/Shift/Alt и средней кнопки мыши; не перехватывай модифицированные клики.

### Route signal и жизненный цикл shell

Создай один общий route signal, производный от routing::url(). Экран и его состояние выводятся из route и необходимых фактов приложения. По возможности оставляй общий shell смонтированным и меняй только область страницы.

### Тестирование маршрутов

Покрывай каждый вариант Route тестами parse/from_href и to_path/to_url, включая неизвестные маршруты, query/fragment и специальные символы в параметрах. match по enum должен быть исчерпывающим — не скрывай новые маршруты через _ =>.
