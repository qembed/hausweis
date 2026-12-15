//! Presentation-level components. No domain logic, no API access: they render what
//! they are given and forward events through callbacks.
//!
//! Components return either a finished `Dom` or a `DomBuilder` when the caller needs
//! to attach signals/events (e.g. `button`).
use dominator::{
    Dom, DomBuilder, EventOptions, events, html, routing, traits::StaticEvent, with_node,
};
use futures_signals::signal::{Mutable, Signal, SignalExt};
use web_sys::{HtmlDialogElement, HtmlElement, HtmlInputElement, HtmlSelectElement};

use crate::nav::{self, Modifiers, NavAction};
use crate::route::Route;

// --- navigation -------------------------------------------------------------------

/// In-app `<a>`: plain click navigates through the router; Ctrl/Cmd/Shift/Alt-click is
/// left to the browser (new tab/window), and a click on the current page adds no history.
pub fn route_link(
    route: Route,
    f: impl FnOnce(DomBuilder<HtmlElement>) -> DomBuilder<HtmlElement>,
) -> Dom {
    let path = route.to_path();
    html!("a", {
        .attr("href", &path)
        .event_with_options(&EventOptions::preventable(), move |e: events::Click| {
            let modifiers = Modifiers {
                ctrl: e.ctrl_key(),
                shift: e.shift_key(),
                alt: e.alt_key(),
            };
            let current = routing::url().get_cloned();
            match nav::decide(modifiers, &current, &path) {
                NavAction::LetBrowserHandle => {}
                NavAction::Ignore => e.prevent_default(),
                NavAction::Push => {
                    e.prevent_default();
                    routing::go_to_url(&path);
                }
            }
        })
        .apply(f)
    })
}

// --- Button -----------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum Variant {
    Primary,
    Secondary,
    Ghost,
}

impl Variant {
    fn class(self) -> &'static str {
        match self {
            Self::Primary => "btn-primary",
            Self::Secondary => "btn-secondary",
            Self::Ghost => "btn-ghost",
        }
    }
}

pub fn button(label: &str, variant: Variant) -> DomBuilder<HtmlElement> {
    DomBuilder::<HtmlElement>::new_html("button")
        .attr("type", "button")
        .class("btn")
        .class(variant.class())
        .text(label)
}

/// Primary `type=submit` button; the caller sets its text (possibly from a signal).
pub fn submit_button() -> DomBuilder<HtmlElement> {
    DomBuilder::<HtmlElement>::new_html("button")
        .attr("type", "submit")
        .class("btn")
        .class(Variant::Primary.class())
}

/// `disabled` attribute driven by a signal.
pub fn disabled_when(
    builder: DomBuilder<HtmlElement>,
    disabled: impl Signal<Item = bool> + 'static,
) -> DomBuilder<HtmlElement> {
    builder.attr_signal("disabled", disabled.map(|d| d.then_some("")))
}

// --- Input / Select / Checkbox ----------------------------------------------------

#[derive(Clone, Copy)]
pub struct Field {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: Option<&'static str>,
}

/// Text input with label, hint and an error message tied via `aria-describedby`.
pub fn text_field(
    field: Field,
    input_type: &'static str,
    value: Mutable<String>,
    error: impl Signal<Item = Option<&'static str>> + 'static,
) -> Dom {
    let error = error.broadcast();
    let error_id = format!("{}-error", field.id);
    let hint_id = field.hint.map(|_| format!("{}-hint", field.id));

    let input = html!("input" => HtmlInputElement, {
        .attr("id", field.id)
        .attr("type", input_type)
        .class("input")
        .prop_signal("value", value.signal_cloned())
        .attr_signal("aria-invalid", error.signal().map(|e| e.map(|_| "true")))
        .attr_signal("aria-describedby", error.signal().map({
            let (error_id, hint_id) = (error_id.clone(), hint_id.clone());
            move |e| {
                let ids: Vec<&str> = [hint_id.as_deref(), e.map(|_| error_id.as_str())]
                    .into_iter()
                    .flatten()
                    .collect();
                (!ids.is_empty()).then(|| ids.join(" "))
            }
        }))
        .with_node!(element => {
            .event(move |_: events::Input| value.set_neq(element.value()))
        })
    });

    html!("div", {
        .class("field")
        .children([
            html!("label", { .class("field-label").attr("for", field.id).text(field.label) }),
            input,
        ])
        .apply_if(field.hint.is_some(), |dom| {
            dom.child(html!("p", {
                .class("field-hint")
                .attr("id", hint_id.as_deref().unwrap_or_default())
                .text(field.hint.unwrap_or_default())
            }))
        })
        .child(html!("p", {
            .class("field-error")
            .attr("id", &error_id)
            .attr("aria-live", "polite")
            .attr_signal("hidden", error.signal().map(|e| e.is_none().then_some("")))
            .text_signal(error.signal().map(|e| e.unwrap_or("")))
        }))
    })
}

/// `<select>` bound to a key (`""` = nothing selected).
pub fn select_field(
    field: Field,
    placeholder: &'static str,
    options: &[(&'static str, &'static str)],
    selected: impl Signal<Item = &'static str> + 'static,
    on_change: impl Fn(String) + 'static,
    error: impl Signal<Item = Option<&'static str>> + 'static,
) -> Dom {
    let error = error.broadcast();
    let error_id = format!("{}-error", field.id);
    let choices = std::iter::once(("", placeholder)).chain(options.iter().copied());

    let select = html!("select" => HtmlSelectElement, {
        .attr("id", field.id)
        .class("input")
        .children(choices.map(|(key, label)| {
            html!("option", { .attr("value", key).text(label) })
        }))
        .prop_signal("value", selected)
        .attr_signal("aria-invalid", error.signal().map(|e| e.map(|_| "true")))
        .attr_signal("aria-describedby", error.signal().map({
            let error_id = error_id.clone();
            move |e| e.map(|_| error_id.clone())
        }))
        .with_node!(element => {
            .event(move |_: events::Change| on_change(element.value()))
        })
    });

    html!("div", {
        .class("field")
        .children([
            html!("label", { .class("field-label").attr("for", field.id).text(field.label) }),
            select,
            html!("p", {
                .class("field-error")
                .attr("id", &error_id)
                .attr("aria-live", "polite")
                .attr_signal("hidden", error.signal().map(|e| e.is_none().then_some("")))
                .text_signal(error.signal().map(|e| e.unwrap_or("")))
            }),
        ])
    })
}

