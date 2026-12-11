//! Buttons joined into one control (shadcn `ButtonGroup`,
//! `ButtonGroupText` and `ButtonGroupSeparator`).
//!
//! Segments sit flush, horizontally or vertically. Only the outer corners
//! of the group are rounded, and neighbouring borders merge into one line.
//! GPUI can't restyle a finished `Button`, so the group draws its buttons
//! itself: add them with `.button(GroupButton::new(..))`, which takes the
//! same variants, sizes, focus handling and `on_click` as `Button`. Add a
//! text label with `.text(..)`, a divider with `.separator()`, and any
//! other element with `.child(..)` (it keeps its own styling).
//!
//! A horizontal group follows `cx.direction()`: in RTL the first segment
//! sits on the right and takes the right-hand rounded corners. Tab order
//! stays the logical order.
//!
//! ```text
//! ButtonGroup::new()
//!     .button(GroupButton::new("archive").label("Archive").variant(ButtonVariant::Outline))
//!     .button(GroupButton::new("report").label("Report").variant(ButtonVariant::Outline))
//!     .separator()
//!     .text("3 selected")
//! ```

use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, Corners, ElementId, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, point, px,
};

use crate::components::button::{ButtonSize, ButtonVariant};
use crate::components::direction::{ActiveDirection, Direction, DirectionalRow};
use crate::components::focus_ring::RING_WIDTH;
use crate::components::separator::Orientation;
use crate::theme::ActiveTheme;

/// Which outer corners segment `index` of `len` keeps rounded, in a group
/// laid out along `orientation` and read in `direction`.
pub fn segment_corners(
    index: usize,
    len: usize,
    orientation: Orientation,
    direction: Direction,
) -> Corners<bool> {
    match orientation {
        Orientation::Horizontal => {
            let visual = direction.visual_index(index, len);
            let (left, right) = (visual == 0, visual + 1 == len);
            Corners {
                top_left: left,
                bottom_left: left,
                top_right: right,
                bottom_right: right,
            }
        }
        Orientation::Vertical => {
            let (top, bottom) = (index == 0, index + 1 == len);
            Corners {
                top_left: top,
                top_right: top,
                bottom_left: bottom,
                bottom_right: bottom,
            }
        }
    }
}

/// Whether a bordered segment at `index` drops its leading border (left
/// in a row, top in a column) so it shares its neighbour's line instead of
/// doubling it. The leftmost (or topmost) segment keeps it.
pub fn drops_leading_border(
    index: usize,
    len: usize,
    orientation: Orientation,
    direction: Direction,
) -> bool {
    match orientation {
        Orientation::Horizontal => direction.visual_index(index, len) > 0,
        Orientation::Vertical => index > 0,
    }
}

/// The focus ring for a segment. Segments sit flush and GPUI paints later
/// siblings on top, so the usual outside ring would be covered by the next
/// segment. This one is drawn inside the segment's edge instead (an inset
/// shadow of the same width and color), so it always shows in full.
pub fn inset_ring_style(style: StyleRefinement, theme: &crate::theme::Theme) -> StyleRefinement {
    style
        .border_color(theme.colors.ring)
        .shadow(vec![BoxShadow {
            color: theme.colors.ring.opacity(0.5),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: RING_WIDTH,
            inset: true,
        }])
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A button inside a [`ButtonGroup`]; the same API as `Button`.
pub struct GroupButton {
    id: ElementId,
    label: Option<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    on_click: Option<ClickHandler>,
    focus_handle: Option<FocusHandle>,
    children: Vec<AnyElement>,
}

impl GroupButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            variant: ButtonVariant::Outline,
            size: ButtonSize::Default,
            disabled: false,
            on_click: None,
            focus_handle: None,
            children: Vec::new(),
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Outline by default, as in shadcn's examples.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// See `Button::track_focus`.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

/// Content after the label, e.g. an icon.
impl ParentElement for GroupButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

enum Segment {
    Button(GroupButton),
    Text(SharedString),
    Separator,
    Element(AnyElement),
}

#[derive(IntoElement, Default)]
pub struct ButtonGroup {
    orientation: Orientation,
    segments: Vec<Segment>,
}

impl ButtonGroup {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn vertical(self) -> Self {
        self.orientation(Orientation::Vertical)
    }

    pub fn button(mut self, button: GroupButton) -> Self {
        self.segments.push(Segment::Button(button));
        self
    }

    /// shadcn `ButtonGroupText`: a muted, bordered label segment.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.segments.push(Segment::Text(text.into()));
        self
    }

    /// shadcn `ButtonGroupSeparator`: a divider line between segments,
    /// e.g. between buttons with no border of their own.
    pub fn separator(mut self) -> Self {
        self.segments.push(Segment::Separator);
        self
    }
}

