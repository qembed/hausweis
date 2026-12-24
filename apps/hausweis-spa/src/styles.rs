//! Global styles: design tokens, reset, application shell and presentation components.
//!
//! The rules are registered once, from the composition root (`lib::start`), through
//! `dominator::stylesheet!` — no external `.css` files. Class names stay plain strings
//! (`.class("btn")`); every rule lives here and nowhere else.
//!
//! `stylesheet!` inserts one style rule per call, so it cannot express at-rules.
//! The five at-rules the SPA needs (`@media` ×4: two breakpoints, the compact layout of the
//! details list and reduced motion; `@keyframes` ×1) are kept
//! as the raw [`AT_RULES`] text and mounted as a single `<style>` element that comes after
//! the rules registered here, so the cascade order matches the former `styles/*.css`.
//!
//! Styles are static: nothing here reads state, so this module has no signals and no effects.
use std::sync::Once;

use dominator::{append_dom, body, html, stylesheet};

static INSTALLED: Once = Once::new();

/// Registers every global style rule. Idempotent: only the first call has an effect, so
/// remounting the app (the browser smoke tests do it per test) never duplicates rules.
pub fn install() {
    INSTALLED.call_once(|| {
        tokens();
        reset();
        layout();
        components();
        at_rules();
    });
}

/// Mounts the at-rules that `stylesheet!` cannot express.
fn at_rules() {
    let _ = append_dom(&body(), html!("style", { .text(AT_RULES) }));
}

