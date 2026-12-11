use gallery::app::{FocusNext, FocusPrev, Gallery, ToggleTheme};
use gpui::{App, Bounds, Focusable, KeyBinding, WindowBounds, WindowOptions, prelude::*, px, size};

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        registry::init(cx);
        cx.bind_keys([
            KeyBinding::new("cmd-shift-t", ToggleTheme, None),
            KeyBinding::new("tab", FocusNext, None),
            KeyBinding::new("shift-tab", FocusPrev, None),
        ]);

        let bounds = Bounds::centered(None, size(px(1000.), px(700.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Gallery".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let gallery = cx.new(Gallery::new);
                gallery.focus_handle(cx).focus(window, cx);
                gallery
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
