use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::{
    components::{
        button::{Button, ButtonVariant},
        direction::{ActiveDirection, Direction, DirectionalRow, set_direction},
    },
    theme::ActiveTheme,
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Direction";

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let current = cx.direction();
    let theme = cx.theme();

    let mut toggle = row();
    for (direction, name) in [(Direction::Ltr, "LTR"), (Direction::Rtl, "RTL")] {
        toggle = toggle.child(
            Button::new(name)
                .label(name)
                .variant(if direction == current {
                    ButtonVariant::Default
                } else {
                    ButtonVariant::Outline
                })
                .on_click(move |_, _, cx| set_direction(direction, cx)),
        );
    }

    let mut demo = div().flex().gap_2().row_direction(current);
    for step in ["1 Start", "2", "3", "4 End"] {
        demo = demo.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(px(40.))
                .px_4()
                .rounded(theme.radius)
                .bg(theme.colors.muted)
                .text_sm()
                .child(step),
        );
    }

    layout_page(TITLE)
        .child(
            section("App direction")
                .child(note(
                    "Sets the Direction global for the whole app. Breadcrumb, Pagination and Button Group mirror in RTL; switch pages to see them.",
                    cx,
                ))
                .child(toggle)
                .child(note(format!("cx.direction() is {current:?}"), cx)),
        )
        .child(
            section("A row that follows it")
                .child(note("div().flex().row_direction(cx.direction())", cx))
                .child(demo),
        )
        .into_any_element()
}
