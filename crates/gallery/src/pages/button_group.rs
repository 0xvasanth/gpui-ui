use gpui::{AnyElement, App, IntoElement, ParentElement, SharedString, Styled, Window, div, px};
use registry::{
    components::{
        button::{Button, ButtonSize, ButtonVariant},
        button_group::{ButtonGroup, GroupButton},
        direction::{ActiveDirection, Direction, set_direction},
        icon::{Icon, IconName},
    },
    theme::ActiveTheme,
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Button Group";

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let count = window.use_keyed_state("button-group-page-count", cx, |_, _| 1i32);
    let value = *count.read(cx);
    let step = |delta: i32| {
        let count = count.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            count.update(cx, |n, cx| {
                *n += delta;
                cx.notify();
            })
        }
    };

    let mut variants = div().flex().flex_col().gap_3();
    for (variant, name) in [
        (ButtonVariant::Outline, "outline"),
        (ButtonVariant::Secondary, "secondary"),
        (ButtonVariant::Default, "default"),
    ] {
        let id = |part: &str| SharedString::from(format!("bg-{name}-{part}"));
        let mut group = ButtonGroup::new().button(
            GroupButton::new(id("archive"))
                .label("Archive")
                .variant(variant),
        );
        if variant != ButtonVariant::Outline {
            group = group.separator();
        }
        group = group.button(
            GroupButton::new(id("report"))
                .label("Report")
                .variant(variant),
        );
        if variant != ButtonVariant::Outline {
            group = group.separator();
        }
        variants = variants.child(
            group.button(
                GroupButton::new(id("snooze"))
                    .label("Snooze")
                    .variant(variant),
            ),
        );
    }

    let mut sizes = div().flex().flex_col().gap_3();
    for (size, name) in [
        (ButtonSize::Sm, "sm"),
        (ButtonSize::Default, "default"),
        (ButtonSize::Lg, "lg"),
    ] {
        let mut group = ButtonGroup::new();
        for label in ["Small", "Button", "Group"] {
            group = group.button(
                GroupButton::new(SharedString::from(format!("bg-size-{name}-{label}")))
                    .label(label)
                    .size(size),
            );
        }
        sizes = sizes.child(group);
    }

    let counter = ButtonGroup::new()
        .button(
            GroupButton::new("bg-minus")
                .size(ButtonSize::Icon)
                .disabled(value <= 0)
                .child(Icon::new(IconName::Minus))
                .on_click(step(-1)),
        )
        .text(format!("{value}"))
        .button(
            GroupButton::new("bg-plus")
                .size(ButtonSize::Icon)
                .child(Icon::new(IconName::Plus))
                .on_click(step(1)),
        );

    let theme = cx.theme();
    let url = ButtonGroup::new().text("https://").child(
        div()
            .flex()
            .items_center()
            .h(px(36.))
            .w(px(200.))
            .px_3()
            .border_1()
            .border_l_0()
            .border_color(theme.colors.input)
            .rounded_r(theme.radius)
            .text_sm()
            .text_color(theme.colors.muted_foreground)
            .child("example.com"),
    );

    let vertical = ButtonGroup::new()
        .vertical()
        .button(
            GroupButton::new("bg-v-up")
                .size(ButtonSize::Icon)
                .child(Icon::new(IconName::ChevronUp)),
        )
        .button(
            GroupButton::new("bg-v-mid")
                .size(ButtonSize::Icon)
                .child(Icon::new(IconName::Dot)),
        )
        .button(
            GroupButton::new("bg-v-down")
                .size(ButtonSize::Icon)
                .child(Icon::new(IconName::ChevronDown)),
        );

    let pagination = ButtonGroup::new()
        .button(
            GroupButton::new("bg-prev")
                .child(Icon::new(IconName::ChevronLeft))
                .label("Previous"),
        )
        .button(GroupButton::new("bg-1").label("1"))
        .button(GroupButton::new("bg-2").label("2"))
        .button(
            GroupButton::new("bg-next")
                .label("Next")
                .child(Icon::new(IconName::ChevronRight)),
        );

    let rtl = cx.direction().is_rtl();
    let flip = Button::new("bg-direction")
        .label(if rtl {
            "Switch to LTR"
        } else {
            "Switch to RTL"
        })
        .size(ButtonSize::Sm)
        .variant(ButtonVariant::Ghost)
        .on_click(move |_, _, cx| {
            set_direction(if rtl { Direction::Ltr } else { Direction::Rtl }, cx)
        });

    layout_page(TITLE)
        .child(section("Variants").child(variants))
        .child(section("Sizes").child(sizes))
        .child(
            section("With text and a disabled button")
                .child(note(
                    "Tab moves through the enabled buttons; Enter or Space presses.",
                    cx,
                ))
                .child(row().child(counter).child(url)),
        )
        .child(section("Vertical").child(vertical))
        .child(
            section("Direction")
                .child(note(
                    "In RTL the first segment sits on the right and takes the right-hand corners.",
                    cx,
                ))
                .child(row().child(pagination).child(flip)),
        )
        .into_any_element()
}