/// Any other element (an input, a select) as a segment, styled as is.
impl ParentElement for ButtonGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.segments
            .extend(elements.into_iter().map(Segment::Element));
    }
}

/// Rounds only the `keep` corners of `el`.
fn round<E: Styled>(el: E, keep: Corners<bool>, radius: Pixels) -> E {
    let r = |on: bool| if on { radius } else { px(0.) };
    el.rounded_tl(r(keep.top_left))
        .rounded_tr(r(keep.top_right))
        .rounded_bl(r(keep.bottom_left))
        .rounded_br(r(keep.bottom_right))
}

/// A 1px border on every side except the leading one if `drop`.
fn border<E: Styled>(el: E, drop: bool, orientation: Orientation) -> E {
    let el = el.border_1();
    match (drop, orientation) {
        (false, _) => el,
        (true, Orientation::Horizontal) => el.border_l_0(),
        (true, Orientation::Vertical) => el.border_t_0(),
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let direction = cx.direction();
        let orientation = self.orientation;
        let theme = cx.theme().clone();
        let len = self.segments.len();

        let group = div().flex();
        let group = match orientation {
            Orientation::Horizontal => group.row_direction(direction),
            Orientation::Vertical => group.flex_col(),
        };

        let segments = self.segments.into_iter().enumerate().map(|(i, segment)| {
            let corners = segment_corners(i, len, orientation, direction);
            let drop = drops_leading_border(i, len, orientation, direction);
            match segment {
                Segment::Element(el) => el,
                Segment::Separator => {
                    let line = div().flex_none().bg(theme.colors.input);
                    match orientation {
                        Orientation::Horizontal => line.w(px(1.)),
                        Orientation::Vertical => line.h(px(1.)),
                    }
                    .into_any_element()
                }
                Segment::Text(text) => {
                    border(round(div(), corners, theme.radius), drop, orientation)
                        .flex()
                        .items_center()
                        .px_4()
                        .border_color(theme.colors.input)
                        .bg(theme.colors.muted)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(text)
                        .into_any_element()
                }
                Segment::Button(button) => {
                    render_button(button, corners, drop, orientation, &theme, window, cx)
                }
            }
        });

        group.children(segments.collect::<Vec<_>>())
    }
}

