use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::{
    components::icon::{Icon, IconName},
    theme::ActiveTheme,
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Icon";

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let colors = cx.theme().colors;

    let mut all = div().flex().flex_wrap().gap_4();
    for name in IconName::ALL {
        all = all.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .w(px(96.))
                .p_3()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(colors.border)
                .child(Icon::new(name).size(px(24.)))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(name.name()),
                ),
        );
    }

    let mut sizes = row();
    for size in [12., 16., 20., 24., 32., 48.] {
        sizes = sizes.child(Icon::new(IconName::Search).size(px(size)));
    }

    let mut colored = row();
    for color in [
        colors.foreground,
        colors.muted_foreground,
        colors.primary,
        colors.destructive,
        colors.chart_1,
        colors.chart_2,
    ] {
        colored = colored.child(Icon::new(IconName::Check).size(px(24.)).color(color));
    }

    layout_page(TITLE)
        .child(
            section("All icons")
                .child(note(
                    "Drawn with GPUI paths on a 24-unit grid; no asset files.",
                    cx,
                ))
                .child(all),
        )
        .child(section("Sizes").child(sizes))
        .child(
            section("Color")
                .child(note(
                    "Without .color() an icon uses the text color around it.",
                    cx,
                ))
                .child(
                    row()
                        .text_color(colors.destructive)
                        .child(Icon::new(IconName::X))
                        .child("Inherits the destructive text color"),
                )
                .child(colored),
        )
        .into_any_element()
}
