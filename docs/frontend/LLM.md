# LLM.md — инструкция для LLM-агентов: frontend hAusWeis (Dominator + FRP)

Читать **до** любой правки в `apps/hausweis-spa`. Это рабочая выжимка, а не замена нормативных документов.

**Расширенное руководство:** после этой инструкции прочитай [`LLM_LONGREAD.md`](LLM_LONGREAD.md). Longread систематизирует продуктовый и архитектурный контекст, FRP, ownership, async, routing, API boundary и Definition of Done; он дополняет, но не заменяет правила и проверенные примеры этого файла.

Источники, по убыванию приоритета:

1. `docs/frontend/spa-foundation.md`, §4 «Обязательные правила FRP»;
2. `docs/frontend-dominator-frp.md` — архитектурные ограничения всего frontend;
3. этот файл — как применять правила на практике и какие ошибки повторяются.

Если правило мешает решению, **остановись и спроси владельца**. Не обходи правило, не добавляй `#[allow]` без согласованной причины и не подгоняй формулировки под код.

## 1. Порядок работы

1. `git fetch`. База — актуальный `origin/main`, не локальная копия.
2. Прочитать модули, которые затрагиваешь, целиком, а не только место правки.
3. До кода выписать по строке на каждое: **факты**, **производные**, **решения** (чистые функции), **эффекты** (и их владельцы), **маршруты**. Если значение выводится из другого, оно не факт.
4. Порядок реализации: чистая логика и тесты на неё → состояние (именованные методы) → сигналы → view → эффекты.
5. Архитектурную развилку (новый факт, слой, зависимость) вынести владельцу **до** реализации.
6. Один логический шаг — один коммит. Сдавать серией `git format-patch`.
7. Не добавлять зависимости и не менять `Cargo.lock` без согласования. Не создавать файлы ради файлов.

## 2. Поток данных

~~~text
события / сеть
   → тонкий обработчик или эффект с владельцем
   → факты (Mutable, MutableVec)
   → чистые производные (сигналы)
   → DOM через *_signal
~~~

Обратной записи из производных и view в факты нет.

## 3. Правила

К каждому правилу дан пример кода (✅) и типичное нарушение (❌).

- ✅-примеры скомпилированы против закреплённых версий `dominator` 0.5.38 и `futures-signals` 0.3.34; примеры с тестами прогнаны нативно, view-примеры проверены `cargo check --target wasm32-unknown-unknown`.
- Если первая строка блока — комментарий с путём (`// src/usecase.rs`), это дословная выдержка из кода проекта. Остальные блоки — самодостаточные минимальные примеры на типах проекта.
- ❌ приведены схематично: они показывают форму ошибки, а не готовый код.

Общие импорты примеров (логика и модели, компилируются и нативно):

~~~rust
use std::{cell::RefCell, rc::Rc};

use futures_signals::{
    map_ref,
    signal::{Mutable, Signal, SignalExt},
};
use hausweis_spa::{
    api::{Api, ApiError},
    domain::{NewOrganization, Organization, OrganizationId, filter_organizations},
    frp::{Task, spawn, spawn_detached, timeout},
    usecase::{CreatePhase, ListView, Load, REQUEST_TIMEOUT_MS, select_list_view},
};
~~~

Дополнительные импорты view-примеров (только `wasm32`):

~~~rust
use std::sync::LazyLock;

use dominator::{Dom, EventOptions, class, events, html, routing, with_node};
use hausweis_spa::{
    domain::OrganizationKind, page_meta::document_title, route::Route,
};
use web_sys::HtmlInputElement;
~~~

### Факты

**F1.** `Mutable` хранит только независимое состояние. Вычислимое — сигнал. Маршрут выводится из URL, `is_submitting` — из `phase`.

~~~rust
/// Факты: `query` и `active_only` независимы. Видимые строки — производное.
pub struct Filters {
    pub query: Mutable<String>,
    pub active_only: Mutable<bool>,
}

impl Filters {
    pub fn visible_signal(
        &self,
        all: Rc<Vec<Organization>>,
    ) -> impl Signal<Item = Vec<Organization>> + use<> {
        map_ref! {
            let query = self.query.signal_cloned(),
            let active_only = self.active_only.signal() =>
            filter_organizations(&all, query, *active_only)
        }
    }
}
~~~

