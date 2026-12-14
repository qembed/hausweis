//! Facts only; derived UI values are never stored here.
use futures_signals::signal::Mutable;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionState {
    #[default]
    MockOnly,
}
impl ConnectionState {
    pub fn label(self) -> &'static str {
        match self {
            Self::MockOnly => "Backend отключён · тестовый режим",
        }
    }
}
#[derive(Default)]
pub struct AppState {
    pub connection: Mutable<ConnectionState>,
}
