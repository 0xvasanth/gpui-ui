//! A callout for something the user should notice (shadcn `Alert`).
//!
//! Two variants: default and destructive. An optional icon sits in a
//! column to the left; the title (shadcn `AlertTitle`) and description
//! (`AlertDescription`) line up to its right. Children (a list, a button)
//! go under the description, in the description's color.
//!
//! ```text
//! Alert::new()
//!     .variant(AlertVariant::Destructive)
//!     .icon(IconName::X)
//!     .title("Payment failed")
//!     .description("Check your card details and try again.")
//! ```

use gpui::{
    AnyElement, App, FontWeight, Hsla, IntoElement, ParentElement, Refineable, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, div, px,
};

use crate::components::icon::{Icon, IconName};
use crate::theme::{ActiveTheme, Theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertVariant {
    #[default]
    Default,
    Destructive,
}

/// Resolved colors for an alert variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlertColors {
    pub bg: Hsla,
    pub border: Hsla,
    /// Title and icon.
    pub fg: Hsla,
    pub description: Hsla,
}

impl AlertVariant {
    pub fn colors(self, theme: &Theme) -> AlertColors {
        let c = &theme.colors;
        match self {
            Self::Default => AlertColors {
                bg: c.card,
                border: c.border,
                fg: c.card_foreground,
                description: c.muted_foreground,
            },
            // shadcn: `text-destructive`, description at 90%.
            Self::Destructive => AlertColors {
                bg: c.card,
                border: c.border,
                fg: c.destructive,
                description: c.destructive.opacity(0.9),
            },
        }
    }
}

/// The icon column's width: a 16px icon and a 12px gap.
const ICON_COLUMN: f32 = 28.;

#[derive(IntoElement, Default)]
pub struct Alert {
    variant: AlertVariant,
    icon: Option<IconName>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Alert {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The heading, medium weight in the variant's main color.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Supporting text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}

impl ParentElement for Alert {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Alert {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Alert {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = self.variant.colors(theme);
        let mut alert = div()
            .flex()
            .items_start()
            .w_full()
            .px_4()
            .py_3()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(colors.border)
            .bg(colors.bg)
            .text_color(colors.fg)
            .text_sm();
        alert.style().refine(&self.style);
        alert
            .children(self.icon.map(|icon| {
                // Nudged down so the icon centers on the title's first line.
                div()
                    .flex_none()
                    .w(px(ICON_COLUMN))
                    .pt(px(2.))
                    .child(Icon::new(icon).size(px(16.)).color(colors.fg))
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .children(self.title.map(|title| {
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .line_clamp(1)
                            .child(title)
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .text_color(colors.description)
                            .children(self.description)
                            .children(self.children),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, InteractiveElement, Render, TestAppContext, VisualTestContext,
    };

    #[test]
    fn destructive_tints_text_but_keeps_the_card_surface() {
        for t in [Theme::light(), Theme::dark()] {
            let c = &t.colors;
            let default = AlertVariant::Default.colors(&t);
            let destructive = AlertVariant::Destructive.colors(&t);
            assert_eq!(default.fg, c.card_foreground);
            assert_eq!(default.description, c.muted_foreground);
            assert_eq!(destructive.fg, c.destructive);
            assert_eq!(destructive.description.h, c.destructive.h);
            assert_eq!(
                destructive.bg, default.bg,
                "same surface, only the text changes"
            );
            assert_eq!(destructive.border, c.border);
        }
    }

    struct View;

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let probe = |name: &'static str| div().debug_selector(move || name.into()).h(px(10.));
            div()
                .flex()
                .flex_col()
                .w(px(400.))
                .child(
                    div().debug_selector(|| "with-icon".into()).child(
                        Alert::new()
                            .icon(IconName::Check)
                            .title("Title")
                            .description("Description")
                            .child(probe("icon-first"))
                            .child(probe("icon-second")),
                    ),
                )
                .child(
                    div()
                        .debug_selector(|| "no-icon".into())
                        .child(Alert::new().title("Title").child(probe("plain-first"))),
                )
        }
    }

    #[gpui::test]
    async fn text_lines_up_past_the_icon_column(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| View)))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();

        // 1px border + 16px padding.
        let inset = px(17.);
        let with_icon = cx.debug_bounds("with-icon").unwrap();
        let first = cx.debug_bounds("icon-first").unwrap();
        let second = cx.debug_bounds("icon-second").unwrap();
        assert_eq!(first.left(), with_icon.left() + inset + px(ICON_COLUMN));
        assert_eq!(second.left(), first.left(), "children share the column");
        assert!(second.top() >= first.bottom(), "children stack");
        assert_eq!(first.right(), with_icon.right() - inset, "and fill it");

        let no_icon = cx.debug_bounds("no-icon").unwrap();
        let plain = cx.debug_bounds("plain-first").unwrap();
        assert_eq!(plain.left(), no_icon.left() + inset, "no icon, no indent");
    }
}
