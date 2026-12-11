use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::{
    components::{
        avatar::{Avatar, AvatarSize},
        button::{Button, ButtonVariant},
        empty::{Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle},
        icon::IconName,
    },
    theme::ActiveTheme,
};

use crate::layout::{page as layout_page, section};

pub const TITLE: &str = "Empty";

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let frame = || div().flex().w(px(560.)).min_h(px(280.));

    let projects = Empty::new()
        .outline()
        .child(
            EmptyHeader::new()
                .child(EmptyMedia::icon(IconName::Search))
                .child(EmptyTitle::new("No Projects Yet"))
                .child(EmptyDescription::new(
                    "You haven't created any projects yet. Get started by creating your first project.",
                )),
        )
        .child(
            EmptyContent::new().child(
                div()
                    .flex()
                    .gap_2()
                    .child(Button::new("empty-create").label("Create Project"))
                    .child(
                        Button::new("empty-import")
                            .label("Import Project")
                            .variant(ButtonVariant::Outline),
                    ),
            ),
        );

    let user = Empty::new()
        .bg(cx.theme().colors.muted.opacity(0.5))
        .child(
            EmptyHeader::new()
                .child(
                    EmptyMedia::new().child(
                        Avatar::new("empty-user")
                            .name("Leo Rivera")
                            .size(AvatarSize::Lg),
                    ),
                )
                .child(EmptyTitle::new("User Offline"))
                .child(EmptyDescription::new(
                    "This user is currently offline. You can leave a message to notify them.",
                )),
        )
        .child(
            EmptyContent::new().child(
                Button::new("empty-message")
                    .label("Leave Message")
                    .variant(ButtonVariant::Outline),
            ),
        );

    let plain = Empty::new().child(
        EmptyHeader::new()
            .child(EmptyTitle::new("404 - Not Found"))
            .child(EmptyDescription::new(
                "The page you're looking for doesn't exist.",
            )),
    );

    layout_page(TITLE)
        .child(section("Outline, icon media and actions").child(frame().child(projects)))
        .child(section("Background, avatar media").child(frame().child(user)))
        .child(section("Text only").child(frame().child(plain)))
        .into_any_element()
}
