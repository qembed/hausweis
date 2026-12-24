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
mod styles;
#[cfg(target_arch = "wasm32")]
mod ui;
pub mod usecase;

#[cfg(target_arch = "wasm32")]
use std::rc::Rc;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// Mounts the application into `parent`. Shared by [`start`] and the browser smoke tests.
/// The handle is only needed to unmount (`Discard`); the top-level app never does.
#[cfg(target_arch = "wasm32")]
pub fn mount(parent: &web_sys::Node, context: Rc<state::AppContext>) -> dominator::DomHandle {
    dominator::append_dom(parent, app::render(context))
}

/// Composition root: the only place that picks the API provider. Replacing the mock
/// with a ConnectRPC adapter means changing this function, nothing else.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn start() {
    styles::install();
    let query = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    let api: api::Api = Rc::new(api::mock::MockOrganizationApi::new(
        api::mock::MockConfig::from_query(&query),
    ));
    let context = Rc::new(state::AppContext {
        connection: state::ConnectionState::default(),
        notices: Rc::default(),
        api,
    });
    let _ = mount(&dominator::body(), context);
}
