use gpui::{AnyElement, App, IntoElement, ParentElement, SharedString, Styled, Window, div, px};
use registry::{
    components::{
        avatar::Avatar,
        badge::{Badge, BadgeVariant},
        button::{Button, ButtonSize, ButtonVariant},
        icon::{Icon, IconName},
        item::{
            Item, ItemActions, ItemContent, ItemDescription, ItemFooter, ItemGroup, ItemHeader,
            ItemMedia, ItemSeparator, ItemSize, ItemTitle, ItemVariant,
        },
    },
    theme::ActiveTheme,
};

use crate::layout::{note, page as layout_page, section};

pub const TITLE: &str = "Item";

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let opened = window.use_keyed_state("item-page-opened", cx, |_, _| None::<SharedString>);
    let last = opened.read(cx).clone();
    let column = || div().flex().flex_col().gap_4().w(px(480.));

    let mut variants = column();
    for (variant, name) in [
        (ItemVariant::Default, "Default"),
        (ItemVariant::Outline, "Outline"),
        (ItemVariant::Muted, "Muted"),
    ] {
        variants = variants.child(
            Item::new()
                .variant(variant)
                .child(
                    ItemContent::new()
                        .child(ItemTitle::new(format!("{name} variant")))
                        .child(ItemDescription::new(
                            "A simple item with title and description.",
                        )),
                )
                .child(
                    ItemActions::new().child(
                        Button::new(SharedString::from(format!("item-action-{name}")))
                            .label("Action")
                            .size(ButtonSize::Sm)
                            .variant(ButtonVariant::Outline),
                    ),
                ),
        );
    }

    let sizes = column()
        .child(
            Item::new()
                .variant(ItemVariant::Outline)
                .child(ItemMedia::icon(IconName::Check))
                .child(ItemContent::new().child(ItemTitle::new("Your profile has been verified.")))
                .child(ItemActions::new().child(Icon::new(IconName::ChevronRight))),
        )
        .child(
            Item::new()
                .variant(ItemVariant::Outline)
                .size(ItemSize::Sm)
                .child(ItemMedia::icon(IconName::Check))
                .child(ItemContent::new().child(ItemTitle::new("Small size")))
                .child(ItemActions::new().child(Icon::new(IconName::ChevronRight))),
        );

    let people: [&'static str; 3] = ["Shad CN", "Max Leiter", "Evil Rabbit"];
    let mut group = ItemGroup::new().w(px(480.));
    for (i, person) in people.into_iter().enumerate() {
        if i > 0 {
            group = group.child(ItemSeparator::new());
        }
        let opened = opened.clone();
        group = group.child(
            Item::new()
                .on_click(
                    SharedString::from(format!("item-person-{i}")),
                    move |_, _, cx| {
                        opened.update(cx, |o, cx| {
                            *o = Some(person.into());
                            cx.notify();
                        })
                    },
                )
                .child(ItemMedia::new().child(
                    Avatar::new(SharedString::from(format!("item-avatar-{i}"))).name(person),
                ))
                .child(
                    ItemContent::new()
                        .child(
                            ItemTitle::new(person)
                                .child(Badge::new("Pro").variant(BadgeVariant::Secondary)),
                        )
                        .child(ItemDescription::new(format!(
                            "{}@example.com",
                            person.to_lowercase().replace(' ', ".")
                        ))),
                )
                .child(ItemActions::new().child(Icon::new(IconName::ChevronRight))),
        );
    }

    let theme = cx.theme();
    let with_header = Item::new()
        .variant(ItemVariant::Outline)
        .w(px(240.))
        .child(
            ItemHeader::new().child(
                div()
                    .w_full()
                    .h(px(120.))
                    .rounded(theme.radius_sm)
                    .bg(theme.colors.muted),
            ),
        )
        .child(
            ItemContent::new()
                .child(ItemTitle::new("v0-1.5-sm"))
                .child(ItemDescription::new("Everyday tasks and UI generation.")),
        )
        .child(
            ItemFooter::new()
                .child(note("Updated 2 days ago", cx))
                .child(note("Free", cx)),
        );

    layout_page(TITLE)
        .child(section("Variants").child(variants))
        .child(section("Icon media and sizes").child(sizes))
        .child(
            section("Group of link items")
                .child(note(
                    "Each row is a link: Tab focuses it, Enter or Space opens it.",
                    cx,
                ))
                .child(group)
                .child(note(
                    match last {
                        Some(name) => format!("Opened {name}"),
                        None => "Nothing opened yet".into(),
                    },
                    cx,
                )),
        )
        .child(section("Header and footer").child(with_header))
        .into_any_element()
}
