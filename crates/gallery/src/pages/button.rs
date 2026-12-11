use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px,
};
use registry::{
    components::button::{Button, ButtonSize, ButtonVariant},
    theme::ActiveTheme,
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Button";

pub fn page(_window: &mut Window, _cx: &mut App) -> AnyElement {
    ButtonPage.into_any_element()
}

const VARIANTS: [(ButtonVariant, &str); 6] = [
    (ButtonVariant::Default, "Default"),
    (ButtonVariant::Secondary, "Secondary"),
    (ButtonVariant::Destructive, "Destructive"),
    (ButtonVariant::Outline, "Outline"),
    (ButtonVariant::Ghost, "Ghost"),
    (ButtonVariant::Link, "Link"),
];

const SIZES: [(ButtonSize, &str); 4] = [
    (ButtonSize::Sm, "sm"),
    (ButtonSize::Default, "default"),
    (ButtonSize::Lg, "lg"),
    (ButtonSize::Icon, "icon"),
];

fn variant_row(variant: ButtonVariant, name: &str, disabled: bool, cx: &App) -> impl IntoElement {
    let mut buttons = row();
    for (size, size_name) in SIZES {
        let label = if size == ButtonSize::Icon { "+" } else { name };
        let id = format!("{name}-{size_name}-{disabled}");
        buttons = buttons.child(
            Button::new(id)
                .label(label)
                .variant(variant)
                .size(size)
                .disabled(disabled),
        );
    }
    div()
        .flex()
        .items_center()
        .gap_4()
        .child(
            div()
                .w(px(100.))
                .text_sm()
                .text_color(cx.theme().colors.muted_foreground)
                .child(name.to_string()),
        )
        .child(buttons)
}

#[derive(IntoElement)]
struct ButtonPage;

impl RenderOnce for ButtonPage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Page-local state survives re-renders while the page is shown.
        let presses = window.use_keyed_state("button-page-presses", cx, |_, _| 0u32);
        let count = *presses.read(cx);

        let mut enabled = section("Variants and sizes");
        let mut disabled = section("Disabled");
        for (variant, name) in VARIANTS {
            enabled = enabled.child(variant_row(variant, name, false, cx));
            disabled = disabled.child(variant_row(variant, name, true, cx));
        }

        let mut keyboard = row();
        for (variant, name) in [
            (ButtonVariant::Default, "Save"),
            (ButtonVariant::Outline, "Cancel"),
            (ButtonVariant::Secondary, "Later"),
        ] {
            let presses = presses.clone();
            keyboard = keyboard.child(Button::new(name).label(name).variant(variant).on_click(
                move |_, _, cx| {
                    presses.update(cx, |n, cx| {
                        *n += 1;
                        cx.notify();
                    });
                },
            ));
        }
        keyboard = keyboard.child(
            Button::new("keyboard-disabled")
                .label("Disabled")
                .disabled(true),
        );

        layout_page(TITLE)
            .child(enabled)
            .child(disabled)
            .child(
                section("Keyboard")
                    .child(note(
                        "Tab moves focus between buttons and draws the ring; Enter or Space presses. Tab skips the disabled one.",
                        cx,
                    ))
                    .child(keyboard)
                    .child(note(SharedString::from(format!("Pressed {count} times")), cx)),
            )
    }
}