/// Design tokens. Components and layout use only these custom properties.
fn tokens() {
    // Breakpoints cannot be custom properties inside @media; they are fixed in `AT_RULES` and
    // repeated literally: --bp-md = 48rem (768px), --bp-lg = 64rem (1024px).
    stylesheet!(":root", {
        .style("color-scheme", "light")
        // Color primitives: navy ink, blue/violet brand, cyan accent, tints and lines.
        .style("--navy-900", "#0f1b3d")
        .style("--navy-600", "#4a5878")
        .style("--navy-400", "#66739a")
        .style("--blue-50", "#eef3ff")
        .style("--blue-100", "#e6eeff")
        .style("--blue-200", "#d6e0f5")
        .style("--blue-300", "#bfcbea")
        .style("--blue-400", "#9db0e8")
        .style("--brand-from", "#2448e8")
        .style("--brand-to", "#6d35e8")
        .style("--brand-blue", "#2f5bff")
        .style("--brand-cyan", "#06b6d4")
        .style("--brand-link", "#1b3fbf")
        .style("--amber-100", "#fbf0d6")
        .style("--amber-700", "#7a5a12")
        .style("--red-100", "#fbe4e1")
        .style("--red-600", "#b42318")
        .style("--red-700", "#912018")
        .style("--white", "#ffffff")
        // Semantic colors
        .style("--color-bg", "#f3f6ff")
        .style("--color-surface", "var(--white)")
        .style("--color-surface-raised", "var(--white)")
        .style("--color-surface-glass", "rgb(255 255 255 / 85%)")
        .style("--color-surface-soft", "rgb(255 255 255 / 70%)")
        .style("--color-surface-hover", "var(--blue-50)")
        .style("--color-border", "var(--blue-200)")
        .style("--color-border-strong", "var(--blue-300)")
        .style("--color-border-dashed", "var(--blue-400)")
        .style("--color-text", "var(--navy-900)")
        .style("--color-text-muted", "var(--navy-600)")
        .style("--color-placeholder", "var(--navy-400)")
        .style("--color-primary", "var(--brand-from)")
        .style("--color-primary-hover", "var(--brand-link)")
        .style("--color-on-primary", "var(--white)")
        .style("--color-link", "var(--brand-link)")
        .style("--color-focus", "var(--brand-blue)")
        .style("--color-success-bg", "#e2f1e5")
        .style("--color-success-fg", "#1d5a2c")
        .style("--color-warning-bg", "var(--amber-100)")
        .style("--color-warning-fg", "var(--amber-700)")
        .style("--color-danger-bg", "var(--red-100)")
        .style("--color-danger-fg", "var(--red-700)")
        .style("--color-danger", "var(--red-600)")
        .style("--color-info-bg", "var(--blue-100)")
        .style("--color-info-fg", "var(--brand-link)")
        .style("--color-neutral-bg", "#eef2fb")
        .style("--color-neutral-fg", "var(--navy-600)")
        .style("--color-backdrop", "rgb(15 27 61 / 45%)")
        // Page background: blueprint grid (24px / 120px) with cyan and violet glows in the corners.
        .style("--grid-minor", "rgb(47 91 255 / 5%)")
        .style("--grid-major", "rgb(47 91 255 / 10%)")
        .style("--glow-cyan", "rgb(6 182 212 / 20%)")
        .style("--glow-violet", "rgb(124 58 237 / 14%)")
        // Gradient of the primary action
        .style("--gradient-primary", "linear-gradient(135deg, var(--brand-from), var(--brand-to))")
        // Typography
        .style("--font-sans", "Manrope, ui-sans-serif, system-ui, -apple-system, \"Segoe UI\", sans-serif")
        .style("--font-mono", "\"JetBrains Mono\", ui-monospace, SFMono-Regular, Menlo, monospace")
        .style("--font-size-xs", "0.8125rem")
        .style("--font-size-sm", "0.9375rem")
        .style("--font-size-md", "1rem")
        .style("--font-size-lg", "1.125rem")
        .style("--font-size-xl", "1.75rem")
        .style("--font-size-2xl", "clamp(1.75rem, 4vw, 2.125rem)")
        .style("--font-weight-regular", "500")
        .style("--font-weight-medium", "700")
        .style("--font-weight-bold", "800")
        .style("--line-height-tight", "1.2")
        .style("--line-height-base", "1.5")
        // Spacing scale (4px base)
        .style("--space-1", "0.25rem")
        .style("--space-2", "0.5rem")
        .style("--space-3", "0.75rem")
        .style("--space-4", "1rem")
        .style("--space-5", "1.5rem")
        .style("--space-6", "2rem")
        .style("--space-7", "3rem")
        .style("--space-8", "4rem")
        .style("--space-card", "1.75rem")
        // Radii and shadows
        .style("--radius-control", "12px")
        .style("--radius-card", "20px")
        .style("--radius-pill", "999px")
        .style("--shadow-card", "0 12px 32px rgb(47 91 255 / 10%)")
        .style("--shadow-button", "0 8px 20px rgb(47 91 255 / 32%)")
        .style("--shadow-modal", "0 24px 56px rgb(15 27 61 / 24%)")
        // Interactive elements
        .style("--control-height", "3rem")
        .style("--control-height-sm", "2.5rem")
        .style("--control-padding-x", "var(--space-5)")
        .style("--focus-ring", "0 0 0 3px var(--color-focus)")
        .style("--disabled-opacity", "0.55")
        .style("--transition-fast", "120ms ease")
        // Layout
        .style("--sidebar-width", "15rem")
        .style("--content-max-width", "60rem")
    });
}

