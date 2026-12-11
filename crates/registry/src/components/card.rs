//! A bordered surface that groups related content (shadcn `Card`).
//!
//! The parts mirror shadcn: `CardHeader` (holding `CardTitle`,
//! `CardDescription` and an optional `CardAction` in the top-right
//! corner), `CardContent` and `CardFooter`. Every part is a container, so
//! anything can go inside, and each takes GPUI style methods (`.w(..)`,
//! `.gap_2()`) to adjust its layout.
//!
//! ```text
//! Card::new().w(px(360.))
//!     .child(CardHeader::new()
//!         .child(CardTitle::new("Login"))
//!         .child(CardDescription::new("Enter your email"))
//!         .action(Button::new("signup").label("Sign up").variant(ButtonVariant::Link)))
//!     .child(CardContent::new().child(form))
//!     .child(CardFooter::new().child(Button::new("login").label("Login")))
//! ```

use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, Refineable, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, relative,
};

use crate::theme::ActiveTheme;

/// Implements `ParentElement` and `Styled` for a part that is a styled
/// container of children.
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

/// The card surface: a column with 24px of vertical padding and gap.
#[derive(IntoElement, Default)]
pub struct Card {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Card {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(Card);

impl RenderOnce for Card {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let mut card = div()
            .flex()
            .flex_col()
            .gap_6()
            .py_6()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.colors.border)
            .bg(theme.colors.card)
            .text_color(theme.colors.card_foreground);
        card.style().refine(&self.style);
        card.children(self.children)
    }
}

/// The top of a card: title and description in a column, plus an optional
/// action pinned to the top-right corner.
#[derive(IntoElement, Default)]
pub struct CardHeader {
    style: StyleRefinement,
    children: Vec<AnyElement>,
    action: Option<AnyElement>,
}

impl CardHeader {
    pub fn new() -> Self {
        Self::default()
    }

    /// shadcn's `CardAction`: sits in the header's top-right corner, beside
    /// the title and description.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

container!(CardHeader);

impl RenderOnce for CardHeader {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut header = div().flex().items_start().gap_2().px_6();
        header.style().refine(&self.style);
        header
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1p5()
                    .children(self.children),
            )
            .children(self.action.map(|action| div().flex_none().child(action)))
    }
}

/// The card's heading.
#[derive(IntoElement)]
pub struct CardTitle {
    text: SharedString,
}

impl CardTitle {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for CardTitle {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.))
            .child(self.text)
    }
}

/// Muted text under the title.
#[derive(IntoElement)]
pub struct CardDescription {
    text: SharedString,
}

impl CardDescription {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for CardDescription {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .text_sm()
            .text_color(cx.theme().colors.muted_foreground)
            .child(self.text)
    }
}

/// The card's body.
#[derive(IntoElement, Default)]
pub struct CardContent {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl CardContent {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(CardContent);

impl RenderOnce for CardContent {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut content = div().px_6();
        content.style().refine(&self.style);
        content.children(self.children)
    }
}

/// A row of actions at the bottom of the card.
#[derive(IntoElement, Default)]
pub struct CardFooter {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl CardFooter {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(CardFooter);

impl RenderOnce for CardFooter {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut footer = div().flex().items_center().gap_2().px_6();
        footer.style().refine(&self.style);
        footer.children(self.children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, InteractiveElement, Render, TestAppContext, VisualTestContext, px,
    };

    struct View {
        width: f32,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .w(px(self.width))
                .debug_selector(|| "card".into())
                .child(Card::new().child(
                    CardHeader::new()
                        .child(div().debug_selector(|| "title".into()).child(CardTitle::new("Title")))
                        .child(CardDescription::new("A long description that should wrap well before it reaches the action in the corner"))
                        .action(div().debug_selector(|| "action".into()).size(px(40.))),
                )
                .child(
                    CardContent::new()
                        .child(div().debug_selector(|| "content".into()).h(px(10.))),
                )
                .child(
                    CardFooter::new()
                        .child(div().debug_selector(|| "footer".into()).size(px(10.))),
                ))
        }
    }

    #[gpui::test]
    async fn header_action_sits_top_right_and_parts_share_the_inset(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), |_, cx| cx.new(|_| View { width: 300. }))
            })
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();

        let card = cx.debug_bounds("card").unwrap();
        let title = cx.debug_bounds("title").unwrap();
        let action = cx.debug_bounds("action").unwrap();
        let content = cx.debug_bounds("content").unwrap();
        let footer = cx.debug_bounds("footer").unwrap();

        // 1px border + 24px padding on each side.
        let inset = px(25.);
        assert_eq!(
            action.right(),
            card.right() - inset,
            "flush with the right inset"
        );
        assert_eq!(action.top(), title.top(), "aligned with the title row");
        assert!(
            title.right() <= action.left(),
            "text never runs under the action"
        );
        assert_eq!(title.left(), card.left() + inset);
        assert_eq!(content.left(), title.left());
        assert_eq!(footer.left(), title.left());
        assert!(title.bottom() < content.top() && content.bottom() < footer.top());
    }
}
