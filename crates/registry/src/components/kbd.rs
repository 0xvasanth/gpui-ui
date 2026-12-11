//! Keyboard keys as keycaps (shadcn `Kbd` and `KbdGroup`).
//!
//! `Kbd` is one key. `KbdGroup` is a shortcut: build it from your own
//! labels, from a keystroke string (`KbdGroup::parse("cmd-k", cx)`), or
//! from whatever key is bound to an action (`KbdGroup::for_action`), so a
//! menu or tooltip always shows the real binding. Modifiers follow the
//! platform: `⇧⌘P` on macOS, `Ctrl Shift P` elsewhere.

use gpui::{
    Action, App, FontWeight, IntoElement, Keystroke, OperatingSystem, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, px,
};

use crate::theme::ActiveTheme;

/// One key.
#[derive(IntoElement)]
pub struct Kbd {
    key: SharedString,
}

impl Kbd {
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self { key: key.into() }
    }
}

impl RenderOnce for Kbd {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(20.))
            .min_w(px(20.))
            .px_1()
            .rounded(theme.radius_sm)
            .bg(theme.colors.muted)
            .text_color(theme.colors.muted_foreground)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .child(self.key)
    }
}

/// Several keys pressed together, e.g. a shortcut.
#[derive(IntoElement)]
pub struct KbdGroup {
    keys: Vec<SharedString>,
}

impl KbdGroup {
    pub fn new(keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        Self {
            keys: keys.into_iter().map(Into::into).collect(),
        }
    }

    /// The labels of `keystroke` on `os`.
    pub fn keystroke(keystroke: &Keystroke, os: OperatingSystem) -> Self {
        Self {
            keys: key_labels(keystroke, os),
        }
    }

    /// Parses a GPUI keystroke such as `"cmd-shift-p"` for the running
    /// platform. `None` if it doesn't parse.
    pub fn parse(source: &str, cx: &App) -> Option<Self> {
        let os = cx.platform_info().os;
        let keystroke = Keystroke::parse_with_os(source, os).ok()?;
        Some(Self::keystroke(&keystroke, os))
    }

    /// The keys bound to `action` where focus is now (the highest-precedence
    /// binding; every keystroke of a multi-key sequence). `None` if the
    /// action has no binding.
    pub fn for_action(action: &dyn Action, window: &Window, cx: &App) -> Option<Self> {
        let os = cx.platform_info().os;
        let binding = window.highest_precedence_binding_for_action(action)?;
        let keys = binding
            .keystrokes()
            .iter()
            .flat_map(|k| key_labels(k.inner(), os))
            .collect();
        Some(Self { keys })
    }

    pub fn keys(&self) -> &[SharedString] {
        &self.keys
    }
}

impl RenderOnce for KbdGroup {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_1()
            .children(self.keys.into_iter().map(Kbd::new))
    }
}

/// Keycap labels for `keystroke` on `os`: modifiers first, then the key.
/// macOS uses symbols in Apple's order (⌃ ⌥ ⇧ ⌘); other platforms spell
/// modifiers out (Ctrl, Alt, Shift, Super or Win).
pub fn key_labels(keystroke: &Keystroke, os: OperatingSystem) -> Vec<SharedString> {
    let m = &keystroke.modifiers;
    let held = [
        (m.function, "function"),
        (m.control, "control"),
        (m.alt, "alt"),
        (m.shift, "shift"),
        (m.platform, "platform"),
    ];
    let mut labels: Vec<SharedString> = held
        .into_iter()
        .filter(|(on, _)| *on)
        .filter_map(|(_, name)| modifier_label(name, os))
        .map(SharedString::from)
        .collect();
    // GPUI parses a lone modifier ("shift") as that modifier's key name.
    let key = modifier_label(&keystroke.key, os)
        .map(str::to_string)
        .unwrap_or_else(|| key_label(&keystroke.key, os == OperatingSystem::Mac));
    labels.push(key.into());
    labels
}

/// The keycap for a modifier, by GPUI's key name for it.
fn modifier_label(name: &str, os: OperatingSystem) -> Option<&'static str> {
    let mac = os == OperatingSystem::Mac;
    Some(match name {
        "function" => "Fn",
        "control" if mac => "⌃",
        "control" => "Ctrl",
        "alt" if mac => "⌥",
        "alt" => "Alt",
        "shift" if mac => "⇧",
        "shift" => "Shift",
        "platform" if mac => "⌘",
        "platform" if os == OperatingSystem::Windows => "Win",
        "platform" => "Super",
        _ => return None,
    })
}

