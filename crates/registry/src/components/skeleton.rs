//! A pulsing placeholder for content that is still loading (shadcn
//! `Skeleton`).
//!
//! A muted, rounded block that fades between full and half opacity every
//! two seconds. Size and shape it with GPUI style methods; skeletons share
//! one app-wide clock so a page of them pulses together, and they hold
//! still when the app asks for reduced motion.
//!
//! ```text
//! Skeleton::new().h(px(16.)).w(px(250.))
//! Skeleton::new().size(px(48.)).rounded_full()
//! ```

use std::{f32::consts::PI, time::Duration};

use gpui::{
    Animation, AnimationExt, App, IntoElement, Refineable, RenderOnce, StyleRefinement, Styled,
    Window, div,
};

use crate::theme::ActiveTheme;

/// One full pulse: opaque, half, opaque.
pub const PERIOD: Duration = Duration::from_millis(2000);

/// A slow fade needs no more than this; it keeps a page of skeletons from
/// redrawing at the display's full rate.
pub const MAX_FPS: f32 = 30.;

/// Tailwind's `animate-pulse` curve: opacity 1 at the ends of the period
/// and 0.5 in the middle, eased in and out.
pub fn pulse_opacity(progress: f32) -> f32 {
    1. - 0.5 * (PI * progress.clamp(0., 1.)).sin()
}

#[derive(IntoElement, Default)]
pub struct Skeleton {
    style: StyleRefinement,
}

impl Skeleton {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Styled for Skeleton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let mut block = div().rounded(theme.radius).bg(theme.colors.accent);
        block.style().refine(&self.style);
        block.with_animation(
            "skeleton-pulse",
            Animation::new(PERIOD).repeat_synced().with_max_fps(MAX_FPS),
            |block, progress| block.opacity(pulse_opacity(progress)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Context, Render, TestAppContext, VisualTestContext, px};
    use std::{cell::Cell, rc::Rc};

    /// Counts its own renders; the skeleton's animation re-renders it.
    struct View {
        renders: Rc<Cell<u32>>,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            Skeleton::new().size(px(40.))
        }
    }

    /// How often the view renders during one second of animation time.
    async fn renders_in_a_second(cx: &mut TestAppContext, reduce_motion: bool) -> u32 {
        cx.update(|cx| {
            crate::theme::init(cx);
            cx.set_reduce_motion(reduce_motion);
        });
        let renders = Rc::new(Cell::new(0));
        let view_renders = renders.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| View {
                        renders: view_renders,
                    })
                })
            })
            .await
            .unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        let before = renders.get();
        for _ in 0..100 {
            cx.executor().advance_clock(Duration::from_millis(10));
            cx.run_until_parked();
        }
        renders.get() - before
    }

    #[gpui::test]
    async fn pulse_redraws_at_most_max_fps(cx: &mut TestAppContext) {
        let renders = renders_in_a_second(cx, false).await;
        assert!(renders > 0, "the pulse animates");
        assert!(renders <= MAX_FPS as u32 + 1, "{renders} renders in 1s");
    }

    #[gpui::test]
    async fn reduced_motion_holds_the_pulse_still(cx: &mut TestAppContext) {
        assert_eq!(renders_in_a_second(cx, true).await, 0);
    }

    #[test]
    fn pulse_dips_to_half_and_returns() {
        assert_eq!(pulse_opacity(0.), 1.);
        assert!((pulse_opacity(0.5) - 0.5).abs() < 1e-6);
        assert!((pulse_opacity(1.) - 1.).abs() < 1e-6, "seamless loop");
        // Symmetric and smooth: it fades out and back the same way.
        for t in [0.1, 0.2, 0.3, 0.4] {
            assert!((pulse_opacity(t) - pulse_opacity(1. - t)).abs() < 1e-6);
            assert!(pulse_opacity(t) > pulse_opacity(t + 0.05));
        }
        // Never fully transparent, even with overshooting input.
        for t in [-1., 0.25, 0.75, 2.] {
            assert!((0.5..=1.).contains(&pulse_opacity(t)));
        }
    }
}
