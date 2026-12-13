//! Dominator view: facts flow through signals into DOM bindings.
use std::rc::Rc;

use dominator::{html, text_signal, Dom};
use futures_signals::signal::SignalExt;

use crate::state::AppState;

pub fn render(state: Rc<AppState>) -> Dom {
    let connection_label = state.connection.signal().map(|value| value.label().to_owned());

    html! {
        <main class="app-shell">
            <header class="topbar">
                <div class="brand">"hAusWeis"</div>
                <div class="environment">"FRP / WASM / TEST MODE"</div>
            </header>
            <section class="content">
                <div class="eyebrow">"Организационная платформа"</div>
                <h1>"Фундамент интерфейса"</h1>
                <p class="lead">"Тестовый SPA-каркас. Бизнес-операции подключим после стабилизации Protobuf и ConnectRPC контрактов backend."</p>
                <section class="panel">
                    <h2 class="panel-title">"Состояние приложения"</h2>
                    <div class="status">{text_signal(connection_label)}</div>
                </section>
                <p class="footnote">"Данные не отправляются на сервер. Это не production-интерфейс."</p>
            </section>
        </main>
    }
}
