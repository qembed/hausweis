//! Application-level facts only; derived UI values are never stored here.
use std::rc::Rc;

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
}

impl Notices {
    /// The id is derived from the live notices (highest + 1), so the queue is the only
    /// state. Ids are unique among live notices; an id may return after its notice was
    /// dismissed, which is harmless because a dismissed notice is gone from the DOM.
    pub fn push(&self, kind: NoticeKind, text: impl Into<String>) {
        let mut items = self.items.lock_mut();
        let id = items
            .iter()
            .map(|notice| notice.id)
            .max()
            .map_or(0, |max| max + 1);
        items.push_cloned(Notice {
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
        assert_eq!(snapshot[1].id, 2, "a new id never collides with a live one");

        notices.dismiss(99);
        assert_eq!(notices.snapshot().len(), 2);
    }

    #[test]
    fn ids_stay_unique_among_live_notices_after_any_dismissal() {
        let notices = Notices::default();
        for text in ["a", "b", "c"] {
            notices.push(NoticeKind::Success, text);
        }
        notices.dismiss(1);
        notices.push(NoticeKind::Error, "d");
        notices.dismiss(3);
        notices.push(NoticeKind::Error, "e");

        let mut ids: Vec<u32> = notices.snapshot().iter().map(|n| n.id).collect();
        let live = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), live);
    }
}
