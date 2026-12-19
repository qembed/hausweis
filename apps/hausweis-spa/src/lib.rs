//! Test-mode hAusWeis browser SPA shell.
pub mod api;
#[cfg(target_arch = "wasm32")]
mod app;
pub mod domain;
pub mod frp;
pub mod nav;
pub mod page_meta;
#[cfg(target_arch = "wasm32")]
mod pages;
#[cfg(target_arch = "wasm32")]
mod platform;
pub mod route;
pub mod state;
#[cfg(target_arch = "wasm32")]
mod ui;
pub mod usecase;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// Composition root: the only place that picks the API provider. Replacing the mock
/// with a ConnectRPC adapter means changing this function, nothing else.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn start() {
    use std::rc::Rc;

    let query = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    let api: api::Api = Rc::new(api::mock::MockOrganizationApi::new(
        api::mock::MockConfig::from_query(&query),
    ));
    let context = Rc::new(state::AppContext {
        state: state::AppState::default(),
        notices: Rc::default(),
        api,
    });
    dominator::append_dom(&dominator::body(), app::render(context));
}