/// Reset and document defaults.
fn reset() {
    stylesheet!("*, *::before, *::after", {
        .style("box-sizing", "border-box")
    });
    stylesheet!("html", {
        .style(["-webkit-text-size-adjust", "text-size-adjust"], "100%")
    });
    stylesheet!("body", {
        .style("margin", "0")
        .style("min-width", "20rem")
        .style("background-color", "var(--color-bg)")
        .style("background-image", "radial-gradient(520px 380px at 100% 0%, var(--glow-cyan), transparent), radial-gradient(520px 420px at 0% 100%, var(--glow-violet), transparent), linear-gradient(var(--grid-major) 1px, transparent 1px), linear-gradient(90deg, var(--grid-major) 1px, transparent 1px), linear-gradient(var(--grid-minor) 1px, transparent 1px), linear-gradient(90deg, var(--grid-minor) 1px, transparent 1px)")
        .style("background-size", "100% 100%, 100% 100%, 120px 120px, 120px 120px, 24px 24px, 24px 24px")
        .style("background-attachment", "fixed")
        .style("color", "var(--color-text)")
        .style("font-family", "var(--font-sans)")
        .style("font-size", "var(--font-size-md)")
        .style("font-weight", "var(--font-weight-regular)")
        .style("line-height", "var(--line-height-base)")
    });
    stylesheet!("h1, h2, h3, p, ul, dl, dd, figure", {
        .style("margin", "0")
    });
    stylesheet!("ul", {
        .style("padding-left", "var(--space-5)")
    });
    stylesheet!("button, input, select", {
        .style("font", "inherit")
        .style("color", "inherit")
    });
    stylesheet!("button", {
        .style("cursor", "pointer")
    });
    stylesheet!("a", {
        .style("color", "var(--color-link)")
    });
    stylesheet!("table", {
        .style("border-collapse", "collapse")
    });
    stylesheet!("[hidden]", {
        .style_important("display", "none")
    });
    stylesheet!(":focus-visible", {
        .style("outline", "none")
        .style("box-shadow", "var(--focus-ring)")
    });
    stylesheet!(".sr-only", {
        .style("position", "absolute")
        .style("width", "1px")
        .style("height", "1px")
        .style("padding", "0")
        .style("margin", "-1px")
        .style("overflow", "hidden")
        .style("clip", "rect(0, 0, 0, 0)")
        .style("white-space", "nowrap")
        .style("border", "0")
    });
}

