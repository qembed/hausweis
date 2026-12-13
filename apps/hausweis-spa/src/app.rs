//! Dominator view: facts flow through signals into DOM bindings.
use std::rc::Rc;

use dominator::{html, Dom};
use futures_signals::signal::SignalExt;

use crate::state::AppState;

pub fn render(state: Rc<AppState>) -> Dom {
    let connection_label = state.connection.signal().map(|value| value.label().to_owned());

    html!("main", {
        .class("app-shell")
        .children(&mut [
            html!("header", {
                .class("topbar")
                .children(&mut [
                    html!("div", {
                        .class("brand")
                        .text("hAusWeis")
                    }),
                    html!("div", {
                        .class("environment")
                        .text("FRP / WASM / TEST MODE")
                    }),
                ])
            }),
            html!("section", {
                .class("content")
                .children(&mut [
                    html!("div", {
                        .class("eyebrow")
                        .text("Организационная платформа")
                    }),
                    html!("h1", {
                        .text("Фундамент интерфейса")
                    }),
                    html!("p", {
                        .class("lead")
                        .text("Тестовый SPA-каркас. Бизнес-операции подключим после стабилизации Protobuf и ConnectRPC контрактов backend.")
                    }),
                    html!("section", {
                        .class("panel")
                        .children(&mut [
                            html!("h2", {
                                .class("panel-title")
                                .text("Состояние приложения")
                            }),
                            html!("div", {
                                .class("status")
                                .text_signal(connection_label)
                            }),
                        ])
                    }),
                    html!("p", {
                        .class("footnote")
                        .text("Данные не отправляются на сервер. Это не production-интерфейс.")
                    }),
                ])
            }),
        ])
    })
}