Из кода проекта: «идёт ли отправка» не хранится вторым флагом рядом с `phase`, а выводится из него.

~~~rust
// src/usecase.rs
pub fn is_submitting_signal(&self) -> impl Signal<Item = bool> + use<> {
    self.phase
        .signal_ref(|phase| matches!(phase, CreatePhase::Submitting))
        .dedupe()
}
~~~

❌ Поле `visible: Mutable<Vec<Organization>>` рядом с `query` и `active_only`, которое вручную обновляется при каждом изменении: появляются два источника правды, и рано или поздно они разойдутся.

**F2.** У факта один владелец. Модель отдаёт наружу сигналы; записываемыми остаются только входы пользователя (поля формы, фильтры). Результаты эффектов (`load`, `phase`) приватны.

~~~rust
pub struct OrganizationCard {
    /// Вход: его пишет view.
    pub note: Mutable<String>,
    /// Результат эффекта: приватный, пишет только эффект модели.
    load: Mutable<Load<Organization>>,
}

impl OrganizationCard {
    /// Наружу — только сигнал: записать `Ready` в обход эффекта view не сможет.
    pub fn load_signal(&self) -> impl Signal<Item = Load<Organization>> + use<> {
        self.load.signal_cloned()
    }
}
~~~

❌ `pub load: Mutable<Load<Organization>>`: view получает право записать `Ready(..)` мимо эффекта, и перестаёт работать гарантия «значение пришло от последнего запроса».

**F3.** Взаимоисключающие состояния — `enum` (`Load`, `CreatePhase`, `ListView`), не набор `bool`/`Option`.

~~~rust
// src/usecase.rs
#[derive(Clone, Debug, PartialEq)]
pub enum Load<T> {
    Loading,
    Ready(T),
    Failed(ApiError),
}
~~~

~~~rust
fn banner(load: &Load<Organization>) -> Option<&'static str> {
    match load {
        Load::Loading => Some("Загружаем…"),
        Load::Failed(error) => Some(error.user_message()),
        // Новый вариант enum даст ошибку компиляции здесь, а не тихий баг.
        Load::Ready(_) => None,
    }
}
~~~

❌ `is_loading: bool` + `error: Option<ApiError>` + `data: Option<Vec<_>>`: восемь комбинаций, из них осмысленны три. Остальные придётся запрещать вручную в каждом месте использования.

**F4.** Разные по смыслу идентификаторы — разные newtypes (`OrganizationId`).

~~~rust
// src/domain.rs
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrganizationId(String);

