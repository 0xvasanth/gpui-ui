//! Keeps content at a fixed width-to-height ratio (shadcn `AspectRatio`).
//!
//! The box takes its container's width (or a width you set) and derives
//! its height from the ratio. The child fills the box and is clipped to
//! it, which suits images: give an `img` `.size_full()` and an
//! `ObjectFit`.
//!
//! ```text
//! AspectRatio::new(16. / 9.).w(px(450.)).child(img(path).size_full().object_fit(ObjectFit::Cover))
//! ```

use gpui::{
    AnyElement, App, IntoElement, ParentElement, Pixels, Refineable, RenderOnce, StyleRefinement,
    Styled, Window, div,
};

#[derive(IntoElement)]
pub struct AspectRatio {
    ratio: f32,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl AspectRatio {
    /// `ratio` is width / height, e.g. `16. / 9.`. A ratio that isn't a
    /// positive, finite number falls back to square.
    pub fn new(ratio: f32) -> Self {
        Self {
            ratio: sanitize(ratio),
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Width over height.
    pub fn ratio(&self) -> f32 {
        self.ratio
    }

    /// The height this box takes at `width`.
    pub fn height_for(&self, width: Pixels) -> Pixels {
        width / self.ratio
    }
}

fn sanitize(ratio: f32) -> f32 {
    if ratio.is_finite() && ratio > 0. {
        ratio
    } else {
        1.
    }
}

impl ParentElement for AspectRatio {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for AspectRatio {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AspectRatio {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut frame = div()
            .relative()
            .w_full()
            .aspect_ratio(self.ratio)
            .overflow_hidden();
        frame.style().refine(&self.style);
        // The content is absolutely positioned, so its own size can never
        // push the box off its ratio.
        frame.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .children(self.children),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, InteractiveElement, Render, TestAppContext, VisualTestContext, px,
    };

    #[test]
    fn bad_ratios_fall_back_to_square() {
        assert_eq!(AspectRatio::new(16. / 9.).ratio(), 16. / 9.);
        for bad in [0., -1.5, f32::NAN, f32::INFINITY] {
            assert_eq!(AspectRatio::new(bad).ratio(), 1., "{bad}");
        }
    }

    #[test]
    fn height_follows_the_ratio() {
        assert_eq!(AspectRatio::new(16. / 9.).height_for(px(320.)), px(180.));
        assert_eq!(AspectRatio::new(1.).height_for(px(50.)), px(50.));
        assert_eq!(AspectRatio::new(0.5).height_for(px(50.)), px(100.));
    }

    struct View;

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .w(px(320.))
                .child(
                    div().debug_selector(|| "wide".into()).child(
                        AspectRatio::new(16. / 9.)
                            .child(div().debug_selector(|| "fill".into()).size_full()),
                    ),
                )
                .child(
                    div().debug_selector(|| "square".into()).child(
                        AspectRatio::new(1.)
                            .w(px(100.))
                            // Taller content than the box: it must not stretch it.
                            .child(div().h(px(500.)).w_full()),
                    ),
                )
        }
    }

    #[gpui::test]
    async fn box_takes_its_height_from_the_width(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| View)))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();

        let wide = cx.debug_bounds("wide").unwrap();
        assert_eq!(wide.size.width, px(320.));
        assert_eq!(wide.size.height, px(180.));
        let fill = cx.debug_bounds("fill").unwrap();
        assert_eq!(fill, wide, "the child fills the box");

        let square = cx.debug_bounds("square").unwrap();
        assert_eq!(square.size.height, px(100.), "content can't stretch it");
    }
}
