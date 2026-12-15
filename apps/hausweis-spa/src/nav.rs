//! Pure decision for a click on an in-app link. The DOM layer (`app.rs`) only reads
//! the event and applies the result, so the rules are testable without a browser.
use crate::route::Route;

/// Modifier keys of a click event (`ctrl` includes Cmd on macOS).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavAction {
    /// Do not `preventDefault`: new tab/window/download keeps working natively.
    LetBrowserHandle,
    /// Same page: swallow the click without adding a history entry.
    Ignore,
    /// Add a history entry and let the router react.
    Push,
}

/// `current_href` is the live browser URL, `target` is the link's `href`.
pub fn decide(modifiers: Modifiers, current_href: &str, target: &str) -> NavAction {
    if modifiers.ctrl || modifiers.shift || modifiers.alt {
        NavAction::LetBrowserHandle
    } else if Route::from_href(current_href) == Route::from_href(target) {
        NavAction::Ignore
    } else {
        NavAction::Push
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Modifiers = Modifiers {
        ctrl: false,
        shift: false,
        alt: false,
    };

    #[test]
    fn modified_clicks_stay_with_the_browser() {
        for m in [
            Modifiers {
                ctrl: true,
                ..PLAIN
            },
            Modifiers {
                shift: true,
                ..PLAIN
            },
            Modifiers { alt: true, ..PLAIN },
        ] {
            assert_eq!(
                decide(m, "http://h/", "/dashboard"),
                NavAction::LetBrowserHandle
            );
            // even when the target is the current page
            assert_eq!(
                decide(m, "http://h/dashboard", "/dashboard"),
                NavAction::LetBrowserHandle
            );
        }
    }

    #[test]
    fn plain_click_on_another_page_pushes() {
        assert_eq!(decide(PLAIN, "http://h/", "/dashboard"), NavAction::Push);
        assert_eq!(
            decide(PLAIN, "http://h/organizations/42", "/organizations"),
            NavAction::Push
        );
    }

    #[test]
    fn plain_click_on_current_page_is_ignored() {
        assert_eq!(
            decide(PLAIN, "http://h/dashboard", "/dashboard"),
            NavAction::Ignore
        );
        assert_eq!(
            decide(PLAIN, "http://h/dashboard/?a=1#x", "/dashboard"),
            NavAction::Ignore
        );
    }
}
