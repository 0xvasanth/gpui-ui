//! A thin line that divides content (shadcn `Separator`).
//!
//! Horizontal by default: 1px tall and as wide as its container. A
//! vertical separator is 1px wide and as tall as its row; give the row a
//! height (or `items_stretch`) so it has something to fill.
//!
//! ```text
//! Separator::new()
//! div().flex().h(px(20.)).child("Blog").child(Separator::vertical()).child("Docs")
//! ```

use gpui::{App, IntoElement, RenderOnce, Styled, Window, div, px};

use crate::theme::ActiveTheme;

/// Which way a separator (or a group of items) runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(IntoElement)]
pub struct Separator {
    orientation: Orientation,
}

impl Separator {
    /// A horizontal separator.
    pub fn new() -> Self {
        Self {
            orientation: Orientation::Horizontal,
        }
    }

    /// A vertical separator.
    pub fn vertical() -> Self {
        Self {
            orientation: Orientation::Vertical,
        }
    }

    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }
}

impl Default for Separator {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Separator {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let line = div().flex_none().bg(cx.theme().colors.border);
        match self.orientation {
            Orientation::Horizontal => line.h(px(1.)).w_full(),
            Orientation::Vertical => line.w(px(1.)).h_full().self_stretch(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, InteractiveElement, ParentElement, Render, TestAppContext,
        VisualTestContext, div,
    };

    struct View;

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .w(px(240.))
                .child(
                    div()
                        .debug_selector(|| "horizontal".into())
                        .child(Separator::new()),
                )
                .child(
                    div()
                        .debug_selector(|| "row".into())
                        .flex()
                        .h(px(20.))
                        .child(div().w(px(30.)))
                        .child(
                            div()
                                .debug_selector(|| "vertical".into())
                                .flex()
                                .child(Separator::vertical()),
                        )
                        .child(div().w(px(30.))),
                )
        }
    }

    #[gpui::test]
    async fn separators_span_their_container_one_pixel_thick(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| View)))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();

        let horizontal = cx.debug_bounds("horizontal").unwrap();
        assert_eq!(horizontal.size.width, px(240.), "full width");
        assert_eq!(horizontal.size.height, px(1.));

        let vertical = cx.debug_bounds("vertical").unwrap();
        assert_eq!(vertical.size.width, px(1.));
        assert_eq!(vertical.size.height, px(20.), "as tall as its row");
        assert_eq!(vertical.origin.x, px(30.), "between its neighbours");
    }
}
