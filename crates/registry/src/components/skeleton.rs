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
            Animation::new(PERIOD).repeat_synced(),
            |block, progress| block.opacity(pulse_opacity(progress)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
