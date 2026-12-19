//! Thin bridges to browser APIs that have no declarative Dominator counterpart.
//! They are only ever called from signal-driven effects owned by the shell.

pub fn set_document_title(title: &str) {
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        document.set_title(title);
    }
}
