pub mod components;
pub mod theme;

use gpui::App;

pub fn init(cx: &mut App) {
    crate::theme::init(cx);
}