/// Application shell: sidebar + (topbar, content).
fn layout() {
    // Application shell: sidebar + (topbar, content). Below 48rem the sidebar becomes
    // a compact header with a wrapping navigation, so no toggle state is needed.
    stylesheet!(".app", {
        .style("display", "grid")
        .style("grid-template-columns", "var(--sidebar-width) minmax(0, 1fr)")
        .style("min-height", "100vh")
    });
    stylesheet!(".skip-link", {
        .style("position", "absolute")
        .style("left", "var(--space-3)")
        .style("top", "var(--space-3)")
        .style("z-index", "30")
        .style("padding", "var(--space-2) var(--space-4)")
        .style("border-radius", "var(--radius-control)")
        .style("background", "var(--color-surface-raised)")
        .style("transform", "translateY(-200%)")
    });
    stylesheet!(".skip-link:focus", {
        .style("transform", "none")
    });
    stylesheet!(".sidebar", {
        .style("position", "sticky")
        .style("top", "0")
        .style("align-self", "start")
        .style("height", "100vh")
        .style("padding", "var(--space-5) var(--space-4)")
        .style("border-right", "1px solid var(--color-border)")
        .style("background", "var(--color-surface-glass)")
    });
    stylesheet!(".brand", {
        .style("margin-bottom", "var(--space-5)")
        .style("padding", "0 var(--space-3)")
        .style("font-size", "var(--font-size-lg)")
        .style("font-weight", "var(--font-weight-bold)")
        .style("letter-spacing", "-0.04em")
    });
    stylesheet!(".nav", {
        .style("display", "flex")
        .style("flex-direction", "column")
        .style("gap", "var(--space-1)")
    });
    stylesheet!(".nav-link", {
        .style("display", "flex")
        .style("align-items", "center")
        .style("min-height", "var(--control-height)")
        .style("padding", "0 var(--space-3)")
        .style("border-radius", "var(--radius-control)")
        .style("color", "var(--color-text-muted)")
        .style("font-size", "var(--font-size-sm)")
        .style("text-decoration", "none")
        .style("transition", "background var(--transition-fast)")
    });
    stylesheet!(".nav-link:hover", {
        .style("background", "var(--color-surface-hover)")
    });
    stylesheet!(".nav-link.active", {
        .style("background", "var(--blue-100)")
        .style("color", "var(--color-text)")
        .style("font-weight", "var(--font-weight-medium)")
    });
    stylesheet!(".app-main", {
        .style("display", "flex")
        .style("flex-direction", "column")
        .style("min-width", "0")
    });
    stylesheet!(".topbar", {
        .style("position", "sticky")
        .style("top", "0")
        .style("z-index", "10")
        .style("display", "flex")
        .style("align-items", "center")
        .style("justify-content", "space-between")
        .style("gap", "var(--space-4)")
        .style("min-height", "3.5rem")
        .style("padding", "var(--space-2) clamp(var(--space-4), 4vw, var(--space-7))")
        .style("border-bottom", "1px solid var(--color-border)")
        .style("background", "var(--color-surface-glass)")
    });
    stylesheet!(".topbar-title", {
        .style("font-weight", "var(--font-weight-medium)")
    });
    stylesheet!(".outlet", {
        .style("flex", "1")
        .style("padding", "var(--space-6) clamp(var(--space-4), 4vw, var(--space-7))")
        .style("outline", "none")
    });
    stylesheet!(".content", {
        .style("display", "flex")
        .style("flex-direction", "column")
        .style("gap", "var(--space-5)")
        .style("max-width", "var(--content-max-width)")
        .style("margin", "0 auto")
    });
    stylesheet!(".stack", {
        .style("display", "flex")
        .style("flex-direction", "column")
        .style("gap", "var(--space-5)")
    });
    stylesheet!(".page-header", {
        .style("display", "flex")
        .style("flex-wrap", "wrap")
        .style("align-items", "center")
        .style("justify-content", "space-between")
        .style("gap", "var(--space-4)")
    });
    stylesheet!(".page-title", {
        .style("font-size", "var(--font-size-2xl)")
        .style("font-weight", "var(--font-weight-bold)")
        .style("line-height", "var(--line-height-tight)")
        .style("letter-spacing", "-0.04em")
    });
    stylesheet!(".page-actions, .form-actions, .empty-actions, .alert-actions", {
        .style("display", "flex")
        .style("flex-wrap", "wrap")
        .style("align-items", "center")
        .style("gap", "var(--space-3)")
    });
    stylesheet!(".filters", {
        .style("display", "flex")
        .style("flex-wrap", "wrap")
        .style("align-items", "end")
        .style("gap", "var(--space-4) var(--space-5)")
    });
    stylesheet!(".filters .field", {
        .style("flex", "1 1 16rem")
        .style("max-width", "24rem")
    });
    stylesheet!(".lead", {
        .style("max-width", "40rem")
        .style("color", "var(--color-text-muted)")
        .style("font-size", "var(--font-size-lg)")
    });
    stylesheet!(".footnote", {
        .style("color", "var(--color-text-muted)")
        .style("font-size", "var(--font-size-xs)")
    });
    stylesheet!(".notices", {
        .style("position", "fixed")
        .style("right", "var(--space-4)")
        .style("bottom", "var(--space-4)")
        .style("z-index", "20")
        .style("display", "flex")
        .style("flex-direction", "column")
        .style("gap", "var(--space-3)")
        .style("width", "min(26rem, calc(100vw - 2 * var(--space-4)))")
    });
    // Wide screens (--bp-lg): roomier sidebar and content.
}

