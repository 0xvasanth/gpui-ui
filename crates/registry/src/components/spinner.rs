//! A spinning loading indicator (shadcn `Spinner`).
//!
//! The `loader` icon's open arc, turning once a second with GPUI's
//! animation. Spinners share one app-wide clock, so several on screen turn
//! in step, and they stand still when the app asks for reduced motion.
//! 16px in the inherited text color by default.
//!
//! ```text
//! div().flex().gap_2().child(Spinner::new()).child("Saving")
//! Spinner::new().size(px(32.)).color(cx.theme().colors.primary)
//! ```

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, Hsla, IntoElement, ParentElement, Pixels, RenderOnce, Styled,
    Window, canvas, div, px,
};

use crate::components::icon::{IconName, Shape, path};

/// One full turn.
pub const PERIOD: Duration = Duration::from_millis(1000);

/// The arc's start angle in degrees after `progress` (0..1) of a turn,
/// starting from the icon's resting angle.
pub fn start_angle(rest: f32, progress: f32) -> f32 {
    (rest + 360. * progress.clamp(0., 1.)).rem_euclid(360.)
}

/// The loader icon's arc, turned to start at `start` degrees.
fn arc_at(start: f32) -> Shape {
    match IconName::Loader.shapes() {
        [
            Shape::Arc {
                cx, cy, r, sweep, ..
            },
        ] => Shape::Arc {
            cx: *cx,
            cy: *cy,
            r: *r,
            start,
            sweep: *sweep,
        },
        // The loader icon is a single arc; draw a full circle otherwise.
        _ => Shape::Circle {
            cx: 12.,
            cy: 12.,
            r: 9.,
        },
    }
}

#[derive(IntoElement)]
pub struct Spinner {
    size: Pixels,
    color: Option<Hsla>,
}

impl Spinner {
    pub fn new() -> Self {
        Self {
            size: px(16.),
            color: None,
        }
    }

    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into();
        self
    }

    /// A fixed color instead of the inherited text color.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Spinner {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let color = self.color;
        let rest = match IconName::Loader.shapes() {
            [Shape::Arc { start, .. }] => *start,
            _ => 0.,
        };
        div().flex_none().size(self.size).with_animation(
            "spinner",
            Animation::new(PERIOD).repeat_synced(),
            move |frame, progress| {
                let shape = arc_at(start_angle(rest, progress));
                frame.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let color = color.unwrap_or_else(|| window.text_style().color);
                            if let Ok(arc) = path(&shape, bounds).build() {
                                window.paint_path(arc, color);
                            }
                        },
                    )
                    .size_full(),
                )
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, size};

    #[test]
    fn one_period_is_one_clockwise_turn() {
        assert_eq!(start_angle(0., 0.), 0.);
        assert_eq!(start_angle(0., 0.25), 90.);
        assert_eq!(start_angle(0., 0.5), 180.);
        assert_eq!(start_angle(0., 1.), 0., "ends where it started");
        // From a resting angle, wrapped into 0..360.
        assert_eq!(start_angle(300., 0.25), 30.);
        // Overshooting easing input is clamped, never a jump.
        assert_eq!(start_angle(0., 1.5), 0.);
        assert_eq!(start_angle(0., -0.5), 0.);
    }

    #[test]
    fn the_arc_keeps_the_loader_geometry_at_every_angle() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(16.), px(16.)));
        for step in 0..12 {
            let shape = arc_at(step as f32 * 30.);
            let Shape::Arc { sweep, r, .. } = shape else {
                panic!("not an arc: {shape:?}");
            };
            assert_eq!(sweep, 300.);
            assert_eq!(r, 9.);
            path(&shape, bounds).build().unwrap();
        }
    }
}
