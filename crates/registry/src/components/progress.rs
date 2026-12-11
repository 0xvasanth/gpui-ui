//! A bar showing how far a task has got (shadcn `Progress`).
//!
//! `value` runs from 0 to `max` (100 by default). Values outside that range
//! are clamped and a non-finite value shows an empty bar, so the bar never
//! overflows its track. It fills its container's width; set `.w(..)` to
//! change that.
//!
//! ```text
//! Progress::new(66.)
//! Progress::new(3.).max(5.).w(px(200.))
//! ```

use gpui::{
    App, InteractiveElement, IntoElement, ParentElement, Refineable, RenderOnce, StyleRefinement,
    Styled, Window, div, px, relative,
};

use crate::theme::ActiveTheme;

/// How full a bar is for `value` out of `max`, as a fraction in 0..=1.
pub fn fraction(value: f32, max: f32) -> f32 {
    if !value.is_finite() || !max.is_finite() || max <= 0. {
        return 0.;
    }
    (value / max).clamp(0., 1.)
}

#[derive(IntoElement)]
pub struct Progress {
    value: f32,
    max: f32,
    style: StyleRefinement,
}

impl Progress {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            max: 100.,
            style: StyleRefinement::default(),
        }
    }

    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// How full the bar is, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        fraction(self.value, self.max)
    }
}

impl Styled for Progress {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Progress {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let filled = self.fraction();
        let mut track = div()
            .w_full()
            .h(px(8.))
            .rounded_full()
            .overflow_hidden()
            .bg(theme.colors.primary.opacity(0.2));
        track.style().refine(&self.style);
        track.child(
            div()
                .debug_selector(|| "progress-indicator".into())
                .h_full()
                .w(relative(filled))
                .rounded_full()
                .bg(theme.colors.primary),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Context, Render, TestAppContext, VisualTestContext};

    #[test]
    fn fraction_is_clamped_and_safe() {
        assert_eq!(fraction(0., 100.), 0.);
        assert_eq!(fraction(25., 100.), 0.25);
        assert_eq!(fraction(100., 100.), 1.);
        assert_eq!(fraction(3., 5.), 0.6);
        assert_eq!(fraction(150., 100.), 1., "overflow is clamped");
        assert_eq!(fraction(-10., 100.), 0.);
        assert_eq!(fraction(f32::NAN, 100.), 0.);
        assert_eq!(fraction(f32::INFINITY, 100.), 0.);
        assert_eq!(fraction(5., 0.), 0., "a zero max shows an empty bar");
        assert_eq!(fraction(5., -1.), 0.);
    }

    struct View(f32);

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(200.))
                .debug_selector(|| "track".into())
                .child(Progress::new(self.0))
        }
    }

    #[gpui::test]
    async fn indicator_fills_its_share_of_the_track(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| View(40.))))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        let track = cx.debug_bounds("track").unwrap();
        let bar = cx.debug_bounds("progress-indicator").unwrap();
        assert_eq!(bar.size.width, px(80.));
        assert_eq!(bar.origin, track.origin, "fills from the start");

        let view = window.root(&mut cx).unwrap();
        view.update(&mut cx, |v, cx| {
            v.0 = 250.;
            cx.notify();
        });
        cx.run_until_parked();
        let bar = cx.debug_bounds("progress-indicator").unwrap();
        assert_eq!(bar.size.width, px(200.), "never past the track");
    }
}
