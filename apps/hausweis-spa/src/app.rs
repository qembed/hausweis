//! Application shell and routing outlet. Flow: authoritative facts → pure signal
//! derivations → signal-bound DOM.
//!
//! The only navigation fact is the browser URL, which `dominator::routing` owns (it
//! also listens to `popstate`, so back/forward need no code here). The current
//! route is *derived* from it by a pure function and is never mirrored into a `Mutable`.
use std::rc::Rc;

use dominator::{Dom, events, html, routing, with_node};
use futures_signals::{
    signal::{Mutable, Signal, SignalExt},
    signal_vec::SignalVecExt,
};

use crate::{
    frp::SignalSkipExt,
    page_meta::{document_title, section_label},
    pages, platform,
    route::{Route, Section},
    state::{AppContext, Notice, NoticeKind, Notices},
    ui::{Tone, Variant, alert, button, card, empty_state, modal, route_link},
};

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

pub fn render(ctx: Rc<AppContext>) -> Dom {
    let about_mock = Mutable::new(false);

    html!("div", {
        .class("app")
        // Tab title follows the route. The effect lives as long as the shell does.
        .future(current_route().for_each(|route| {
            platform::set_document_title(&document_title(&route));
            async {}
        }))
        .children([
            html!("a", {
                .class("skip-link")
                .attr("href", "#main")
                .text("К основному содержимому")
            }),
            sidebar(),
            html!("div", {
                .class("app-main")
                .children([
                    topbar(about_mock.clone()),
                    html!("main", {
                        .class("outlet")
                        .attr("id", "main")
                        .attr("tabindex", "-1")
                        // After a client-side navigation (not the first render) focus moves
                        // to the content, so keyboard and screen-reader users follow the route.
                        .with_node!(main => {
                            .future(current_route().skip_first().for_each(move |_| {
                                let _ = main.focus();
                                async {}
                            }))
                        })
                        .child_signal(current_route().map({
                            let ctx = ctx.clone();
                            move |route| Some(render_page(route, &ctx))
                        }))
                    }),
                ])
            }),
            notices_region(ctx.notices.clone()),
            modal("О тестовом режиме", about_mock, mock_info),
        ])
    })
}

// --- shell -------------------------------------------------------------------------

fn sidebar() -> Dom {
    html!("aside", {
        .class("sidebar")
        .children([
            html!("div", { .class("brand").text("hAusWeis") }),
            html!("nav", {
                .class("nav")
                .attr("aria-label", "Основная навигация")
                .children(Section::ALL.into_iter().map(render_nav_link))
            }),
        ])
    })
}

fn render_nav_link(section: Section) -> Dom {
    route_link(section.route(), |dom| {
        dom.class("nav-link")
            .text(section_label(section))
            .class_signal("active", is_active(section))
            .attr_signal(
                "aria-current",
                is_active(section).map(|active| active.then_some("page")),
            )
    })
}

fn topbar(about_mock: Mutable<bool>) -> Dom {
    html!("header", {
        .class("topbar")
        .children([
            html!("p", {
                .class("topbar-title")
                .text_signal(current_route().map(|route| {
                    route.section().map_or("Страница не найдена", section_label)
                }))
            }),
            button("Тестовый режим", Variant::Secondary)
                .class("btn-sm")
                .attr("aria-haspopup", "dialog")
                .event(move |_: events::Click| about_mock.set_neq(true))
                .into_dom(),
        ])
    })
}

fn mock_info() -> Vec<Dom> {
    vec![
        html!("p", {
            .text("Backend не подключён: SPA работает с локальным mock-провайдером, сетевые запросы не выполняются, а созданные организации хранятся только до перезагрузки страницы.")
        }),
        html!("p", { .text("Сценарий данных задаётся параметрами адреса при открытии приложения:") }),
        html!("ul", {
            .children([
                html!("li", { .text("?mock=success — данные по умолчанию;") }),
                html!("li", { .text("?mock=empty — пустой список;") }),
                html!("li", { .text("?mock=error — все операции завершаются ошибкой;") }),
                html!("li", { .text("?mock=flaky — первая попытка каждой операции неудачна, повтор проходит;") }),
                html!("li", { .text("?mock=hang — операции не завершаются, через 10 секунд срабатывает таймаут;") }),
                html!("li", { .text("&latency=0 — задержка в миллисекундах (по умолчанию 400).") }),
            ])
        }),
    ]
}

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

fn render_notice(notices: &Rc<Notices>, notice: Notice) -> Dom {
    let (tone, title) = match notice.kind {
        NoticeKind::Success => (Tone::Success, "Готово"),
        NoticeKind::Error => (Tone::Danger, "Ошибка"),
    };
    let notices = notices.clone();
    alert(
        tone,
        title,
        &notice.text,
        vec![
            button("Закрыть", Variant::Ghost)
                .class("btn-sm")
                .attr("aria-label", "Закрыть уведомление")
                .event(move |_: events::Click| notices.dismiss(notice.id))
                .into_dom(),
        ],
    )
}

// --- pages -------------------------------------------------------------------------

fn render_page(route: Route, ctx: &Rc<AppContext>) -> Dom {
    match route {
        Route::Home => home(ctx),
        Route::Dashboard => placeholder("Dashboard"),
        Route::Organizations => pages::organizations_list(ctx),
        Route::CreateOrganization => pages::organization_create(ctx),
        Route::Organization(id) => pages::organization_detail(ctx, id),
        Route::Profile => placeholder("Профиль"),
        Route::Settings => placeholder("Настройки"),
        Route::NotFound => html!("section", {
            .class("content")
            .children([
                html!("h1", { .class("page-title").text("404 — страница не найдена") }),
                empty_state(
                    "Такой страницы нет",
                    "Проверьте адрес или вернитесь на главную.",
                    vec![route_link(Route::Home, |dom| {
                        dom.class("btn").class("btn-primary").text("На главную")
                    })],
                ),
            ])
        }),
    }
}

fn home(ctx: &AppContext) -> Dom {
    html!("section", {
        .class("content")
        .children([
            html!("h1", { .class("page-title").text("Фундамент интерфейса") }),
            html!("p", {
                .class("lead")
                .text("Тестовый SPA-каркас. Бизнес-операции подключим после стабилизации Protobuf и ConnectRPC контрактов backend.")
            }),
            card(
                Some("Состояние приложения"),
                vec![html!("div", {
                    .class("status")
                    .text_signal(ctx.state.connection.signal().map(|value| value.label()))
                })],
            ),
            html!("div", {
                .class("page-actions")
                .child(route_link(Route::Organizations, |dom| {
                    dom.class("btn").class("btn-primary").text("Перейти к организациям")
                }))
            }),
        ])
    })
}

fn placeholder(title: &str) -> Dom {
    html!("section", {
        .class("content")
        .children([
            html!("h1", { .class("page-title").text(title) }),
            empty_state("Экран появится позже", "Этот раздел пока не реализован.", vec![]),
        ])
    })
}
