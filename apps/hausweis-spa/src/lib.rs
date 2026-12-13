//! Test-mode hAusWeis browser SPA shell.
mod app;
pub mod api;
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

#[cfg(test)]
mod tests {
    use crate::route::Route;
    #[test]
    fn route_round_trip_is_stable() {
        for route in [Route::Home, Route::Organizations, Route::CreateOrganization] {
            assert_eq!(Route::parse(&route.to_path()), route);
        }
    }
}
