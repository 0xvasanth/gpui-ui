//! Building blocks shared by gallery pages, so every page has the same
//! headings and spacing. Pages use these; they don't need to change them.

use gpui::{App, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, div};
use registry::theme::ActiveTheme;

/// The page: a column with the component's name as its heading.
pub fn page(title: impl Into<SharedString>) -> Div {
    div().flex().flex_col().gap_6().child(
        div()
            .text_2xl()
            .font_weight(FontWeight::SEMIBOLD)
            .child(title.into()),
    )
}

/// A titled group of examples (a variant, a state, a use case).
pub fn section(title: impl Into<SharedString>) -> Div {
    div().flex().flex_col().gap_3().child(
        div()
            .text_lg()
            .font_weight(FontWeight::SEMIBOLD)
            .child(title.into()),
    )
}

/// A row of examples.
pub fn row() -> Div {
    div().flex().flex_wrap().items_center().gap_3()
}

/// A short explanation in muted text, e.g. what to try with the keyboard.
pub fn note(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_sm()
        .text_color(cx.theme().colors.muted_foreground)
        .child(text.into())
}
