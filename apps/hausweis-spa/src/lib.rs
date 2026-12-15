//! Test-mode hAusWeis browser SPA shell.
pub mod api;
#[cfg(target_arch = "wasm32")]
mod app;
pub mod nav;
pub mod route;
pub mod state;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn start() {
    let state = std::rc::Rc::new(state::AppState::default());
    dominator::append_dom(&dominator::body(), app::render(state));
}
