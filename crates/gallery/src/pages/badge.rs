use gpui::{AnyElement, App, IntoElement, ParentElement, SharedString, Window, px};
use registry::components::{
    badge::{Badge, BadgeVariant},
    icon::{Icon, IconName},
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Badge";

const VARIANTS: [(BadgeVariant, &str); 4] = [
    (BadgeVariant::Default, "Default"),
    (BadgeVariant::Secondary, "Secondary"),
    (BadgeVariant::Destructive, "Destructive"),
    (BadgeVariant::Outline, "Outline"),
];

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let clicks = window.use_keyed_state("badge-page-clicks", cx, |_, _| 0u32);
    let count = *clicks.read(cx);

    let mut variants = row();
    let mut with_icon = row();
    let mut links = row();
    for (variant, name) in VARIANTS {
        variants = variants.child(Badge::new(name).variant(variant));
        with_icon = with_icon.child(
            Badge::new(name)
                .variant(variant)
                .child(Icon::new(IconName::Check).size(px(12.))),
        );
        let clicks = clicks.clone();
        links = links.child(Badge::new(name).variant(variant).on_click(
            SharedString::from(format!("badge-link-{name}")),
            move |_, _, cx| {
                clicks.update(cx, |n, cx| {
                    *n += 1;
                    cx.notify();
                })
            },
        ));
    }

    layout_page(TITLE)
        .child(section("Variants").child(variants))
        .child(section("With an icon").child(with_icon))
        .child(
            section("Clickable (link badges)")
                .child(note(
                    "Tab to focus a badge; Enter or Space activates it. Hover tints it.",
                    cx,
                ))
                .child(links)
                .child(note(format!("Clicked {count} times"), cx)),
        )
        .into_any_element()
}
