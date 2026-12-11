use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::{components::aspect_ratio::AspectRatio, theme::ActiveTheme};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Aspect Ratio";

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let tile = |label: &'static str| {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.radius_lg)
            .bg(theme.colors.muted)
            .text_color(theme.colors.muted_foreground)
            .text_sm()
            .child(label)
    };

    let mut ratios = row().items_start();
    for (ratio, label) in [
        (16. / 9., "16 / 9"),
        (4. / 3., "4 / 3"),
        (1., "1 / 1"),
        (9. / 16., "9 / 16"),
    ] {
        ratios = ratios.child(AspectRatio::new(ratio).w(px(160.)).child(tile(label)));
    }

    layout_page(TITLE)
        .child(
            section("16 / 9, full width")
                .child(note("Resize the window: the height follows the width.", cx))
                .child(
                    div()
                        .w(px(480.))
                        .child(AspectRatio::new(16. / 9.).child(tile("16 / 9"))),
                ),
        )
        .child(section("Common ratios at 160px wide").child(ratios))
        .into_any_element()
}
