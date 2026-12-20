#![cfg(target_arch = "wasm32")]
//! Browser smoke tests: the whole stack — URL → shell → page → use-case → API port →
//! mock provider — mounted into a real DOM. Mock latency is 0, so scenarios settle fast.
//! Run by the `spa-rust` CI job through `wasm-bindgen-test-runner` (headless Chrome).

use std::rc::Rc;

use dominator::routing;
use hausweis_spa::{
    api::mock::{MockConfig, MockOrganizationApi, Scenario},
    frp::sleep,
    mount,
    state::{AppContext, ConnectionState},
};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
use web_sys::{Document, Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement};

wasm_bindgen_test_configure!(run_in_browser);

fn document() -> Document {
    web_sys::window()
        .and_then(|window| window.document())
        .expect("browser document")
}

fn pathname() -> String {
    web_sys::window()
        .and_then(|window| window.location().pathname().ok())
        .expect("location pathname")
}

/// A mounted application; its container leaves the page when dropped.
struct App {
    root: Element,
}

impl Drop for App {
    fn drop(&mut self) {
        self.root.remove();
    }
}

/// Points the browser at `path`, then mounts a fresh app on the given mock scenario.
fn open(path: &str, scenario: Scenario) -> App {
    routing::go_to_url(path);
    let document = document();
    let root = document.create_element("div").expect("create container");
    document
        .body()
        .expect("body")
        .append_child(&root)
        .expect("attach container");
    let api = Rc::new(MockOrganizationApi::new(MockConfig {
        scenario,
        latency_ms: 0,
    }));
    let context = Rc::new(AppContext {
        connection: ConnectionState::default(),
        notices: Rc::default(),
        api,
    });
    let _ = mount(&root, context);
    App { root }
}

impl App {
    fn find(&self, selector: &str) -> Option<Element> {
        self.root.query_selector(selector).expect("valid selector")
    }

    fn must(&self, selector: &str) -> Element {
        self.find(selector)
            .unwrap_or_else(|| panic!("no element matches `{selector}`"))
    }

    fn text(&self) -> String {
        self.root.text_content().unwrap_or_default()
    }

    fn click(&self, selector: &str) {
        self.must(selector).unchecked_into::<HtmlElement>().click();
    }

    fn type_into(&self, selector: &str, value: &str) {
        let input = self.must(selector).unchecked_into::<HtmlInputElement>();
        input.set_value(value);
        input
            .dispatch_event(&Event::new("input").expect("input event"))
            .expect("dispatch input");
    }

    fn choose(&self, selector: &str, value: &str) {
        let select = self.must(selector).unchecked_into::<HtmlSelectElement>();
        select.set_value(value);
        select
            .dispatch_event(&Event::new("change").expect("change event"))
            .expect("dispatch change");
    }
}

/// Polls until `check` holds; rendering and effects run on the browser event loop.
async fn eventually(what: &str, check: impl Fn() -> bool) {
    for _ in 0..300 {
        if check() {
            return;
        }
        sleep(10).await;
    }
    panic!("timed out waiting for: {what}");
}

#[wasm_bindgen_test]
async fn navigates_between_routes_with_back_and_forward() {
    let app = open("/", Scenario::Success);
    eventually("home page", || app.text().contains("Фундамент интерфейса")).await;

    app.click(".nav-link[href='/organizations']");
    eventually("organizations page", || {
        pathname() == "/organizations" && app.text().contains("Создать организацию")
    })
    .await;
    eventually("tab title follows the route", || {
        document().title() == "Организации — hAusWeis"
    })
    .await;
    eventually("focus moves to the content after navigation", || {
        document()
            .active_element()
            .is_some_and(|active| active.is_same_node(Some(&*app.must("main#main"))))
    })
    .await;

    web_sys::window()
        .and_then(|window| window.history().ok())
        .expect("history")
        .back()
        .expect("history.back");
    eventually("back to home", || {
        pathname() == "/" && app.text().contains("Фундамент интерфейса")
    })
    .await;
}

#[wasm_bindgen_test]
async fn unknown_route_shows_not_found() {
    let app = open("/definitely-missing", Scenario::Success);
    eventually("404 page", || {
        app.text().contains("404 — страница не найдена")
    })
    .await;
}

#[wasm_bindgen_test]
async fn organizations_list_renders_rows() {
    let app = open("/organizations", Scenario::Success);
    eventually("table rows", || app.find(".outlet tbody tr").is_some()).await;
}

#[wasm_bindgen_test]
async fn organizations_list_shows_empty_state() {
    let app = open("/organizations", Scenario::Empty);
    eventually("empty state", || {
        app.text().contains("Организаций пока нет")
    })
    .await;
}

#[wasm_bindgen_test]
async fn failed_list_load_can_be_retried() {
    let app = open("/organizations", Scenario::Flaky);
    eventually("error alert with retry", || {
        app.find(".outlet [role='alert'] .alert-actions button")
            .is_some()
    })
    .await;

    app.click(".outlet [role='alert'] .alert-actions button");
    eventually("rows after retry", || {
        app.find(".outlet tbody tr").is_some()
    })
    .await;
}

#[wasm_bindgen_test]
async fn organization_is_created_through_the_ui_and_listed() {
    let app = open("/organizations/new", Scenario::Success);
    eventually("create form", || app.find("#org-name").is_some()).await;

    app.type_into("#org-name", "Смоук-тест");
    app.choose("#org-kind", "company");
    app.click("button[type='submit']");

    eventually("success state", || {
        app.text().contains("Тестовая организация создана")
    })
    .await;
    eventually("success notice", || {
        app.find(".notices [role='status']").is_some()
    })
    .await;

    routing::go_to_url("/organizations");
    eventually("created organization in the list", || {
        app.text().contains("Смоук-тест")
    })
    .await;
}
