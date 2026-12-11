//! An empty state: what to show when there is nothing here yet (shadcn
//! `Empty`).
//!
//! Parts mirror shadcn: `EmptyHeader` holds `EmptyMedia` (an icon in a
//! muted tile, or any element such as an avatar), `EmptyTitle` and
//! `EmptyDescription`; `EmptyContent` holds actions. Everything is centered
//! in a column. `.outline()` adds the dashed border shadcn's examples use.
//! Each part takes GPUI style methods.
//!
//! ```text
//! Empty::new().outline()
//!     .child(EmptyHeader::new()
//!         .child(EmptyMedia::icon(IconName::Search))
//!         .child(EmptyTitle::new("No results"))
//!         .child(EmptyDescription::new("Try a different search.")))
//!     .child(EmptyContent::new().child(Button::new("clear").label("Clear filters")))
//! ```

use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, Refineable, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, px, relative,
};

use crate::components::icon::{Icon, IconName};
use crate::theme::ActiveTheme;

macro_rules! container {
    ($name:ident) => {
        impl ParentElement for $name {
            fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
                self.children.extend(elements);
            }
        }

        impl Styled for $name {
            fn style(&mut self) -> &mut StyleRefinement {
                &mut self.style
            }
        }
    };
}

/// The empty state's frame: a centered column that grows to fill.
#[derive(IntoElement, Default)]
pub struct Empty {
    outline: bool,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Empty {
    pub fn new() -> Self {
        Self::default()
    }

    /// A dashed border around the area.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }
}

container!(Empty);

impl RenderOnce for Empty {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let mut empty = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_center()
            .gap_6()
            .p_12()
            .rounded(theme.radius_lg)
            .text_center();
        if self.outline {
            empty = empty
                .border_1()
                .border_dashed()
                .border_color(theme.colors.border);
        }
        empty.style().refine(&self.style);
        empty.children(self.children)
    }
}

/// Media, title and description, centered and at most 384px wide.
#[derive(IntoElement, Default)]
pub struct EmptyHeader {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl EmptyHeader {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(EmptyHeader);

impl RenderOnce for EmptyHeader {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut header = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .max_w(px(384.))
            .text_center();
        header.style().refine(&self.style);
        header.children(self.children)
    }
}

/// shadcn `EmptyMedia`'s two variants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmptyMediaVariant {
    /// The content as is (an avatar, an image).
    #[default]
    Default,
    /// A 40px muted tile with the content centered in it.
    Icon,
}

#[derive(IntoElement, Default)]
pub struct EmptyMedia {
    variant: EmptyMediaVariant,
    children: Vec<AnyElement>,
}

impl EmptyMedia {
    pub fn new() -> Self {
        Self::default()
    }

    /// `icon` in a muted tile.
    pub fn icon(icon: IconName) -> Self {
        Self::new()
            .variant(EmptyMediaVariant::Icon)
            .child(Icon::new(icon).size(px(24.)))
    }

    pub fn variant(mut self, variant: EmptyMediaVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl ParentElement for EmptyMedia {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for EmptyMedia {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let media = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .mb_2();
        match self.variant {
            EmptyMediaVariant::Default => media,
            EmptyMediaVariant::Icon => media
                .size(px(40.))
                .rounded(theme.radius_lg)
                .bg(theme.colors.muted)
                .text_color(theme.colors.foreground),
        }
        .children(self.children)
    }
}

#[derive(IntoElement)]
pub struct EmptyTitle {
    text: SharedString,
}

impl EmptyTitle {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for EmptyTitle {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .text_lg()
            .font_weight(FontWeight::MEDIUM)
            .child(self.text)
    }
}

#[derive(IntoElement)]
pub struct EmptyDescription {
    text: SharedString,
}

impl EmptyDescription {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for EmptyDescription {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .text_sm()
            .line_height(relative(1.6))
            .text_color(cx.theme().colors.muted_foreground)
            .child(self.text)
    }
}

/// Actions under the header, centered.
#[derive(IntoElement, Default)]
pub struct EmptyContent {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl EmptyContent {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(EmptyContent);

impl RenderOnce for EmptyContent {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut content = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .w_full()
            .max_w(px(384.))
            .min_w_0()
            .text_sm();
        content.style().refine(&self.style);
        content.children(self.children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, InteractiveElement, Render, TestAppContext, VisualTestContext,
    };

    struct View;

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .w(px(800.))
                .h(px(500.))
                .debug_selector(|| "area".into())
                .child(
                    Empty::new()
                        .outline()
                        .child(
                            EmptyHeader::new()
                                .child(
                                    div()
                                        .debug_selector(|| "header".into())
                                        .w(px(200.))
                                        .h(px(1.)),
                                )
                                .child(EmptyMedia::icon(IconName::Search))
                                .child(EmptyTitle::new("No results")),
                        )
                        .child(
                            EmptyContent::new()
                                .child(div().debug_selector(|| "action".into()).size(px(100.))),
                        ),
                )
        }
    }

    #[gpui::test]
    async fn content_is_centered_in_the_area(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| View)))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();

        let area = cx.debug_bounds("area").unwrap();
        let action = cx.debug_bounds("action").unwrap();
        assert_eq!(action.center().x, area.center().x, "centered horizontally");
        // A probe at the top of the header.
        let header = cx.debug_bounds("header").unwrap();
        assert_eq!(header.center().x, area.center().x);
        assert!(header.bottom() < action.top(), "content under the header");
        // Centered vertically: the space above the header's first child
        // (the probe) equals the space below the action.
        let above = header.top() - area.top();
        let below = area.bottom() - action.bottom();
        assert_eq!(above, below);
    }
}
