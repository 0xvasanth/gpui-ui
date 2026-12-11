use gpui::{AnyElement, App, FontWeight, IntoElement, ParentElement, Styled, Window, div, px};
use registry::{components::separator::Separator, theme::ActiveTheme};

use crate::layout::{page as layout_page, section};

pub const TITLE: &str = "Separator";

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let muted = cx.theme().colors.muted_foreground;
    let links = ["Blog", "Docs", "Source"];
    let mut row = div().flex().items_center().gap_4().h(px(20.)).text_sm();
    for (i, link) in links.iter().enumerate() {
        if i > 0 {
            row = row.child(Separator::vertical());
        }
        row = row.child(*link);
    }

    layout_page(TITLE)
        .child(
            section("Horizontal and vertical").child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(360.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Radix Primitives"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child("An open-source UI component library."),
                            ),
                    )
                    .child(div().my_4().child(Separator::new()))
                    .child(row),
            ),
        )
        .into_any_element()
}
