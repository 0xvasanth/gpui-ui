use gpui::{
    App, ClickEvent, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px, transparent_black,
};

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
        }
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
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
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

        let button = if self.disabled {
            base.opacity(0.5).cursor_not_allowed()
        } else {
            let hover_bg = colors.hover_bg;
            let underline = underlines_on_hover(self.variant, self.disabled);
            let mut button = base.cursor_pointer().hover(move |s| {
                let s = s.bg(hover_bg);
                if underline { s.underline() } else { s }
            });
            if let Some(handler) = self.on_click {
                button = button.on_click(handler);
            }
            button
        };

        button.children(self.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Context, Modifiers, Render, TestAppContext, VisualTestContext, point};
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
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            div().size(px(200.)).child(
                Button::new("btn")
                    .label("Click")
                    .disabled(self.disabled)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
            )
        }
    }

    async fn click_button(cx: &mut TestAppContext, disabled: bool) -> u32 {
        cx.update(crate::theme::init);
        let clicks = Rc::new(Cell::new(0));
        let view_clicks = clicks.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| TestView {
                        clicks: view_clicks,
                        disabled,
                    })
                })
            })
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
        clicks.get()
    }

    #[gpui::test]
    async fn click_calls_handler(cx: &mut TestAppContext) {
        assert_eq!(click_button(cx, false).await, 1);
    }

    #[gpui::test]
    async fn disabled_button_ignores_click(cx: &mut TestAppContext) {
        assert_eq!(click_button(cx, true).await, 0);
    }
}
