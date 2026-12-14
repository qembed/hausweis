//! Dominator view. Flow: authoritative facts → pure signal derivations → signal-bound DOM.
//!
//! The only navigation fact is the browser URL, which `dominator::routing` owns
//! (it also listens to `popstate`, so back/forward need no code here). The current
//! route is *derived* from it by a pure function and is never mirrored into a `Mutable`.
use std::rc::Rc;

use dominator::{Dom, clone, html, link, routing};
use futures_signals::signal::{Signal, SignalExt};

use crate::route::{Route, Section};
use crate::state::AppState;

/// Current route, derived from the URL fact.
fn current_route() -> impl Signal<Item = Route> {
    routing::url()
        .signal_cloned()
        .map(|href| Route::from_href(&href))
        .dedupe_cloned()
}

fn is_active(section: Section) -> impl Signal<Item = bool> {
    current_route().map(move |route| route.section() == Some(section))
}

fn section_label(section: Section) -> &'static str {
    match section {
        Section::Home => "Главная",
        Section::Dashboard => "Dashboard",
        Section::Organizations => "Организации",
        Section::Profile => "Профиль",
        Section::Settings => "Настройки",
    }
}

pub fn render(state: Rc<AppState>) -> Dom {
    html!("main", {
        .class("app-shell")
        .children([
            render_topbar(&state),
            html!("div", {
                .class("outlet")
                .child_signal(current_route().map(clone!(state => move |route| {
                    Some(render_page(route, &state))
                })))
            }),
        ])
    })
}

fn render_topbar(state: &AppState) -> Dom {
    html!("header", {
        .class("topbar")
        .children([
            html!("div", { .class("brand").text("hAusWeis") }),
            render_nav(),
            html!("div", {
                .class("environment")
                .text_signal(state.connection.signal().map(|value| value.label()))
            }),
        ])
    })
}

fn render_nav() -> Dom {
    html!("nav", {
        .class("nav")
        .attr("aria-label", "Основная навигация")
        .children(Section::ALL.into_iter().map(render_nav_link))
    })
}

fn render_nav_link(section: Section) -> Dom {
    link!(section.route().to_path(), {
        .class("nav-link")
        .text(section_label(section))
        .class_signal("active", is_active(section))
        .attr_signal("aria-current", is_active(section).map(|active| active.then_some("page")))
    })
}

fn render_page(route: Route, state: &AppState) -> Dom {
    match route {
        Route::Home => page(
            "Фундамент интерфейса",
            vec![
                html!("p", {
                    .class("lead")
                    .text("Тестовый SPA-каркас. Бизнес-операции подключим после стабилизации Protobuf и ConnectRPC контрактов backend.")
                }),
                html!("section", {
                    .class("panel")
                    .children([
                        html!("h2", { .class("panel-title").text("Состояние приложения") }),
                        html!("div", {
                            .class("status")
                            .text_signal(state.connection.signal().map(|value| value.label()))
                        }),
                    ])
                }),
            ],
        ),
        Route::Dashboard => placeholder("Dashboard", None),
        Route::Organizations => placeholder("Организации", None),
        Route::CreateOrganization => placeholder("Создание организации", None),
        Route::Organization(id) => placeholder("Карточка организации", Some(id.as_str())),
        Route::Profile => placeholder("Профиль", None),
        Route::Settings => placeholder("Настройки", None),
        Route::NotFound => page(
            "404 — страница не найдена",
            vec![link!(Route::Home.to_path(), { .class("nav-link").text("На главную") })],
        ),
    }
}

fn placeholder(title: &str, detail: Option<&str>) -> Dom {
    page(
        title,
        detail
            .map(|id| html!("p", { .class("lead").text(&format!("Идентификатор: {id}")) }))
            .into_iter()
            .chain([
                html!("p", { .class("footnote").text("Экран появится на следующих итерациях.") }),
            ])
            .collect(),
    )
}

fn page(title: &str, body: Vec<Dom>) -> Dom {
    html!("section", {
        .class("content")
        .children(std::iter::once(html!("h1", { .text(title) })).chain(body))
    })
}
