//! Reading direction (shadcn `DirectionProvider`): left-to-right or
//! right-to-left.
//!
//! The direction is an app-wide [`Direction`] global. Components that lay
//! things out from a start edge to an end edge (breadcrumb, pagination,
//! button group) read it with `cx.direction()` and mirror their row in RTL:
//! the first item sits on the right and "previous" arrows point right. The
//! logical order (and so the Tab order) never changes. Text shaping itself
//! is whatever GPUI provides.
//!
//! ```text
//! direction::set_direction(Direction::Rtl, cx);
//! let rtl = cx.direction().is_rtl();
//! div().flex().row_direction(cx.direction()).children(items)
//! ```

use gpui::{App, Global, Styled};

/// Which way a row of content reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Left to right: start is the left edge.
    #[default]
    Ltr,
    /// Right to left: start is the right edge.
    Rtl,
}

impl Global for Direction {}

/// A physical side of a horizontal row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Direction {
    pub fn is_rtl(self) -> bool {
        self == Direction::Rtl
    }

    /// The other direction.
    pub fn flipped(self) -> Self {
        match self {
            Direction::Ltr => Direction::Rtl,
            Direction::Rtl => Direction::Ltr,
        }
    }

    /// The physical side where a row starts.
    pub fn start(self) -> Side {
        match self {
            Direction::Ltr => Side::Left,
            Direction::Rtl => Side::Right,
        }
    }

    /// The physical side where a row ends.
    pub fn end(self) -> Side {
        match self {
            Direction::Ltr => Side::Right,
            Direction::Rtl => Side::Left,
        }
    }

    /// Picks the value for the start edge: `ltr` in LTR, `rtl` in RTL.
    /// Use it for anything that points along the reading direction, e.g. a
    /// "next" chevron: `dir.pick(ChevronRight, ChevronLeft)`.
    pub fn pick<T>(self, ltr: T, rtl: T) -> T {
        match self {
            Direction::Ltr => ltr,
            Direction::Rtl => rtl,
        }
    }

    /// The visual (left to right) position of logical item `index` in a
    /// row of `len` items.
    pub fn visual_index(self, index: usize, len: usize) -> usize {
        debug_assert!(index < len);
        match self {
            Direction::Ltr => index,
            Direction::Rtl => len - 1 - index,
        }
    }
}

/// `cx.direction()`: the app's reading direction, LTR until set.
pub trait ActiveDirection {
    fn direction(&self) -> Direction;
}

impl ActiveDirection for App {
    fn direction(&self) -> Direction {
        self.try_global::<Direction>().copied().unwrap_or_default()
    }
}

/// Sets the app's reading direction and redraws every window.
pub fn set_direction(direction: Direction, cx: &mut App) {
    cx.set_global(direction);
    cx.refresh_windows();
}

/// Installs the default direction (LTR).
pub fn init(cx: &mut App) {
    if !cx.has_global::<Direction>() {
        cx.set_global(Direction::default());
    }
}

/// `.row_direction(dir)` on a flex container: a row that starts on the
/// start edge of `dir`.
pub trait DirectionalRow: Styled + Sized {
    fn row_direction(self, direction: Direction) -> Self {
        match direction {
            Direction::Ltr => self.flex_row(),
            Direction::Rtl => self.flex_row_reverse(),
        }
    }
}

impl<E: Styled> DirectionalRow for E {}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
        TestAppContext, VisualTestContext, Window, div, px,
    };

    #[test]
    fn start_and_end_swap_sides_in_rtl() {
        assert_eq!(Direction::Ltr.start(), Side::Left);
        assert_eq!(Direction::Ltr.end(), Side::Right);
        assert_eq!(Direction::Rtl.start(), Side::Right);
        assert_eq!(Direction::Rtl.end(), Side::Left);
        assert_eq!(Direction::Ltr.flipped(), Direction::Rtl);
        assert_eq!(Direction::Rtl.flipped().flipped(), Direction::Rtl);
    }

    #[test]
    fn visual_index_mirrors_the_row_in_rtl() {
        let ltr: Vec<usize> = (0..4).map(|i| Direction::Ltr.visual_index(i, 4)).collect();
        let rtl: Vec<usize> = (0..4).map(|i| Direction::Rtl.visual_index(i, 4)).collect();
        assert_eq!(ltr, [0, 1, 2, 3]);
        assert_eq!(rtl, [3, 2, 1, 0]);
        assert_eq!(Direction::Rtl.visual_index(0, 1), 0);
    }

    #[test]
    fn pick_chooses_by_direction() {
        assert_eq!(Direction::Ltr.pick("→", "←"), "→");
        assert_eq!(Direction::Rtl.pick("→", "←"), "←");
    }

    struct Row;

    impl Render for Row {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .w(px(300.))
                .row_direction(cx.direction())
                .child(div().debug_selector(|| "first".into()).size(px(50.)))
                .child(div().debug_selector(|| "second".into()).size(px(50.)))
        }
    }

    #[gpui::test]
    async fn the_global_defaults_to_ltr_and_mirrors_rows_when_set(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert_eq!(cx.direction(), Direction::Ltr, "LTR before init");
            init(cx);
            assert_eq!(cx.direction(), Direction::Ltr);
        });
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| Row)))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        let first = cx.debug_bounds("first").unwrap();
        let second = cx.debug_bounds("second").unwrap();
        assert_eq!(first.origin.x, px(0.));
        assert!(second.origin.x > first.origin.x);

        cx.update(|_, cx| set_direction(Direction::Rtl, cx));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(cx.direction().is_rtl()));
        let first = cx.debug_bounds("first").unwrap();
        let second = cx.debug_bounds("second").unwrap();
        assert_eq!(
            first.origin.x,
            px(250.),
            "the first item starts on the right"
        );
        assert!(second.origin.x < first.origin.x);

        // init doesn't reset a direction the app already chose.
        cx.update(|_, cx| {
            init(cx);
            assert_eq!(cx.direction(), Direction::Rtl);
        });
    }
}
