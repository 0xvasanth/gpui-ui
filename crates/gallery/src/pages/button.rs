use gpui::{AnyElement, App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};
use registry::{
    components::button::{Button, ButtonSize, ButtonVariant},
    theme::ActiveTheme,
};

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

fn row(variant: ButtonVariant, name: &str, disabled: bool, cx: &App) -> impl IntoElement {
    let mut buttons = div().flex().items_center().gap_3();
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
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut page = div().flex().flex_col().gap_4().child(
            div()
                .text_2xl()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("Button"),
        );
        for (variant, name) in VARIANTS {
            page = page.child(row(variant, name, false, cx));
        }
        page = page.child(
            div()
                .text_lg()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("Disabled"),
        );
        for (variant, name) in VARIANTS {
            page = page.child(row(variant, name, true, cx));
        }
        page
    }
}

pub const TITLE: &str = "Button";

pub fn page(_window: &mut Window, _cx: &mut App) -> AnyElement {
    ButtonPage.into_any_element()
}
