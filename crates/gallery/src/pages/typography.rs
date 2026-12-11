use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::components::typography::{List, Typography};

use crate::layout::{page as layout_page, section};

pub const TITLE: &str = "Typography";

pub fn page(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let column = || div().flex().flex_col().gap_4().max_w(px(640.));
    layout_page(TITLE)
        .child(
            section("Headings").child(
                column()
                    .child(Typography::h1("Taxing Laughter: The Joke Tax Chronicles"))
                    .child(Typography::h2("The People of the Kingdom"))
                    .child(Typography::h3("The Joke Tax"))
                    .child(Typography::h4("People stopped telling jokes")),
            ),
        )
        .child(
            section("Body").child(
                column()
                    .child(Typography::lead(
                        "A modal dialog that interrupts the user with important content and expects a response.",
                    ))
                    .child(Typography::p(
                        "The king, seeing how much happier his subjects were, realized the error of his ways and repealed the joke tax.",
                    ))
                    .child(Typography::large("Are you absolutely sure?"))
                    .child(Typography::small("Email address"))
                    .child(Typography::muted("Enter your email address.")),
            ),
        )
        .child(
            section("Blockquote, code and list").child(
                column()
                    .child(Typography::blockquote(
                        "\"After all,\" he said, \"everyone enjoys a good joke, so it's only fair that they should pay for the privilege.\"",
                    ))
                    .child(Typography::inline_code("@radix-ui/react-alert-dialog"))
                    .child(List::new([
                        "1st level of puns: 5 gold coins",
                        "2nd level of jokes: 10 gold coins",
                        "3rd level of one-liners: 20 gold coins",
                    ])),
            ),
        )
        .into_any_element()
}
