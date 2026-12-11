use gpui::{AnyElement, App, IntoElement, ParentElement, Window};
use registry::components::avatar::{Avatar, AvatarGroup, AvatarSize};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Avatar";

const PHOTO: &str = "https://github.com/shadcn.png";

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let mut sizes = row();
    for size in [AvatarSize::Sm, AvatarSize::Default, AvatarSize::Lg] {
        sizes = sizes.child(Avatar::new().src(PHOTO).name("Shad CN").size(size));
    }
    let mut fallbacks = row();
    for size in [AvatarSize::Sm, AvatarSize::Default, AvatarSize::Lg] {
        fallbacks = fallbacks.child(Avatar::new().name("Ada Lovelace").size(size));
    }

    layout_page(TITLE)
        .child(
            section("Image and sizes")
                .child(note(
                    "Loaded from the network; the initials show until it arrives.",
                    cx,
                ))
                .child(sizes),
        )
        .child(section("Fallback (no image)").child(fallbacks))
        .child(
            section("Broken image")
                .child(note("The image fails to load, so the fallback stays.", cx))
                .child(
                    row()
                        .child(
                            Avatar::new()
                                .src("/no/such/avatar.png")
                                .name("Grace Hopper"),
                        )
                        .child(
                            Avatar::new()
                                .src("https://invalid.invalid/avatar.png")
                                .fallback("??"),
                        ),
                ),
        )
        .child(
            section("Group").child(
                row()
                    .child(
                        AvatarGroup::new()
                            .child(Avatar::new().src(PHOTO).name("Shad CN"))
                            .child(Avatar::new().name("Ada Lovelace"))
                            .child(Avatar::new().name("Grace Hopper"))
                            .count(3),
                    )
                    .child(
                        AvatarGroup::new()
                            .size(AvatarSize::Lg)
                            .child(Avatar::new().name("Alan Turing").size(AvatarSize::Lg))
                            .child(Avatar::new().name("Edsger Dijkstra").size(AvatarSize::Lg))
                            .count(12),
                    ),
            ),
        )
        .into_any_element()
}