/// The keycap for one (non-modifier) key.
fn key_label(key: &str, mac: bool) -> String {
    let named = match key {
        "enter" if mac => "↵",
        "enter" => "Enter",
        "backspace" if mac => "⌫",
        "backspace" => "Backspace",
        "delete" if mac => "⌦",
        "delete" => "Del",
        "tab" if mac => "⇥",
        "tab" => "Tab",
        "escape" => "Esc",
        "space" => "Space",
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PgUp",
        "pagedown" => "PgDn",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_string();
    }
    // Letters and F-keys in capitals ("p" -> "P", "f12" -> "F12");
    // punctuation as is.
    let mut chars = key.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, FocusHandle, InteractiveElement, KeyBinding, Keystroke, Render,
        TestAppContext, VisualTestContext, actions, div,
    };

    fn labels(source: &str, os: OperatingSystem) -> Vec<String> {
        let keystroke = Keystroke::parse_with_os(source, os).unwrap();
        key_labels(&keystroke, os)
            .into_iter()
            .map(|l| l.to_string())
            .collect()
    }

    #[test]
    fn mac_uses_symbols_in_apple_modifier_order() {
        let mac = OperatingSystem::Mac;
        assert_eq!(labels("cmd-shift-p", mac), ["⇧", "⌘", "P"]);
        assert_eq!(
            labels("ctrl-alt-shift-cmd-k", mac),
            ["⌃", "⌥", "⇧", "⌘", "K"]
        );
        assert_eq!(labels("cmd-enter", mac), ["⌘", "↵"]);
        assert_eq!(labels("backspace", mac), ["⌫"]);
    }

    #[test]
    fn other_platforms_spell_modifiers_out() {
        let linux = OperatingSystem::Linux;
        assert_eq!(labels("ctrl-shift-p", linux), ["Ctrl", "Shift", "P"]);
        assert_eq!(labels("alt-enter", linux), ["Alt", "Enter"]);
        assert_eq!(labels("cmd-e", linux), ["Super", "E"]);
        assert_eq!(labels("cmd-e", OperatingSystem::Windows), ["Win", "E"]);
        assert_eq!(labels("backspace", linux), ["Backspace"]);
    }

    #[test]
    fn a_lone_modifier_is_shown_as_that_modifier() {
        // GPUI parses "shift" alone as the key `shift` with no modifiers.
        assert_eq!(labels("shift", OperatingSystem::Mac), ["⇧"]);
        assert_eq!(labels("cmd", OperatingSystem::Mac), ["⌘"]);
        assert_eq!(labels("ctrl", OperatingSystem::Linux), ["Ctrl"]);
        assert_eq!(labels("cmd", OperatingSystem::Windows), ["Win"]);
    }

    #[test]
    fn named_keys_read_like_keycaps_everywhere() {
        for os in [OperatingSystem::Mac, OperatingSystem::Linux] {
            assert_eq!(labels("escape", os), ["Esc"]);
            assert_eq!(labels("up", os), ["↑"]);
            assert_eq!(labels("left", os), ["←"]);
            assert_eq!(labels("space", os), ["Space"]);
            assert_eq!(labels("f12", os), ["F12"]);
            assert_eq!(labels("pageup", os), ["PgUp"]);
            assert_eq!(labels("/", os), ["/"]);
        }
    }

    actions!(kbd_test, [OpenPalette, Unbound]);

    struct View {
        focus: FocusHandle,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().track_focus(&self.focus)
        }
    }

    #[gpui::test]
    async fn for_action_shows_the_bound_keystroke(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::theme::init(cx);
            cx.bind_keys([KeyBinding::new("cmd-shift-p", OpenPalette, None)]);
        });
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), |_, cx| {
                    cx.new(|cx| View {
                        focus: cx.focus_handle(),
                    })
                })
            })
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let os = cx.update(|_, cx| cx.platform_info().os);
        let group = cx.update(|window, cx| KbdGroup::for_action(&OpenPalette, window, cx));
        let expected = labels("cmd-shift-p", os);
        let keys: Vec<String> = group
            .unwrap()
            .keys()
            .iter()
            .map(|k| k.to_string())
            .collect();
        assert_eq!(keys, expected);

        let none = cx.update(|window, cx| KbdGroup::for_action(&Unbound, window, cx));
        assert!(none.is_none());
    }

    #[gpui::test]
    fn parse_uses_the_running_platform(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let os = cx.platform_info().os;
            let group = KbdGroup::parse("ctrl-c", cx).unwrap();
            let keys: Vec<String> = group.keys().iter().map(|k| k.to_string()).collect();
            assert_eq!(keys, labels("ctrl-c", os));
            assert!(KbdGroup::parse("a-b", cx).is_none());
        });
    }
}
