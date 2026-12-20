//! Application-level facts only; derived UI values are never stored here.
use std::{cell::Cell, rc::Rc};

use futures_signals::signal_vec::{MutableVec, SignalVec};

use crate::api::Api;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    Success,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: u32,
    pub kind: NoticeKind,
    pub text: String,
}

/// Application-level notification queue (rendered in the shell's live region).
#[derive(Default)]
pub struct Notices {
    items: MutableVec<Notice>,
    next_id: Cell<u32>,
}

impl Notices {
    pub fn push(&self, kind: NoticeKind, text: impl Into<String>) {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        self.items.lock_mut().push_cloned(Notice {
            id,
            kind,
            text: text.into(),
        });
    }

    pub fn dismiss(&self, id: u32) {
        self.items.lock_mut().retain(|notice| notice.id != id);
    }

    pub fn signal_vec(&self) -> impl SignalVec<Item = Notice> + use<> {
        self.items.signal_vec_cloned()
    }

    pub fn snapshot(&self) -> Vec<Notice> {
        self.items.lock_ref().to_vec()
    }
}

/// Composition root output: everything a screen may depend on. `connection` is fixed at
/// composition time (there is only the mock provider); it becomes a `Mutable` fact when a
/// real transport can change it at run time.
pub struct AppContext {
    pub connection: ConnectionState,
    pub notices: Rc<Notices>,
    pub api: Api,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_get_unique_ids_and_can_be_dismissed() {
        let notices = Notices::default();
        notices.push(NoticeKind::Success, "one");
        notices.push(NoticeKind::Error, "two");
        let ids: Vec<u32> = notices.snapshot().iter().map(|n| n.id).collect();
        assert_eq!(ids, [0, 1]);

        notices.dismiss(0);
        notices.push(NoticeKind::Success, "three");
        let snapshot = notices.snapshot();
        assert_eq!(
            snapshot.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(),
            ["two", "three"]
        );
        assert_eq!(snapshot[1].id, 2, "ids are never reused");

        notices.dismiss(99);
        assert_eq!(notices.snapshot().len(), 2);
    }
}