fn render_button(
    button: GroupButton,
    corners: Corners<bool>,
    drop_border: bool,
    orientation: Orientation,
    theme: &crate::theme::Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    // As in `Button`: a disabled button takes no focus.
    let focus_handle = (!button.disabled).then(|| match button.focus_handle {
        Some(handle) => handle,
        None => window
            .use_keyed_state(button.id.clone(), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone(),
    });
    let colors = button.variant.colors(theme);

    let base = round(div().id(button.id), corners, theme.radius)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap_2()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .bg(colors.bg)
        .text_color(colors.fg);
    let base = match button.size {
        ButtonSize::Sm => base.h(px(32.)).px_3(),
        ButtonSize::Default => base.h(px(36.)).px_4(),
        ButtonSize::Lg => base.h(px(40.)).px_8(),
        ButtonSize::Icon => base.size(px(36.)),
    };
    let base = match colors.border {
        Some(color) => border(base, drop_border, orientation).border_color(color),
        None => base,
    };

    let el = match focus_handle {
        None => base.opacity(0.5).cursor_not_allowed(),
        Some(handle) => {
            let hover_bg = colors.hover_bg;
            let mut el = base
                .track_focus(&handle)
                .focus_visible({
                    let theme = theme.clone();
                    move |s| inset_ring_style(s, &theme)
                })
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg));
            if let Some(handler) = button.on_click {
                el = el.on_click(handler);
            }
            el
        }
    };
    el.children(button.label)
        .children(button.children)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::direction::set_direction;
    use gpui::{
        AppContext, Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render,
        TestAppContext, VisualTestContext, point,
    };
    use std::{cell::RefCell, rc::Rc};

    fn corners(c: Corners<bool>) -> [bool; 4] {
        [c.top_left, c.top_right, c.bottom_right, c.bottom_left]
    }

    #[test]
    fn only_outer_corners_are_rounded() {
        use Direction::*;
        use Orientation::*;
        let h = |i, d| corners(segment_corners(i, 3, Horizontal, d));
        // [top-left, top-right, bottom-right, bottom-left]
        assert_eq!(h(0, Ltr), [true, false, false, true]);
        assert_eq!(h(1, Ltr), [false; 4]);
        assert_eq!(h(2, Ltr), [false, true, true, false]);
        // RTL: the first segment is on the right.
        assert_eq!(h(0, Rtl), [false, true, true, false]);
        assert_eq!(h(2, Rtl), [true, false, false, true]);

        let v = |i| corners(segment_corners(i, 3, Vertical, Rtl));
        assert_eq!(
            v(0),
            [true, true, false, false],
            "direction doesn't flip columns"
        );
        assert_eq!(v(1), [false; 4]);
        assert_eq!(v(2), [false, false, true, true]);

        // A lone segment keeps every corner.
        for o in [Horizontal, Vertical] {
            assert_eq!(corners(segment_corners(0, 1, o, Ltr)), [true; 4]);
        }
    }

    #[test]
    fn neighbours_share_one_border_line() {
        use Direction::*;
        use Orientation::*;
        let drops = |o, d| {
            (0..3)
                .map(|i| drops_leading_border(i, 3, o, d))
                .collect::<Vec<_>>()
        };
        assert_eq!(drops(Horizontal, Ltr), [false, true, true]);
        // RTL: the last logical segment is leftmost and keeps its left edge.
        assert_eq!(drops(Horizontal, Rtl), [true, true, false]);
        assert_eq!(drops(Vertical, Rtl), [false, true, true]);
    }

    #[test]
    fn segment_ring_is_drawn_inside_so_neighbours_cannot_cover_it() {
        for theme in [crate::theme::Theme::light(), crate::theme::Theme::dark()] {
            let style = inset_ring_style(StyleRefinement::default(), &theme);
            assert_eq!(style.border_color, Some(theme.colors.ring));
            let shadows = style.box_shadow.unwrap();
            assert_eq!(shadows.len(), 1);
            let ring = &shadows[0];
            assert!(ring.inset, "inside the segment's own bounds");
            assert_eq!(ring.spread_radius, RING_WIDTH, "same width as other rings");
            assert_eq!(ring.color, theme.colors.ring.opacity(0.5));
            assert_eq!(ring.blur_radius, px(0.));
        }
    }

    type Log = Rc<RefCell<Vec<&'static str>>>;

    struct View {
        log: Log,
        orientation: Orientation,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let button = |name: &'static str| {
                let log = self.log.clone();
                GroupButton::new(name)
                    .label(name)
                    .size(ButtonSize::Icon)
                    .on_click(move |_, _, _| log.borrow_mut().push(name))
            };
            // A flex row shrink-wraps the group to its 108px of buttons.
            div().flex().child(
                ButtonGroup::new()
                    .orientation(self.orientation)
                    .button(button("a"))
                    .button(button("b").disabled(true))
                    .button(button("c")),
            )
        }
    }

    async fn open(
        cx: &mut TestAppContext,
        orientation: Orientation,
        direction: Direction,
    ) -> (VisualTestContext, Log) {
        cx.update(|cx| {
            crate::theme::init(cx);
            set_direction(direction, cx);
        });
        let log = Log::default();
        let view_log = log.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| View {
                        log: view_log,
                        orientation,
                    })
                })
            })
            .await
            .unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        (cx, log)
    }

    fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
        cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    }

    #[gpui::test]
    async fn segments_sit_flush_in_reading_order(cx: &mut TestAppContext) {
        // Three 36px icon buttons with no gap: centers at 18, 54 and 90.
        let (mut cx, log) = open(cx, Orientation::Horizontal, Direction::Ltr).await;
        click(&mut cx, 18., 18.);
        click(&mut cx, 54., 18.);
        click(&mut cx, 90., 18.);
        assert_eq!(
            *log.borrow(),
            ["a", "c"],
            "the disabled middle one ignores clicks"
        );
    }

    #[gpui::test]
    async fn rtl_puts_the_first_segment_on_the_right(cx: &mut TestAppContext) {
        let (mut cx, log) = open(cx, Orientation::Horizontal, Direction::Rtl).await;
        click(&mut cx, 18., 18.);
        assert_eq!(*log.borrow(), ["c"]);
        click(&mut cx, 90., 18.);
        assert_eq!(*log.borrow(), ["c", "a"]);
    }

    #[gpui::test]
    async fn vertical_groups_stack_top_to_bottom(cx: &mut TestAppContext) {
        let (mut cx, log) = open(cx, Orientation::Vertical, Direction::Rtl).await;
        click(&mut cx, 18., 18.);
        click(&mut cx, 18., 90.);
        assert_eq!(*log.borrow(), ["a", "c"]);
    }

    #[gpui::test]
    async fn tab_follows_logical_order_and_skips_disabled(cx: &mut TestAppContext) {
        for direction in [Direction::Ltr, Direction::Rtl] {
            let (mut cx, log) = open(cx, Orientation::Horizontal, direction).await;
            for _ in 0..3 {
                cx.update(|window, cx| window.focus_next(cx));
                cx.run_until_parked();
                let keystroke = Keystroke::parse("enter").unwrap();
                cx.simulate_event(KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                });
                cx.simulate_event(KeyUpEvent { keystroke });
            }
            assert_eq!(*log.borrow(), ["a", "c", "a"], "{direction:?}");
        }
    }
}