/// Reusable presentation components.
fn components() {
    // Button
    stylesheet!(".btn", {
        .style("display", "inline-flex")
        .style("align-items", "center")
        .style("justify-content", "center")
        .style("gap", "var(--space-2)")
        .style("min-height", "var(--control-height)")
        .style("padding", "0 var(--control-padding-x)")
        .style("border", "1.5px solid transparent")
        .style("border-radius", "var(--radius-control)")
        .style("font-size", "var(--font-size-md)")
        .style("font-weight", "var(--font-weight-medium)")
        .style("text-decoration", "none")
        .style("transition", "background var(--transition-fast), border-color var(--transition-fast), filter var(--transition-fast)")
    });
    stylesheet!(".btn-sm", {
        .style("min-height", "var(--control-height-sm)")
        .style("padding", "0 var(--space-4)")
        .style("font-size", "var(--font-size-sm)")
    });
    stylesheet!(".btn-primary", {
        .style("background", "var(--gradient-primary)")
        .style("color", "var(--color-on-primary)")
        .style("box-shadow", "var(--shadow-button)")
    });
    stylesheet!(".btn-primary:hover", {
        .style("filter", "brightness(0.92)")
    });
    stylesheet!(".btn-secondary", {
        .style("background", "var(--color-surface-raised)")
        .style("border-color", "var(--color-border-strong)")
        .style("color", "var(--color-text)")
    });
    stylesheet!(".btn-secondary:hover", {
        .style("background", "var(--color-surface-hover)")
    });
    stylesheet!(".btn-ghost", {
        .style("background", "transparent")
        .style("color", "var(--color-text)")
    });
    stylesheet!(".btn-ghost:hover", {
        .style("background", "var(--color-surface-hover)")
    });
    stylesheet!(".btn:disabled", {
        .style("opacity", "var(--disabled-opacity)")
        .style("cursor", "not-allowed")
    });
    // Form controls
    stylesheet!(".form", {
        .style("display", "flex")
        .style("flex-direction", "column")
        .style("gap", "var(--space-5)")
        .style("max-width", "32rem")
    });
    // Slots filled by signals take no space while empty.
    stylesheet!(".form > div:empty", {
        .style("display", "none")
    });
    stylesheet!(".field", {
        .style("display", "flex")
        .style("flex-direction", "column")
        .style("gap", "var(--space-1)")
    });
    stylesheet!(".field-label", {
        .style("font-size", "var(--font-size-sm)")
        .style("font-weight", "var(--font-weight-medium)")
    });
    stylesheet!(".field-hint", {
        .style("color", "var(--color-text-muted)")
        .style("font-size", "var(--font-size-xs)")
    });
    stylesheet!(".field-error", {
        .style("color", "var(--color-danger)")
        .style("font-size", "var(--font-size-sm)")
    });
    stylesheet!(".input", {
        .style("width", "100%")
        .style("min-height", "var(--control-height)")
        .style("padding", "0 var(--space-4)")
        .style("border", "1.5px solid var(--color-border-strong)")
        .style("border-radius", "var(--radius-control)")
        .style("background", "var(--color-surface-raised)")
    });
    stylesheet!(".input::placeholder", {
        .style("color", "var(--color-placeholder)")
    });
    stylesheet!(".input:hover", {
        .style("border-color", "var(--color-primary)")
    });
    stylesheet!(".input[aria-invalid=\"true\"]", {
        .style("border-color", "var(--color-danger)")
    });
    stylesheet!(".checkbox", {
        .style("display", "inline-flex")
        .style("align-items", "center")
        .style("gap", "var(--space-2)")
        .style("min-height", "var(--control-height)")
        .style("font-size", "var(--font-size-sm)")
    });
    stylesheet!(".checkbox input", {
        .style("width", "1.125rem")
        .style("height", "1.125rem")
        .style("accent-color", "var(--color-primary)")
    });
    // Card
    stylesheet!(".card", {
        .style("padding", "var(--space-card)")
        .style("border", "1px solid var(--color-border)")
        .style("border-radius", "var(--radius-card)")
        .style("background", "var(--color-surface)")
        .style("box-shadow", "var(--shadow-card)")
    });
    stylesheet!(".card-title", {
        .style("margin-bottom", "var(--space-4)")
        .style("font-size", "var(--font-size-lg)")
        .style("letter-spacing", "-0.02em")
    });
    stylesheet!(".status", {
        .style("display", "inline-flex")
        .style("align-items", "center")
        .style("gap", "var(--space-2)")
        .style("color", "var(--color-text-muted)")
        .style("font-size", "var(--font-size-sm)")
    });
    stylesheet!(".status::before", {
        .style("width", "0.5rem")
        .style("height", "0.5rem")
        .style("border-radius", "50%")
        .style("background", "var(--brand-cyan)")
        .style("box-shadow", "0 0 0 4px rgb(6 182 212 / 22%)")
        .style("content", "\"\"")
    });
    stylesheet!(".details", {
        .style("display", "grid")
        .style("grid-template-columns", "minmax(8rem, 14rem) 1fr")
        .style("gap", "var(--space-3) var(--space-5)")
    });
    stylesheet!(".details dt", {
        .style("color", "var(--color-text-muted)")
        .style("font-size", "var(--font-size-sm)")
    });
    // Badge
    stylesheet!(".badge", {
        .style("display", "inline-block")
        .style("padding", "0.125rem var(--space-3)")
        .style("border-radius", "var(--radius-pill)")
        .style("font-size", "var(--font-size-xs)")
        .style("font-weight", "var(--font-weight-medium)")
        .style("white-space", "nowrap")
    });
    stylesheet!(".badge-neutral", {
        .style("background", "var(--color-neutral-bg)")
        .style("color", "var(--color-neutral-fg)")
    });
    stylesheet!(".badge-success", {
        .style("background", "var(--color-success-bg)")
        .style("color", "var(--color-success-fg)")
    });
    stylesheet!(".badge-warning", {
        .style("background", "var(--color-warning-bg)")
        .style("color", "var(--color-warning-fg)")
    });
    stylesheet!(".badge-danger", {
        .style("background", "var(--color-danger-bg)")
        .style("color", "var(--color-danger-fg)")
    });
    stylesheet!(".badge-info", {
        .style("background", "var(--color-info-bg)")
        .style("color", "var(--color-info-fg)")
    });
    // Alert
    stylesheet!(".alert", {
        .style("display", "flex")
        .style("flex-wrap", "wrap")
        .style("align-items", "flex-start")
        .style("justify-content", "space-between")
        .style("gap", "var(--space-3)")
        .style("padding", "var(--space-4)")
        .style("border-radius", "var(--radius-control)")
        .style("box-shadow", "var(--shadow-card)")
    });
    stylesheet!(".alert-title", {
        .style("font-weight", "var(--font-weight-medium)")
    });
    stylesheet!(".alert-text", {
        .style("font-size", "var(--font-size-sm)")
    });
    stylesheet!(".alert-success", {
        .style("background", "var(--color-success-bg)")
        .style("color", "var(--color-success-fg)")
    });
    stylesheet!(".alert-warning", {
        .style("background", "var(--color-warning-bg)")
        .style("color", "var(--color-warning-fg)")
    });
    stylesheet!(".alert-danger", {
        .style("background", "var(--color-danger-bg)")
        .style("color", "var(--color-danger-fg)")
    });
    stylesheet!(".alert-info", {
        .style("background", "var(--color-info-bg)")
        .style("color", "var(--color-info-fg)")
    });
    stylesheet!(".alert-neutral", {
        .style("background", "var(--color-neutral-bg)")
        .style("color", "var(--color-neutral-fg)")
    });
    // Spinner
    stylesheet!(".spinner", {
        .style("display", "inline-flex")
        .style("align-items", "center")
        .style("gap", "var(--space-3)")
        .style("padding", "var(--space-5) 0")
        .style("color", "var(--color-text-muted)")
    });
    stylesheet!(".spinner-icon", {
        .style("width", "1.25rem")
        .style("height", "1.25rem")
        .style("border", "2px solid var(--color-border-strong)")
        .style("border-top-color", "var(--color-primary)")
        .style("border-radius", "50%")
        .style("animation", "spin 0.8s linear infinite")
    });
    // EmptyState
    stylesheet!(".empty-state", {
        .style("display", "flex")
        .style("flex-direction", "column")
        .style("align-items", "flex-start")
        .style("gap", "var(--space-3)")
        .style("padding", "var(--space-6) var(--space-5)")
        .style("border", "2px dashed var(--color-border-dashed)")
        .style("border-radius", "var(--radius-card)")
        .style("background", "var(--color-surface-soft)")
    });
    stylesheet!(".empty-title", {
        .style("font-size", "var(--font-size-lg)")
    });
    stylesheet!(".empty-text", {
        .style("max-width", "36rem")
        .style("color", "var(--color-text-muted)")
    });
    // Table
    stylesheet!(".table-wrap", {
        .style("overflow-x", "auto")
        .style("border", "1px solid var(--color-border)")
        .style("border-radius", "var(--radius-card)")
        .style("background", "var(--color-surface)")
    });
    stylesheet!(".table", {
        .style("width", "100%")
        .style("font-size", "var(--font-size-sm)")
    });
    stylesheet!(".table th, .table td", {
        .style("padding", "var(--space-3) var(--space-4)")
        .style("text-align", "left")
        .style("vertical-align", "middle")
    });
    stylesheet!(".table th", {
        .style("border-bottom", "1px solid var(--color-border)")
        .style("color", "var(--color-text-muted)")
        .style("font-size", "var(--font-size-xs)")
        .style("font-weight", "var(--font-weight-medium)")
        .style("letter-spacing", "0.04em")
        .style("text-transform", "uppercase")
        .style("white-space", "nowrap")
    });
    stylesheet!(".table tbody tr + tr td", {
        .style("border-top", "1px solid var(--color-border)")
    });
    stylesheet!(".table tbody tr:hover", {
        .style("background", "var(--color-surface-hover)")
    });
    stylesheet!(".table td a", {
        .style("font-weight", "var(--font-weight-medium)")
    });
    // Modal (native <dialog>)
    stylesheet!(".modal", {
        .style("width", "min(32rem, calc(100vw - 2 * var(--space-4)))")
        .style("padding", "var(--space-5)")
        .style("border", "0")
        .style("border-radius", "var(--radius-card)")
        .style("background", "var(--color-surface-raised)")
        .style("color", "var(--color-text)")
        .style("box-shadow", "var(--shadow-modal)")
    });
    stylesheet!(".modal::backdrop", {
        .style("background", "var(--color-backdrop)")
    });
    stylesheet!(".modal > * + *", {
        .style("margin-top", "var(--space-3)")
    });
    stylesheet!(".modal-title", {
        .style("font-size", "var(--font-size-lg)")
    });
    stylesheet!(".modal-actions", {
        .style("display", "flex")
        .style("justify-content", "flex-end")
        .style_important("margin-top", "var(--space-5)")
    });
}

