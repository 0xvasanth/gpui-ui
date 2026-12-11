use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::{
    components::{
        button::{Button, ButtonVariant},
        card::{Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle},
    },
    theme::ActiveTheme,
};

use crate::layout::{page as layout_page, row, section};

pub const TITLE: &str = "Card";

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let field = |label: &'static str, value: &'static str| {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_sm().child(label))
            .child(
                div()
                    .h(px(36.))
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(theme.colors.input)
                    .text_sm()
                    .text_color(theme.colors.muted_foreground)
                    .child(value),
            )
    };

    let login = Card::new()
        .w(px(360.))
        .child(
            CardHeader::new()
                .child(CardTitle::new("Login to your account"))
                .child(CardDescription::new(
                    "Enter your email below to login to your account",
                ))
                .action(
                    Button::new("card-signup")
                        .label("Sign Up")
                        .variant(ButtonVariant::Link),
                ),
        )
        .child(
            CardContent::new().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(field("Email", "m@example.com"))
                    .child(field("Password", "••••••••")),
            ),
        )
        .child(
            CardFooter::new()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .child(Button::new("card-login").label("Login")),
                )
                .child(
                    div().w_full().child(
                        Button::new("card-google")
                            .label("Login with Google")
                            .variant(ButtonVariant::Outline),
                    ),
                ),
        );

    let simple = Card::new()
        .w(px(280.))
        .child(
            CardHeader::new()
                .child(CardTitle::new("Notifications"))
                .child(CardDescription::new("You have 3 unread messages.")),
        )
        .child(CardContent::new().child(div().text_sm().child("Content goes here.")));

    let footer_only = Card::new()
        .w(px(280.))
        .child(
            CardContent::new().child(
                div()
                    .text_sm()
                    .child("A card with only content and a footer."),
            ),
        )
        .child(
            CardFooter::new()
                .justify_end()
                .child(
                    Button::new("card-cancel")
                        .label("Cancel")
                        .variant(ButtonVariant::Outline),
                )
                .child(Button::new("card-save").label("Save")),
        );

    layout_page(TITLE)
        .child(section("With header action, content and footer").child(login))
        .child(section("Other layouts").child(row().items_start().child(simple).child(footer_only)))
        .into_any_element()
}
