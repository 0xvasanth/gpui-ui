use gpui::{AnyElement, App, IntoElement, ParentElement, SharedString, Window};
use registry::components::avatar::{Avatar, AvatarGroup, AvatarSize};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Avatar";

const PHOTO: &str = "https://github.com/shadcn.png";

const SIZES: [(AvatarSize, &str); 3] = [
    (AvatarSize::Sm, "sm"),
    (AvatarSize::Default, "default"),
    (AvatarSize::Lg, "lg"),
];

pub fn page(_window: &mut Window, cx: &mut App) -> AnyElement {
    let id = |s: String| SharedString::from(s);
    let mut sizes = row();
    let mut fallbacks = row();
    for (size, name) in SIZES {
        sizes = sizes.child(
            Avatar::new(id(format!("avatar-photo-{name}")))
                .src(PHOTO)
                .name("Shad CN")
                .size(size),
        );
        fallbacks = fallbacks.child(
            Avatar::new(id(format!("avatar-fallback-{name}")))
                .name("Ada Lovelace")
                .size(size),
        );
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
                            Avatar::new("avatar-missing-file")
                                .src("/no/such/avatar.png")
                                .name("Grace Hopper"),
                        )
                        .child(
                            Avatar::new("avatar-bad-host")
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
                            .child(Avatar::new("avatar-group-shad").src(PHOTO).name("Shad CN"))
                            .child(Avatar::new("avatar-group-ada").name("Ada Lovelace"))
                            .child(Avatar::new("avatar-group-grace").name("Grace Hopper"))
                            .count(3),
                    )
                    .child(
                        AvatarGroup::new()
                            .size(AvatarSize::Lg)
                            .child(
                                Avatar::new("avatar-group-alan")
                                    .name("Alan Turing")
                                    .size(AvatarSize::Lg),
                            )
                            .child(
                                Avatar::new("avatar-group-edsger")
                                    .name("Edsger Dijkstra")
                                    .size(AvatarSize::Lg),
                            )
                            .count(12),
                    ),
            ),
        )
        .into_any_element()
}