impl OrganizationId {
    pub fn parse(raw: &str) -> Option<Self> {
        let is_unreserved =
            |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~');
        (!raw.is_empty() && raw.chars().all(is_unreserved)).then(|| Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
~~~

~~~rust
/// Другой по смыслу идентификатор — другой тип.
pub struct ContractorId(String);

fn open_organization(id: &OrganizationId) -> String {
    format!("/organizations/{}", id.as_str())
}

fn demo(organization: OrganizationId, contractor: ContractorId) {
    open_organization(&organization);
    // open_organization(&contractor); // ошибка компиляции, а не 404 в рантайме
}
~~~

❌ `fn open_organization(id: &str)`: компилятор примет любую строку, включая идентификатор другой сущности или значение с недопустимыми для URL символами.

**F5.** Состояние меняется именованными методами модели (`submit`, `reload`, `reset`).

~~~rust
// src/usecase.rs
/// "Create another" after a success.
pub fn reset(&self) {
    self.name.set_neq(String::new());
    self.kind.set_neq(None);
    self.registration.set_neq(String::new());
    self.attempted.set_neq(false);
    self.phase.set(CreatePhase::Editing);
}
~~~

View вызывает метод одним действием: `.event(move |_: events::Click| model.reset())`.

❌ В обработчике подряд пять `set_neq` по разным фактам: порядок и полнота шагов размазаны по view, а юнит-тестом их не проверить.

### Производные

**D1.** Замыкания в комбинаторах чистые: нет `set`, `lock_mut`, ввода-вывода, spawn, скрытого `get()` для меняющихся значений.

~~~rust
// src/usecase.rs
pub fn errors_signal(&self) -> impl Signal<Item = FormErrors> + use<> {
    map_ref! {
        let attempted = self.attempted.signal(),
        let name = self.name.signal_cloned(),
        let kind = self.kind.signal(),
        let registration = self.registration.signal_cloned() =>
        if *attempted {
            validate(name, *kind, registration).err().unwrap_or_default()
        } else {
            FormErrors::default()
        }
    }
}
~~~

❌ `.map(move |query| { history.set(query.clone()); query })`: сигнал вызывает замыкание в произвольный момент и произвольное число раз, поэтому побочное действие внутри даёт невоспроизводимое поведение. Побочные действия живут в эффекте с владельцем (см. X1).

**D2.** Решение «что показать» — чистая функция над обычными значениями (`select_list_view`, `nav::decide`), а сигнал лишь тонкая обёртка вокруг неё.

~~~rust
// src/usecase.rs
pub fn view_signal(&self) -> impl Signal<Item = ListView> + use<> {
    map_ref! {
        let load = self.load.signal_cloned(),
        let query = self.query.signal_cloned(),
        let active_only = self.active_only.signal() =>
        select_list_view(load, query, *active_only)
    }
}
~~~

Решение проверяется обычным юнит-тестом, без сигналов и DOM:

~~~rust
#[test]
fn loading_and_empty_are_decided_by_the_function() {
    assert_eq!(select_list_view(&Load::Loading, "", false), ListView::Loading);

    let empty = Load::Ready(Rc::new(Vec::new()));
    assert_eq!(select_list_view(&empty, "q", true), ListView::Empty);
}
~~~

❌ Ветвление `if rows.is_empty() && !query.is_empty() { .. }` в замыкании сигнала или в view: проверить его можно только через DOM.

**D3.** Время, id и случайность приходят аргументами.

~~~rust
/// Чистая функция: «сейчас» приходит аргументом, а не читается из системных часов.
pub fn is_new(created_at: i64, now: i64) -> bool {
    now - created_at < 86_400
}

#[test]
fn is_new_is_deterministic() {
    assert!(is_new(1_000, 1_000 + 3_600));
    assert!(!is_new(1_000, 1_000 + 2 * 86_400));
}
~~~

В коде проекта так же устроена `format_date(created_at)`: метка времени передаётся аргументом (`src/domain.rs`).

❌ `SystemTime::now()` внутри функции: на `wasm32-unknown-unknown` системные часы не реализованы и вызов паникует, а на native тест становится недетерминированным. «Сейчас» читается на границе (`platform.rs`) и передаётся вниз.

**D4.** `dedupe`/`dedupe_cloned` перед `child_signal` и перед всем, что вызывает побочное действие.

~~~rust
fn registration_field(
    kind: Mutable<Option<OrganizationKind>>,
    registration: Mutable<String>,
) -> Dom {
    html!("div", {
        // Без `dedupe` поле пересоздавалось бы при каждой смене типа (компания ↔ ИП),
        // а вместе с ним терялись бы фокус и введённый текст.
        .child_signal(kind.signal().map(|kind| kind.is_some()).dedupe().map(
            move |visible| {
                visible.then(|| html!("input", {
                    .prop_signal("value", registration.signal_cloned())
                }))
            },
        ))
    })
}
~~~

Так же устроен маршрут: `current_route()` заканчивается на `.dedupe_cloned()` (см. R1), поэтому переход на ту же страницу не перерисовывает экран и не повторяет эффекты, привязанные к маршруту.

❌ `.child_signal(kind.signal().map(|kind| kind.is_some()).map(..))` без `dedupe`: каждое изменение типа пересоздаёт поддерево, хотя видимость поля не изменилась.

**D5.** Один предикат управляет и доступностью элемента, и проверкой команды.

~~~rust
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Editing,
    Submitting,
    Created,
    Failed,
}

impl Phase {
    /// Единственный предикат «отправка сейчас допустима».
    fn accepts_submit(&self) -> bool {
        matches!(self, Phase::Editing | Phase::Failed)
    }
}

struct Form {
    phase: Mutable<Phase>,
}

impl Form {
    /// Для кнопки: `disabled = !can_submit`.
    pub fn can_submit_signal(&self) -> impl Signal<Item = bool> + use<> {
        self.phase.signal_ref(Phase::accepts_submit).dedupe()
    }

    /// Команда проверяет тот же предикат, поэтому обойти disabled нельзя.
    pub fn submit(&self) {
        if !self.phase.lock_ref().accepts_submit() {
            return;
        }
        self.phase.set(Phase::Submitting);
    }
}
~~~

❌ Кнопка `disabled` по одному условию, а `submit()` проверяет другое (или ничего). `submit()` вызывает не только кнопка: повтор из alert после ошибки и любой программный вызов обходят `disabled`, поэтому защита обязана жить в самой команде.

### View

**V1.** View строит `Dom` и привязывает сигналы. Нет бизнес-ветвления, I/O, запросов к DOM, ручного redraw.

~~~rust
fn list_page(view: impl Signal<Item = ListView> + 'static) -> Dom {
    html!("div", {
        .child_signal(view.map(|view| Some(render_list_view(view))))
    })
}

/// View лишь сопоставляет готовое решение `ListView` с разметкой.
fn render_list_view(view: ListView) -> Dom {
    match view {
        ListView::Loading => html!("p", { .text("Загружаем организации…") }),
        ListView::Failed(error) => html!("p", { .text(error.user_message()) }),
        ListView::Empty => html!("p", { .text("Организаций пока нет") }),
        ListView::NoMatches => html!("p", { .text("Ничего не найдено") }),
        ListView::Rows(rows) => html!("ul", {
            .children(rows.iter().map(|org| html!("li", { .text(&org.display_name) })))
        }),
    }
}
~~~

`match` по готовому `enum` без ветки `_` — это сопоставление решения с разметкой, а не бизнес-логика: новый вариант `ListView` не даст скомпилироваться, пока для него нет разметки.

❌ `if rows.len() > 1 && !query.is_empty() && !loading { .. }` в разметке: ветвление над сырыми фактами должно быть чистой функцией (D2).

**V2.** Меняющееся поддерево — `child_signal`/`children_signal_vec`. `value`/`checked`/`disabled` — свойства (`prop_signal`), а не атрибуты.

~~~rust
fn active_only_checkbox(checked: Mutable<bool>) -> Dom {
    html!("input" => HtmlInputElement, {
        .attr("type", "checkbox")
        // Живое состояние — свойство (`prop`): атрибут `checked` задаёт только
        // начальное значение и после правки пользователем перестаёт на что-либо влиять.
        .prop_signal("checked", checked.signal())
        .with_node!(element => {
            .event(move |_: events::Change| checked.set_neq(element.checked()))
        })
    })
}
~~~

`child_signal` показан в V1; для коллекций — `children_signal_vec`:

~~~rust
// src/app.rs
fn notices_region(notices: Rc<Notices>) -> Dom {
    html!("div", {
        .class("notices")
        .attr("role", "region")
        .attr("aria-label", "Уведомления")
        .children_signal_vec(notices.signal_vec().map({
            let notices = notices.clone();
            move |notice| render_notice(&notices, notice)
        }))
    })
}
~~~

❌ `.attr_signal("value", ..)` / `.attr("checked", ..)` для живого состояния: атрибут отражает лишь начальное значение, после ввода или сброса поле и сигнал расходятся.

**V3.** Ссылки — только `ui::route_link`. Не `window.location`/`history` и не ручной `<a>`.

~~~rust
// src/pages.rs
route_link(Route::Organization(org.id.clone()), |dom| {
    dom.text(&org.display_name)
}),
~~~

`route_link` принимает `Route`, а не строку: путь строится через `Route::to_path`, клик решает чистая `nav::decide` (Ctrl/Cmd/Shift/Alt-клик остаётся браузеру, клик по текущей странице не добавляет запись в историю).

❌ `link!("/organizations/42", { .. })` или `html!("a", { .attr("href", &format!(..)) })`: макрос `link!` безусловно вызывает `prevent_default`, ломает «открыть в новой вкладке» и пишет в историю даже при клике на текущую страницу; путь-строка расходится с `Route::to_path`. `window().location().set_href(..)` делает полную перезагрузку.

**V4.** CSS-классы создаются один раз, не на каждый render.

~~~rust
/// `static` + `LazyLock`: правило CSS создаётся один раз, а не на каждый render.
static PANEL: LazyLock<String> = LazyLock::new(|| {
    class! {
        .style("padding", "16px")
        .style("border", "1px solid #d6ddd6")
    }
});

fn panel(body: Dom) -> Dom {
    html!("section", {
        .class(&*PANEL)
        .child(body)
    })
}
~~~

Сейчас проект стилизуется глобальными правилами из `src/styles.rs` (`stylesheet!`, один раз в `start()`) и строковыми классами (`.class("btn")`): это допустимо и ничего не создаёт на render. Новые глобальные правила добавляются только в `styles.rs`; `class!` — только через `static`, как выше.

❌ `let panel = class! { .. };` внутри функции, которую вызывает `child_signal`: каждая перерисовка добавляет в документ новое правило CSS.

### События

**E1.** Обработчик тонкий: достаёт данные события и вызывает один метод модели. Принятое исключение: поля ввода (`text_field`, `select_field`, `checkbox`) пишут один входной `Mutable`, который модель отдала view.

~~~rust
pub struct ListModel {
    pub query: Mutable<String>,
    pub active_only: Mutable<bool>,
}

impl ListModel {
    /// Именованное действие модели: несколько фактов меняются в одном месте.
    pub fn reset_filters(&self) {
        self.query.set_neq(String::new());
        self.active_only.set_neq(false);
    }
}

fn reset_button(model: Rc<ListModel>) -> Dom {
    html!("button", {
        .text("Сбросить фильтры")
        // Обработчик вызывает ровно один метод модели и больше ничего не делает.
        .event(move |_: events::Click| model.reset_filters())
    })
}
~~~

Пример исключения — `checkbox` в V2: он пишет входной `Mutable<bool>` и больше ничего не делает.

❌ `.event(move |_: events::Click| { model.a.set(..); model.b.set(..); model.load(); })`: цепочка шагов в view (см. F5, E2).

**E2.** В обработчике нет цепочки шагов, вычисления производных и `spawn_local`.

Цепочка живёт в методе модели, обработчик (`model.submit()`) вызывает его одним действием:

~~~rust
// src/usecase.rs
/// Validates locally and, if valid, submits. A second call while a submission
/// is running (or already succeeded) is ignored. The effect is detached: leaving
/// the screen must not abandon a submitted request, so the outcome is also
/// reported through application notices.
pub fn submit(&self) {
    if matches!(
        &*self.phase.lock_ref(),
        CreatePhase::Submitting | CreatePhase::Created(_)
    ) {
        return;
    }
    self.attempted.set_neq(true);
    let Ok(new) = validate(
        &self.name.get_cloned(),
        self.kind.get(),
        &self.registration.get_cloned(),
    ) else {
        return;
    };
    self.phase.set(CreatePhase::Submitting);
    spawn_detached(submit_effect(
        self.api.clone(),
        self.notices.clone(),
        self.phase.clone(),
        new,
    ));
}
~~~

❌ `.event(move |_: events::Click| spawn_local(async move { /* запрос; state.set(..) */ }))`: эффект без владельца, без дедлайна и без отмены, и он не запускается в native-тестах.

**E3.** `prevent_default` требует `EventOptions::preventable()`.

~~~rust
fn create_form(model: Rc<CreateModel>) -> Dom {
    html!("form", {
        // Обычный `.event(..)` регистрирует passive-слушатель: `prevent_default()`
        // в нём молча не работает. Для отмены действия по умолчанию нужен `preventable`.
        .event_with_options(&EventOptions::preventable(), move |e: events::Submit| {
            e.prevent_default();
            model.submit();
        })
    })
}
~~~

❌ `.event(|e: events::Submit| e.prevent_default())`: `.event(..)` регистрирует passive-слушатель (в `dominator` 0.5.38 `passive = !preventable`), `prevent_default()` в нём не действует, и браузер перезагружает страницу.

**E4.** Неидемпотентная отправка защищена от двойного запуска.

~~~rust
// src/usecase.rs
pub fn submit(&self) {
    if matches!(
        &*self.phase.lock_ref(),
        CreatePhase::Submitting | CreatePhase::Created(_)
    ) {
        return;
    }
    // …
}
~~~

Поведение зафиксировано тестом `submit_is_ignored_while_submitting_or_after_success` (`src/usecase.rs`). Охранник стоит в модели, а не только в `disabled` кнопки (см. D5).

❌ Защита одним `disabled` на кнопке: повтор из alert и программный вызов её обходят, и запись выполняется дважды.

### Эффекты и async

**X1.** У каждой future владелец и правило отмены: `frp::Task` в модели, element-scoped `.future(...)` во view, `spawn_detached` только осознанно.

~~~rust
/// (а) Эффект принадлежит модели: `Drop` у `Task` отменяет future.
pub struct Card {
    task: RefCell<Option<Task>>,
}
~~~

~~~rust
/// (б) Эффект принадлежит элементу: живёт, пока элемент в DOM, и снимается вместе с ним.
fn shell() -> Dom {
    html!("div", {
        .future(current_route().for_each(|route| {
            set_title(&document_title(&route));
            async {}
        }))
    })
}
~~~

~~~rust
/// (в) Осознанно отсоединённый эффект: отправка должна дойти до конца, даже если
/// пользователь ушёл с экрана; итог сообщается через application-level notices.
fn start(api: Api, phase: Mutable<CreatePhase>, new: NewOrganization) {
    spawn_detached(submit_effect(api, phase, new));
}
~~~

❌ `wasm_bindgen_futures::spawn_local(..)` во view: у future нет владельца, и после ухода с экрана она продолжит выполняться и писать в мёртвое состояние. Полный пример (а) — в X3.

**X2.** Каждый вызов API идёт под дедлайном (`within_deadline`, 10 с) и завершается `ApiError::Timeout`. После таймаута записи сообщение предупреждает, что результат неизвестен.

~~~rust
async fn within_deadline<T>(
    call: impl Future<Output = Result<T, ApiError>>,
) -> Result<T, ApiError> {
    timeout(REQUEST_TIMEOUT_MS, call)
        .await
        .unwrap_or(Err(ApiError::Timeout))
}

#[test]
fn a_hung_call_ends_as_a_retryable_timeout() {
    let hung = std::future::pending::<Result<(), ApiError>>();
    let error = block_on(within_deadline(hung)).unwrap_err();

    assert_eq!(error, ApiError::Timeout);
    assert!(error.is_retryable());
}
~~~

Для записи текст отличается: операция могла выполниться.

~~~rust
// src/api/mod.rs
/// Message for a *write*: after a timeout the operation may still have been applied,
/// so the user is told to check before repeating it.
pub fn user_message_for_write(self) -> &'static str {
    match self {
        Self::Timeout => {
            "Сервер не ответил вовремя. Операция могла быть выполнена: проверьте результат перед повтором."
        }
        other => other.user_message(),
    }
}
~~~

❌ `api.list_organizations().await` без обёртки: зависший запрос оставит экран в `Loading` навсегда.

**X3.** Результат эффекта входит в граф только через владельца (`Load<T>`, `CreatePhase`). Новый запрос отменяет предыдущий.

~~~rust
pub struct OrganizationCard {
    api: Api,
    id: OrganizationId,
    load: Mutable<Load<Organization>>,
    /// Владелец запроса в полёте.
    task: RefCell<Option<Task>>,
}

impl OrganizationCard {
    pub fn reload(&self) {
        self.load.set(Load::Loading);
        let (api, load, id) = (self.api.clone(), self.load.clone(), self.id.clone());
        let task = spawn(async move {
            load.set(match within_deadline(api.get_organization(&id)).await {
                Ok(organization) => Load::Ready(organization),
                Err(error) => Load::Failed(error),
            });
        });
        // Присваивание дропает прежний `Task`, то есть отменяет предыдущий запрос:
        // устаревший ответ не перезапишет свежий.
        *self.task.borrow_mut() = Some(task);
    }
}
~~~

❌ Загрузка данных экрана через `spawn_detached`: ответ придёт и после ухода с экрана, а повторный `reload` не отменит прежний запрос, и устаревший ответ перезапишет свежий.

**X4.** Эффект должен выдерживать пропуск промежуточных значений (сигнал доставляет актуальное) и повторный вызов с тем же значением.

~~~rust
#[test]
fn a_signal_delivers_the_latest_value_not_every_value() {
    let route = Mutable::new(1);
    let mut signal = pin!(route.signal());
    let mut cx = Context::from_waker(Waker::noop());
    assert_eq!(signal.as_mut().poll_change(&mut cx), Poll::Ready(Some(1)));

    route.set(2);
    route.set(3); // два изменения до следующего опроса
    assert_eq!(signal.as_mut().poll_change(&mut cx), Poll::Ready(Some(3)));
    // Значение 2 эффект никогда не увидит. Поэтому эффект — функция от *текущего*
    // значения (заголовок вкладки по маршруту), а не счётчик событий.
}
~~~

Образец из кода — заголовок вкладки (пример X1б): он зависит только от текущего маршрута, поэтому пропущенное значение или повтор безвредны.

❌ `.for_each(|_| { counter.set(counter.get() + 1); async {} })`: считает события, а сигнал их склеивает; результат зависит от скорости исполнения.

**X5.** Не держать `lock_ref`/`lock_mut` через `await`. Не захватывать `Rc` владельца в задаче, которую он сам хранит.

~~~rust
pub struct Submitter {
    api: Api,
    phase: Mutable<CreatePhase>,
}

impl Submitter {
    pub fn submit(&self, new: NewOrganization) {
        // Охранник `lock_ref()` живёт до конца условия; через `.await` его не несём.
        if matches!(
            &*self.phase.lock_ref(),
            CreatePhase::Submitting | CreatePhase::Created(_)
        ) {
            return;
        }
        self.phase.set(CreatePhase::Submitting);

        // В задачу уходят клоны handle'ов (`Api`, `Mutable`), а не `Rc<Self>`: стоит
        // такой задаче попасть в `Task` внутри модели, и захваченный `Rc<Self>`
        // замкнул бы цикл, который никогда не освободится.
        let (api, phase) = (self.api.clone(), self.phase.clone());
        spawn_detached(async move {
            let result = within_deadline(api.create_organization(new)).await;
            phase.set(match result {
                Ok(organization) => CreatePhase::Created(organization),
                Err(error) => CreatePhase::Failed(error),
            });
        });
    }
}
~~~

❌ `let guard = self.phase.lock_mut(); call().await; ..`: `Mutable` построен на `std::sync::RwLock`, и любая запись или чтение `phase`, пока guard живёт через ожидание, паникует или блокируется навсегда (зависит от платформы).
❌ `let this = self.clone(); spawn(async move { this.load.set(..) })` (где `this: Rc<Self>`, а `Task` лежит в `self.task`): цикл `Rc`, модель и задача никогда не освободятся.

### Маршрутизация

**R1.** URL — единственный источник маршрута: `routing::url()` → `Route::from_href` → сигнал. Не зеркалить в `Mutable<Route>`.

~~~rust
/// Маршрут не хранится: он выводится из URL, который ведёт `dominator::routing`.
fn current_route() -> impl Signal<Item = Route> {
    routing::url()
        .signal_cloned()
        .map(|href| Route::from_href(&href))
        .dedupe_cloned()
}
~~~

❌ `let route = Mutable::new(Route::Home);` плюс подписка на `popstate`, которая его обновляет: два источника правды, и кнопка «назад» рассинхронизирует их.

**R2.** `parse`, `to_path`, `from_href` чистые; round-trip тесты обязательны.

~~~rust
// src/route.rs
fn all_routes() -> Vec<Route> {
    vec![
        Route::Home,
        Route::Dashboard,
        Route::Organizations,
        Route::CreateOrganization,
        org("42"),
        org("org_01.A-b~c"),
        Route::Profile,
        Route::Settings,
        Route::NotFound,
    ]
}

#[test]
fn round_trip_is_stable_for_every_route() {
    for route in all_routes() {
        assert_eq!(
            Route::parse(&route.to_path()),
            route,
            "path: {}",
            route.to_path()
        );
    }
}
~~~

Новый маршрут: вариант в `Route`, ветки в `parse`, `to_path`, `section`, `page_title` и `render_page` (`src/app.rs`), запись в `all_routes()`. Исчерпывающие `match` без `_` подсветят пропущенное.

❌ Разбор URL внутри view или с чтением `window.location`: правило нельзя проверить без браузера, а round-trip не гарантирован.

## 4. Типичные нарушения (сводка)

Короткая шпаргалка: симптом → правило. Подробности и корректный код — в §3.

~~~rust
// [R1] Зеркало: маршрут уже есть в URL.
.future(current_route().for_each(move |r| { route_fact.set(r); async {} }))

// [F1] Производное во втором факте с ручной синхронизацией.
is_submitting: Mutable<bool>,   // рядом с phase: Mutable<CreatePhase>

// [E1, F5] Цепочка в обработчике: label — это сигнал от n.
.event(move |_: events::Click| { n.set(n.get() + 1); label.set(format!("{}", n.get())); })

// [X1, E2, V1] Эффект и DOM-запрос во view.
.event(move |_: events::Click| { spawn_local(async move { /* fetch */ }); })
let el = document.get_element_by_id("main");
~~~

## 5. Особенности стека (dominator 0.5.38, futures-signals 0.3.34)

Перед использованием API сверяй сигнатуры с закреплёнными версиями по исходникам crate, не по памяти.

- `routing::url()` отдаёт **полный** `location.href`, а не path. Разбирать через `Route::from_href`.
- В `SignalExt` нет `skip`. Есть `frp::SignalSkipExt::skip_first`.
- `child_signal` пересоздаёт поддерево на каждое значение, поэтому нужен `dedupe`.
- `.future(...)` на элементе живёт столько же, сколько элемент.
- Макрос `link!` всегда делает `prevent_default` и ломает Ctrl/Cmd+click. Используй `ui::route_link`.
- `.event(..)` регистрирует passive-слушатель. Для `prevent_default` нужен `event_with_options(&EventOptions::preventable(), ..)`.
- `app`, `ui`, `pages`, `platform` собираются только под `wasm32`. Нативные тесты видят `route`, `nav`, `domain`, `page_meta`, `usecase`, `state`, `frp`, `api`. `frp::block_on` существует только на native, `frp::sleep` на native мгновенный.
- Юнит-тесты внутри `lib` не собираются под `wasm32`. Для wasm-проверки используй `--lib --test smoke`.
- Сомневаешься, во что раскрывается `html!`, `clone!`, `with_node!`, `map_ref!`, — смотри раскрытие макроса, не угадывай.
- Примеры в §3 скомпилированы против этих версий, но в CI не входят. При обновлении `dominator`, `futures-signals` или Rust перепроверяй их вручную.

## 6. Исключения и известные отклонения

Платформенные вызовы (`showModal`, `focus`, `document.title`) разрешены только там, где они перечислены в таблице исключений `apps/hausweis-spa/README.md`. Новые исключения добавляются только с согласия владельца.

Не копируй как образец: в текущем коде есть прямые записи `set_neq` в обработчиках (поля ввода и диалог в `ui.rs`, выбор типа в `pages.rs`, флаг диалога в `app.rs`). Это принятые входы пользователя. Для остальных случаев действует E1: обработчик вызывает именованный метод модели.

## 7. Проверки перед сдачей

~~~bash
cargo fmt -p hausweis-spa --check
cargo clippy -p hausweis-spa --all-targets -- -D warnings
cargo clippy -p hausweis-spa --target wasm32-unknown-unknown --lib --test smoke -- -D warnings
cargo check -p hausweis-spa --target wasm32-unknown-unknown
~~~

`cargo test` и браузерные smoke-тесты выполняет CI; локально их запускают только по просьбе владельца.

В сопроводительном тексте к патчам:
- что изменено и зачем;
- что **не** проверено (браузер, CI, тесты);
- любое расхождение с правилами этого файла.

Не утверждай, что проверено то, что не запускалось.

## 8. Самопроверка перед сдачей

1. Каждый новый `Mutable`: можно ли вывести значение из других фактов?
2. Кто единственный владелец записи?
3. Во view есть что-то, кроме привязок к сигналам?
4. Обработчик делает больше одного действия?
5. У каждой future есть владелец, отмена и дедлайн?
6. Перед каждым `child_signal` стоит `dedupe`?
7. Все `match` по `enum` исчерпывающие, без `_ =>`, который скроет новый вариант?
8. Нет зеркального состояния, императивного DOM, `spawn_local` во view?
