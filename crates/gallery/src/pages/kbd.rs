use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window};
use registry::components::kbd::{Kbd, KbdGroup};

use crate::app::ToggleTheme;
use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Kbd";

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let mut keys = row();
    for key in ["⌘", "⇧", "⌥", "⌃", "Esc", "Tab", "Enter", "A"] {
        keys = keys.child(Kbd::new(key));
    }

    let mut shortcuts = section("Shortcuts").child(note(
        "Parsed from GPUI keystrokes and shown the way this platform writes them.",
        cx,
    ));
    for source in [
        "cmd-k",
        "cmd-shift-p",
        "ctrl-alt-delete",
        "alt-up",
        "escape",
    ] {
        if let Some(group) = KbdGroup::parse(source, cx) {
            shortcuts =
                shortcuts.child(row().child(group).child(note(format!("\"{source}\""), cx)));
        }
    }

    let bound = KbdGroup::for_action(&ToggleTheme, window, cx);

    layout_page(TITLE)
        .child(section("Keys").child(keys))
        .child(shortcuts)
        .child(
            section("From a key binding")
                .child(note(
                    "KbdGroup::for_action reads the binding, so it can't drift from the keymap.",
                    cx,
                ))
                .child(row().child("Toggle theme").children(bound)),
        )
        .child(
            section("In text").child(
                row()
                    .text_sm()
                    .child("Press")
                    .child(KbdGroup::new(["⌘", "K"]))
                    .child("to search."),
            ),
        )
        .into_any_element()
}
