use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement, IntoElement, ParentElement, Styled, Window,
    div, px,
};
use registry::{
    components::{focus_ring::FocusRing, label::Label},
    theme::ActiveTheme,
};

use crate::layout::{note, page as layout_page, section};

pub const TITLE: &str = "Label";

/// A focusable stand-in for an input, until the input component exists.
fn field(id: &'static str, focus: &FocusHandle, disabled: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let field = div()
        .id(id)
        .w(px(240.))
        .h(px(36.))
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.colors.input);
    if disabled {
        field.opacity(0.5)
    } else {
        field.track_focus(focus).focus_ring(theme)
    }
}

fn focus_handle(key: &'static str, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(key, cx, |_, cx| cx.focus_handle().tab_stop(true))
        .read(cx)
        .clone()
}

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let email = focus_handle("label-page-email", window, cx);
    let name = focus_handle("label-page-name", window, cx);
    let destructive = cx.theme().colors.destructive;

    layout_page(TITLE)
        .child(
            section("With a control")
                .child(note("Click the label to focus its field.", cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(Label::new("email-label", "Email").for_focus(&email))
                        .child(field("email-field", &email, false, cx)),
                ),
        )
        .child(
            section("With extra content").child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        Label::new("name-label", "Name")
                            .for_focus(&name)
                            .child(div().text_color(destructive).child("*")),
                    )
                    .child(field("name-field", &name, false, cx)),
            ),
        )
        .child(
            section("Disabled").child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(Label::new("disabled-label", "Username").disabled(true))
                    .child(field("disabled-field", &name, true, cx)),
            ),
        )
        .into_any_element()
}
