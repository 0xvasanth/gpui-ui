use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::{
    components::{
        badge::{Badge, BadgeVariant},
        spinner::Spinner,
    },
    theme::ActiveTheme,
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Spinner";

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let mut sizes = row();
    for size in [12., 16., 24., 32.] {
        sizes = sizes.child(Spinner::new().size(px(size)));
    }

    let mut colors = row();
    for color in [
        theme.colors.primary,
        theme.colors.muted_foreground,
        theme.colors.destructive,
        theme.colors.chart_2,
    ] {
        colors = colors.child(Spinner::new().size(px(24.)).color(color));
    }

    let pill = div()
        .flex()
        .items_center()
        .gap_2()
        .h(px(36.))
        .px_4()
        .rounded(theme.radius)
        .bg(theme.colors.primary)
        .text_color(theme.colors.primary_foreground)
        .text_sm()
        .opacity(0.5)
        .child(Spinner::new())
        .child("Processing…");

    layout_page(TITLE)
        .child(section("Sizes").child(sizes))
        .child(section("Colors").child(colors))
        .child(
            section("Inline")
                .child(note("It takes the text color of whatever it sits in.", cx))
                .child(
                    row()
                        .child(pill)
                        .child(
                            Badge::new("Syncing")
                                .variant(BadgeVariant::Secondary)
                                .child(Spinner::new().size(px(12.))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_sm()
                                .text_color(theme.colors.muted_foreground)
                                .child(Spinner::new())
                                .child("Loading…"),
                        ),
                ),
        )
        .into_any_element()
}
