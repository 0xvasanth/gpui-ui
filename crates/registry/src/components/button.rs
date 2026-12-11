use gpui::{
    App, ClickEvent, ElementId, FocusHandle, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    transparent_black,
};

use crate::components::focus_ring::FocusRing;
use crate::theme::{ActiveTheme, Theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Default,
    Secondary,
    Destructive,
    Outline,
    Ghost,
    Link,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    #[default]
    Default,
    Lg,
    Icon,
}

/// Resolved colors for a button variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonColors {
    pub bg: Hsla,
    pub fg: Hsla,
    pub border: Option<Hsla>,
    pub hover_bg: Hsla,
}

impl ButtonVariant {
    pub fn colors(self, theme: &Theme) -> ButtonColors {
        let c = &theme.colors;
        match self {
            Self::Default => ButtonColors {
                bg: c.primary,
                fg: c.primary_foreground,
                border: None,
                hover_bg: c.primary.opacity(0.9),
            },
            Self::Secondary => ButtonColors {
                bg: c.secondary,
                fg: c.secondary_foreground,
                border: None,
                hover_bg: c.secondary.opacity(0.8),
            },
            Self::Destructive => ButtonColors {
                bg: c.destructive,
                fg: c.destructive_foreground,
                border: None,
                hover_bg: c.destructive.opacity(0.9),
            },
            Self::Outline => ButtonColors {
                bg: c.background,
                fg: c.foreground,
                border: Some(c.input),
                hover_bg: c.accent,
            },
            Self::Ghost => ButtonColors {
                bg: transparent_black(),
                fg: c.foreground,
                border: None,
                hover_bg: c.accent,
            },
            Self::Link => ButtonColors {
                bg: transparent_black(),
                fg: c.primary,
                border: None,
                hover_bg: transparent_black(),
            },
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: Option<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    on_click: Option<ClickHandler>,
    focus_handle: Option<FocusHandle>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            variant: ButtonVariant::Default,
            size: ButtonSize::Default,
            disabled: false,
            on_click: None,
            focus_handle: None,
        }
    }

