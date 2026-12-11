//! The keyboard focus ring every interactive component draws: shadcn's
//! `focus-visible:border-ring focus-visible:ring-[3px] ring-ring/50`.
//!
//! GPUI has no CSS outline, so the ring is a box shadow with spread and no
//! blur. It sits outside the element and never changes its layout.

use gpui::{BoxShadow, InteractiveElement, Pixels, StyleRefinement, Styled, point, px};

use crate::theme::Theme;

/// How far the ring extends past the element's edge.
pub const RING_WIDTH: Pixels = px(3.);

/// The ring as a box shadow: the `ring` token at half opacity.
pub fn ring_shadow(theme: &Theme) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: theme.colors.ring.opacity(0.5),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: RING_WIDTH,
        inset: false,
    }]
}

/// Adds the ring (and the `ring`-colored border) to `style`. Use it inside
/// a style closure such as `.focus_visible(|s| ring_style(s, theme))`.
pub fn ring_style(style: StyleRefinement, theme: &Theme) -> StyleRefinement {
    style
        .border_color(theme.colors.ring)
        .shadow(ring_shadow(theme))
}

/// `.focus_ring(theme)` on any focusable element.
pub trait FocusRing: InteractiveElement + Sized {
    /// Draws the ring while the element is focused from the keyboard (the
    /// CSS `:focus-visible` rule: a mouse click focuses without a ring).
    /// The element must track a focus handle for this to apply.
    fn focus_ring(self, theme: &Theme) -> Self {
        let theme = theme.clone();
        self.focus_visible(move |style| ring_style(style, &theme))
    }
}

impl<E: InteractiveElement> FocusRing for E {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use gpui::{StyleRefinement, px};

    #[test]
    fn ring_shadow_is_a_spread_of_the_ring_token_in_both_themes() {
        for theme in [Theme::light(), Theme::dark()] {
            let shadows = ring_shadow(&theme);
            assert_eq!(shadows.len(), 1);
            let ring = &shadows[0];
            assert_eq!(ring.color, theme.colors.ring.opacity(0.5));
            assert_eq!(ring.spread_radius, RING_WIDTH);
            assert_eq!(ring.blur_radius, px(0.));
            assert_eq!(ring.offset, gpui::point(px(0.), px(0.)));
            assert!(!ring.inset, "the ring sits outside the element");
        }
    }

    #[test]
    fn ring_style_sets_border_and_shadow_from_the_theme() {
        let theme = Theme::dark();
        let style = ring_style(StyleRefinement::default(), &theme);
        assert_eq!(style.border_color, Some(theme.colors.ring));
        assert_eq!(style.box_shadow, Some(ring_shadow(&theme)));
    }
}
