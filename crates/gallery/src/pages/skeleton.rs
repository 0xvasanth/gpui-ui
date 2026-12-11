use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::components::skeleton::Skeleton;

use crate::layout::{page as layout_page, section};

pub const TITLE: &str = "Skeleton";

pub fn page(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let profile = div()
        .flex()
        .items_center()
        .gap_4()
        .child(Skeleton::new().size(px(48.)).rounded_full())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Skeleton::new().h(px(16.)).w(px(250.)))
                .child(Skeleton::new().h(px(16.)).w(px(200.))),
        );

    let card = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(Skeleton::new().h(px(125.)).w(px(250.)).rounded_xl())
        .child(Skeleton::new().h(px(16.)).w(px(250.)))
        .child(Skeleton::new().h(px(16.)).w(px(200.)));

    layout_page(TITLE)
        .child(section("Profile").child(profile))
        .child(section("Card").child(card))
        .into_any_element()
}
