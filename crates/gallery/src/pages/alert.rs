use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::components::{
    alert::{Alert, AlertVariant},
    icon::IconName,
};

use crate::layout::{page as layout_page, section};

pub const TITLE: &str = "Alert";

pub fn page(_window: &mut Window, _cx: &mut App) -> AnyElement {
    let column = || div().flex().flex_col().gap_4().w(px(480.));
    layout_page(TITLE)
        .child(
            section("Default").child(
                column()
                    .child(
                        Alert::new()
                            .icon(IconName::Check)
                            .title("Success! Your changes have been saved")
                            .description("This is an alert with icon, title and description."),
                    )
                    .child(
                        Alert::new()
                            .icon(IconName::Search)
                            .title("This alert has a title and an icon. No description."),
                    )
                    .child(
                        Alert::new()
                            .title("No icon")
                            .description("Without an icon the text starts at the edge."),
                    ),
            ),
        )
        .child(
            section("Destructive").child(
                column().child(
                    Alert::new()
                        .variant(AlertVariant::Destructive)
                        .icon(IconName::X)
                        .title("Unable to process your payment.")
                        .description("Please verify your billing information and try again.")
                        .child(div().child("• Check your card details"))
                        .child(div().child("• Ensure sufficient funds"))
                        .child(div().child("• Verify billing address")),
                ),
            ),
        )
        .into_any_element()
}
