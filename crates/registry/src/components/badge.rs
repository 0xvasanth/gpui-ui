//! A small status label (shadcn `Badge`).
//!
//! Four variants: default, secondary, destructive and outline. Extra
//! children (an icon, a count) sit after the text. Give it `on_click` to
//! make it act like shadcn's `asChild` link badge: it then takes keyboard
//! focus, draws the ring and activates with Enter or Space.
//!
//! ```text
//! Badge::new("New").variant(BadgeVariant::Secondary)
//! Badge::new("3 new").on_click("inbox-badge", |_, _, _| open_inbox())
//! ```

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    transparent_black,
};

use crate::components::focus_ring::FocusRing;
use crate::theme::{ActiveTheme, Theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Destructive,
    Outline,
}

/// Resolved colors for a badge variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeColors {
    pub bg: Hsla,
    pub fg: Hsla,
    pub border: Hsla,
    /// Background while a clickable badge is hovered.
    pub hover_bg: Hsla,
}

impl BadgeVariant {
    pub fn colors(self, theme: &Theme) -> BadgeColors {
        let c = &theme.colors;
        match self {
            Self::Default => BadgeColors {
                bg: c.primary,
                fg: c.primary_foreground,
                border: transparent_black(),
                hover_bg: c.primary.opacity(0.9),
            },
            Self::Secondary => BadgeColors {
                bg: c.secondary,
                fg: c.secondary_foreground,
                border: transparent_black(),
                hover_bg: c.secondary.opacity(0.9),
            },
            Self::Destructive => BadgeColors {
                bg: c.destructive,
                fg: c.destructive_foreground,
                border: transparent_black(),
                hover_bg: c.destructive.opacity(0.9),
            },
            Self::Outline => BadgeColors {
                bg: transparent_black(),
                fg: c.foreground,
                border: c.border,
                hover_bg: c.accent,
            },
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    variant: BadgeVariant,
    children: Vec<AnyElement>,
    on_click: Option<(ElementId, ClickHandler)>,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::Default,
            children: Vec::new(),
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Makes the badge interactive (a link badge). `id` keys its focus
    /// handle, so keep it stable across renders.
    pub fn on_click(
        mut self,
        id: impl Into<ElementId>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some((id.into(), Box::new(handler)));
        self
    }
}

impl ParentElement for Badge {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Badge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let colors = self.variant.colors(&theme);
        let badge = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap_1()
            .h(px(22.))
            .px_2()
            .rounded(theme.radius)
            .border_1()
            .border_color(colors.border)
            .bg(colors.bg)
            .text_color(colors.fg)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .child(self.label)
            .children(self.children);

        match self.on_click {
            None => badge.into_any_element(),
            Some((id, handler)) => {
                let focus = window
                    .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
                    .read(cx)
                    .clone();
                let hover_bg = colors.hover_bg;
                badge
                    .id(id)
                    .track_focus(&focus)
                    .focus_ring(&theme)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(handler)
                    .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render,
        TestAppContext, VisualTestContext, point,
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn variants_use_theme_tokens_and_only_outline_draws_a_border() {
        for t in [Theme::light(), Theme::dark()] {
            let c = &t.colors;
            assert_eq!(BadgeVariant::Default.colors(&t).bg, c.primary);
            assert_eq!(
                BadgeVariant::Secondary.colors(&t).fg,
                c.secondary_foreground
            );
            assert_eq!(BadgeVariant::Destructive.colors(&t).bg, c.destructive);
            assert_eq!(BadgeVariant::Outline.colors(&t).border, c.border);
            assert_eq!(BadgeVariant::Outline.colors(&t).bg.a, 0.);
            for v in [
                BadgeVariant::Default,
                BadgeVariant::Secondary,
                BadgeVariant::Destructive,
            ] {
                assert_eq!(v.colors(&t).border.a, 0., "{v:?}");
            }
        }
    }

    struct View {
        clicks: Rc<Cell<u32>>,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            div().flex().child(Badge::new("Static")).child(
                Badge::new("Link").on_click("link", move |_, _, _| clicks.set(clicks.get() + 1)),
            )
        }
    }

    #[gpui::test]
    async fn only_a_clickable_badge_takes_focus_and_activates(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let clicks = Rc::new(Cell::new(0));
        let view_clicks = clicks.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| View {
                        clicks: view_clicks,
                    })
                })
            })
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);

        // Clicking the static badge (first, at the left) does nothing.
        cx.simulate_click(point(px(5.), px(5.)), Modifiers::none());
        assert_eq!(clicks.get(), 0);

        // Tab skips the static badge and lands on the link badge.
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        assert!(cx.update(|window, cx| window.focused(cx)).is_some());
        for key in ["enter", "space"] {
            let keystroke = Keystroke::parse(key).unwrap();
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(KeyUpEvent { keystroke });
        }
        assert_eq!(clicks.get(), 2);

        // Tab again wraps back to the same badge: it's the only tab stop.
        let before = cx.update(|window, cx| window.focused(cx));
        cx.update(|window, cx| window.focus_next(cx));
        assert_eq!(cx.update(|window, cx| window.focused(cx)), before);
    }
}