    /// Uses `handle` as the button's focus handle, so the caller can focus
    /// it from code (`handle.focus(window, cx)`) or place it in a roving
    /// focus group. The handle is used as given: create it with
    /// `cx.focus_handle().tab_stop(true)` to keep the button in Tab order.
    ///
    /// Without one, the button keeps its own handle (a tab stop) for as long
    /// as it is rendered with the same id.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

/// Only enabled Link buttons underline on hover; disabled buttons have no hover styling.
fn underlines_on_hover(variant: ButtonVariant, disabled: bool) -> bool {
    variant == ButtonVariant::Link && !disabled
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // A disabled button takes no focus, so Tab skips it and Enter/Space
        // can't reach it.
        let focus_handle = (!self.disabled).then(|| match self.focus_handle {
            Some(handle) => handle,
            None => window
                .use_keyed_state(self.id.clone(), cx, |_, cx| {
                    cx.focus_handle().tab_stop(true)
                })
                .read(cx)
                .clone(),
        });

        let theme = cx.theme();
        let colors = self.variant.colors(theme);
        let radius = theme.radius;

        let base = div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap_2()
            .rounded(radius)
            .text_sm()
            .font_weight(gpui::FontWeight::MEDIUM)
            .bg(colors.bg)
            .text_color(colors.fg);

        let base = match self.size {
            ButtonSize::Sm => base.h(px(32.)).px_3(),
            ButtonSize::Default => base.h(px(36.)).px_4(),
            ButtonSize::Lg => base.h(px(40.)).px_8(),
            ButtonSize::Icon => base.size(px(36.)),
        };

        let base = match colors.border {
            Some(border) => base.border_1().border_color(border),
            None => base,
        };

        let button = match focus_handle {
            None => base.opacity(0.5).cursor_not_allowed(),
            Some(focus_handle) => {
                let hover_bg = colors.hover_bg;
                let underline = underlines_on_hover(self.variant, self.disabled);
                // GPUI turns Enter/Space released on a focused element into
                // a keyboard `ClickEvent`, so `on_click` covers both.
                let mut button = base
                    .track_focus(&focus_handle)
                    .focus_ring(theme)
                    .cursor_pointer()
                    .hover(move |s| {
                        let s = s.bg(hover_bg);
                        if underline { s.underline() } else { s }
                    });
                if let Some(handler) = self.on_click {
                    button = button.on_click(handler);
                }
                button
            }
        };

        button.children(self.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, FocusHandle, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render,
        TestAppContext, VisualTestContext, point,
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn variant_colors_use_theme_tokens() {
        let t = Theme::light();
        assert_eq!(ButtonVariant::Default.colors(&t).bg, t.colors.primary);
        assert_eq!(
            ButtonVariant::Destructive.colors(&t).fg,
            t.colors.destructive_foreground
        );
        assert_eq!(
            ButtonVariant::Outline.colors(&t).border,
            Some(t.colors.input)
        );
        assert_eq!(ButtonVariant::Ghost.colors(&t).bg.a, 0.0);
    }

    #[test]
    fn only_outline_has_border_in_both_themes() {
        for t in [Theme::light(), Theme::dark()] {
            for v in [
                ButtonVariant::Default,
                ButtonVariant::Secondary,
                ButtonVariant::Destructive,
                ButtonVariant::Ghost,
                ButtonVariant::Link,
            ] {
                assert_eq!(v.colors(&t).border, None);
            }
            assert!(ButtonVariant::Outline.colors(&t).border.is_some());
        }
    }

    #[test]
    fn disabled_link_has_no_hover_underline() {
        assert!(underlines_on_hover(ButtonVariant::Link, false));
        assert!(!underlines_on_hover(ButtonVariant::Link, true));
        assert!(!underlines_on_hover(ButtonVariant::Default, false));
    }

    struct TestView {
        clicks: Rc<Cell<u32>>,
        disabled: bool,
        /// Passed to `Button::track_focus` when set.
        focus: Option<FocusHandle>,
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            let mut button = Button::new("btn")
                .label("Click")
                .disabled(self.disabled)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1));
            if let Some(focus) = &self.focus {
                button = button.track_focus(focus);
            }
            div().size(px(200.)).child(button)
        }
    }

    struct Harness {
        cx: VisualTestContext,
        clicks: Rc<Cell<u32>>,
    }

    impl Harness {
        async fn open(
            cx: &mut TestAppContext,
            disabled: bool,
            focus: impl FnOnce(&mut App) -> Option<FocusHandle>,
        ) -> Self {
            cx.update(crate::theme::init);
            let focus = cx.update(focus);
            let clicks = Rc::new(Cell::new(0));
            let view_clicks = clicks.clone();
            let window = cx
                .update(|cx| {
                    cx.open_window(Default::default(), move |_, cx| {
                        cx.new(|_| TestView {
                            clicks: view_clicks,
                            disabled,
                            focus,
                        })
                    })
                })
                .await
                .unwrap();
            let cx = VisualTestContext::from_window(window.into(), cx);
            Self { cx, clicks }
        }

        /// A full key press: down, then up (GPUI clicks on the release).
        fn press(&mut self, key: &'static str) {
            let keystroke = Keystroke::parse(key).unwrap();
            self.cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            self.cx.simulate_event(KeyUpEvent { keystroke });
        }

        /// What Tab does in an app: move focus to the next tab stop.
        fn tab(&mut self) {
            self.cx.update(|window, cx| window.focus_next(cx));
            self.cx.run_until_parked();
        }

        fn focused(&mut self) -> Option<FocusHandle> {
            self.cx.update(|window, cx| window.focused(cx))
        }
    }

    #[gpui::test]
    async fn click_calls_handler(cx: &mut TestAppContext) {
        let mut h = Harness::open(cx, false, |_| None).await;
        h.cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
        assert_eq!(h.clicks.get(), 1);
    }

    #[gpui::test]
    async fn disabled_button_ignores_click(cx: &mut TestAppContext) {
        let mut h = Harness::open(cx, true, |_| None).await;
        h.cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
        assert_eq!(h.clicks.get(), 0);
    }

    #[gpui::test]
    async fn tab_reaches_button_and_enter_and_space_click(cx: &mut TestAppContext) {
        let mut h = Harness::open(cx, false, |_| None).await;
        assert!(h.focused().is_none());
        // Keys do nothing while the button isn't focused.
        h.press("enter");
        assert_eq!(h.clicks.get(), 0);

        h.tab();
        assert!(h.focused().is_some(), "the button is a tab stop");
        h.press("enter");
        assert_eq!(h.clicks.get(), 1);
        h.press("space");
        assert_eq!(h.clicks.get(), 2);
        // Other keys don't activate it.
        h.press("a");
        h.press("escape");
        assert_eq!(h.clicks.get(), 2);
    }

    #[gpui::test]
    async fn button_uses_a_focus_handle_given_to_it(cx: &mut TestAppContext) {
        let mut handle = None;
        let mut h = Harness::open(cx, false, |cx| {
            handle = Some(cx.focus_handle().tab_stop(true));
            handle.clone()
        })
        .await;
        let handle = handle.unwrap();
        h.tab();
        assert_eq!(h.focused().as_ref(), Some(&handle));

        // Focusing it from code works too, e.g. to autofocus a dialog's
        // primary action.
        h.cx.update(|window, cx| {
            window.blur(cx);
            handle.focus(window, cx);
        });
        h.cx.run_until_parked();
        h.press("space");
        assert_eq!(h.clicks.get(), 1);
    }

    #[gpui::test]
    async fn disabled_button_is_skipped_by_tab_and_ignores_keys(cx: &mut TestAppContext) {
        let mut h = Harness::open(cx, true, |_| None).await;
        h.tab();
        assert!(h.focused().is_none(), "a disabled button is not a tab stop");
        h.press("enter");
        h.press("space");
        assert_eq!(h.clicks.get(), 0);
    }

    #[gpui::test]
    async fn disabled_button_ignores_keys_even_if_its_handle_is_focused(cx: &mut TestAppContext) {
        let mut handle = None;
        let mut h = Harness::open(cx, true, |cx| {
            handle = Some(cx.focus_handle().tab_stop(true));
            handle.clone()
        })
        .await;
        let handle = handle.unwrap();
        h.cx.update(|window, cx| handle.focus(window, cx));
        h.cx.run_until_parked();
        h.press("enter");
        h.press("space");
        assert_eq!(h.clicks.get(), 0);
    }
}
