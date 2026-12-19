//! Frontend API port: the only thing UI use-cases know about data access.
//!
//! It is an internal SPA boundary, **not** the backend contract. While the contract
//! is unstable only [`mock`] implements it and the SPA performs no network calls.
//! After stabilization an adapter over generated Protobuf bindings and ConnectRPC
//! implements the same trait and is selected in the composition root (`lib.rs`);
//! UI and use-cases stay untouched.
pub mod mock;

use std::{future::Future, pin::Pin, rc::Rc};

use crate::domain::{NewOrganization, Organization, OrganizationId};

/// Boxed local future: the app runs single-threaded and the port must be object safe.
pub type ApiFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Transport-agnostic failure categories. Details never reach the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiError {
    NotFound,
    Unavailable,
    /// No answer within the client-side deadline; the outcome of the call is unknown.
    Timeout,
}

impl ApiError {
    /// Safe, user-facing message.
    pub fn user_message(self) -> &'static str {
        match self {
            Self::NotFound => "Запрошенные данные не найдены.",
            Self::Unavailable => "Сервис временно недоступен. Попробуйте ещё раз.",
            Self::Timeout => "Сервер не ответил вовремя. Попробуйте ещё раз.",
        }
    }

    /// Message for a *write*: after a timeout the operation may still have been applied,
    /// so the user is told to check before repeating it.
    pub fn user_message_for_write(self) -> &'static str {
        match self {
            Self::Timeout => {
                "Сервер не ответил вовремя. Операция могла быть выполнена: проверьте результат перед повтором."
            }
            other => other.user_message(),
        }
    }

    /// Whether repeating the same operation can make sense.
    pub fn is_retryable(self) -> bool {
        matches!(self, Self::Unavailable | Self::Timeout)
    }
}

pub trait OrganizationApi {
    fn list_organizations(&self) -> ApiFuture<'_, Result<Vec<Organization>, ApiError>>;
    fn create_organization(
        &self,
        new: NewOrganization,
    ) -> ApiFuture<'_, Result<Organization, ApiError>>;
    fn get_organization(
        &self,
        id: &OrganizationId,
    ) -> ApiFuture<'_, Result<Organization, ApiError>>;
}

/// Shared handle injected into use-cases by the composition root.
pub type Api = Rc<dyn OrganizationApi>;