pub fn checkbox(id: &'static str, label: &str, checked: Mutable<bool>) -> Dom {
    html!("div", {
        .class("checkbox")
        .children([
            html!("input" => HtmlInputElement, {
                .attr("id", id)
                .attr("type", "checkbox")
                .prop_signal("checked", checked.signal())
                .with_node!(element => {
                    .event(move |_: events::Change| checked.set_neq(element.checked()))
                })
            }),
            html!("label", { .attr("for", id).text(label) }),
        ])
    })
}

// --- Card / Badge / Alert / Spinner / EmptyState / Table ---------------------------

pub fn card(title: Option<&str>, body: Vec<Dom>) -> Dom {
    html!("section", {
        .class("card")
        .apply_if(title.is_some(), |dom| {
            dom.child(html!("h2", { .class("card-title").text(title.unwrap_or_default()) }))
        })
        .children(body)
    })
}

#[derive(Clone, Copy)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Danger,
    Info,
}

impl Tone {
    fn suffix(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Danger => "danger",
            Self::Info => "info",
        }
    }
}

pub fn badge(text: &str, tone: Tone) -> Dom {
    html!("span", {
        .class("badge")
        .class(format!("badge-{}", tone.suffix()))
        .text(text)
    })
}

/// Inline message. Errors use `role=alert`, everything else `role=status`.
pub fn alert(tone: Tone, title: &str, text: &str, actions: Vec<Dom>) -> Dom {
    html!("div", {
        .class("alert")
        .class(format!("alert-{}", tone.suffix()))
        .attr("role", if matches!(tone, Tone::Danger) { "alert" } else { "status" })
        .children([
            html!("div", {
                .class("alert-body")
                .children([
                    html!("p", { .class("alert-title").text(title) }),
                    html!("p", { .class("alert-text").text(text) }),
                ])
            }),
        ])
        .apply_if(!actions.is_empty(), |dom| {
            dom.child(html!("div", { .class("alert-actions").children(actions) }))
        })
    })
}

pub fn spinner(label: &str) -> Dom {
    html!("div", {
        .class("spinner")
        .attr("role", "status")
        .children([
            html!("span", { .class("spinner-icon").attr("aria-hidden", "true") }),
            html!("span", { .text(label) }),
        ])
    })
}

pub fn empty_state(title: &str, text: &str, actions: Vec<Dom>) -> Dom {
    html!("div", {
        .class("empty-state")
        .children([
            html!("h2", { .class("empty-title").text(title) }),
            html!("p", { .class("empty-text").text(text) }),
        ])
        .apply_if(!actions.is_empty(), |dom| {
            dom.child(html!("div", { .class("empty-actions").children(actions) }))
        })
    })
}

pub fn table(caption: &str, headers: &[&str], rows: Vec<Vec<Dom>>) -> Dom {
    html!("div", {
        .class("table-wrap")
        .child(html!("table", {
            .class("table")
            .child(html!("caption", { .class("sr-only").text(caption) }))
            .child(html!("thead", {
                .child(html!("tr", {
                    .children(headers.iter().map(|header| {
                        html!("th", { .attr("scope", "col").text(header) })
                    }))
                }))
            }))
            .child(html!("tbody", {
                .children(rows.into_iter().map(|cells| {
                    html!("tr", {
                        .children(cells.into_iter().map(|cell| html!("td", { .child(cell) })))
                    })
                }))
            }))
        }))
    })
}

// --- Modal ------------------------------------------------------------------------

/// The platform `close` event of `<dialog>` (fired by Esc and by `close()`).
struct DialogClose;

impl StaticEvent for DialogClose {
    const EVENT_TYPE: &'static str = "close";

    fn unchecked_from_event(_event: web_sys::Event) -> Self {
        Self
    }
}

/// Modal dialog bound to `open`. It uses the native `<dialog>`: the only imperative
/// call is `showModal()` on insertion, which gives focus trapping, Esc handling and
/// an inert page for free; the open/closed fact stays in `open`.
pub fn modal(
    title: &'static str,
    open: Mutable<bool>,
    body: impl Fn() -> Vec<Dom> + 'static,
) -> Dom {
    html!("div", {
        .child_signal(open.signal().map({
            let open = open.clone();
            move |is_open| {
                is_open.then(|| {
                    let close = open.clone();
                    let on_close = open.clone();
                    DomBuilder::<HtmlDialogElement>::new_html("dialog")
                        .class("modal")
                        .attr("aria-labelledby", "modal-title")
                        .after_inserted(|dialog| {
                            let _ = dialog.show_modal();
                        })
                        .event(move |_: DialogClose| on_close.set_neq(false))
                        .child(html!("h2", {
                            .class("modal-title")
                            .attr("id", "modal-title")
                            .text(title)
                        }))
                        .children(body())
                        .child(html!("div", {
                            .class("modal-actions")
                            .child(button("Закрыть", Variant::Secondary)
                                .event(move |_: events::Click| close.set_neq(false))
                                .into_dom())
                        }))
                        .into_dom()
                })
            }
        }))
    })
}