/// At-rules: breakpoints (`--bp-md` = 48rem, `--bp-lg` = 64rem, repeated literally because
/// custom properties cannot be used inside `@media`), the spinner keyframes and the
/// reduced-motion override.
const AT_RULES: &str = r#"
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0.01ms !important;
    transition-duration: 0.01ms !important;
  }
}
@media (min-width: 64rem) {
  .app {
    grid-template-columns: calc(var(--sidebar-width) + var(--space-5)) minmax(0, 1fr);
  }
  .sidebar {
    padding: var(--space-6) var(--space-5);
  }
  .outlet {
    padding-top: var(--space-7);
    padding-bottom: var(--space-7);
  }
}
@media (max-width: 48rem) {
  .app {
    grid-template-columns: minmax(0, 1fr);
  }
  .sidebar {
    position: static;
    height: auto;
    padding: var(--space-3) var(--space-4);
    border-right: 0;
    border-bottom: 1px solid var(--color-border);
  }
  .brand {
    margin-bottom: var(--space-2);
  }
  .nav {
    flex-direction: row;
    flex-wrap: wrap;
  }
  .topbar {
    position: static;
  }
  .outlet {
    padding-top: var(--space-5);
  }
}
@keyframes spin {
  to { transform: rotate(360deg); }
}
@media (max-width: 48rem) {
  .details {
    grid-template-columns: 1fr;
    gap: var(--space-1);
  }
  .details dd {
    margin-bottom: var(--space-3);
  }
}
"#;
