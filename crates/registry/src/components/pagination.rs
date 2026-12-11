//! Page navigation (shadcn `Pagination` and its parts).
//!
//! `Pagination` builds the whole control from the current page and the
//! page count: Previous, the page links with ellipses where pages are
//! skipped, and Next. Previous and Next disable themselves at the ends.
//! Every link and button is a tab stop with a focus ring; Enter or Space
//! activates it. The parent owns the page and updates it in `on_change`.
//!
//! The parts (`PaginationContent`, `PaginationLink`, `PaginationPrevious`,
//! `PaginationNext`, `PaginationEllipsis`) are public for custom layouts.
//! [`page_items`] computes which pages to show.
//!
//! It follows `cx.direction()`: in RTL, Previous sits on the right and its
//! chevron points right. Tab order stays Previous, pages, Next.
//!
//! ```text
//! Pagination::new("results").page(self.page).total(20)
//!     .on_change(cx.listener(|this, page, _, cx| { this.page = *page; cx.notify(); }))
//! ```

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::components::button::ButtonVariant;
use crate::components::direction::{ActiveDirection, DirectionalRow};
use crate::components::focus_ring::FocusRing;
use crate::components::icon::{Icon, IconName};
use crate::theme::ActiveTheme;

/// One slot in the row of page links.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageItem {
    /// A 1-based page number.
    Page(usize),
    /// Two or more skipped pages.
    Ellipsis,
}

/// The pages to show for `current` of `total` (1-based), with `siblings`
/// pages either side of the current one. The first and last pages always
/// show, an ellipsis always hides at least two pages (one page shows as
/// itself), and once there are enough pages to need an ellipsis the row
/// keeps the same length wherever `current` is, so the controls don't jump
/// around. `current` is clamped into range; no pages gives an empty row.
pub fn page_items(current: usize, total: usize, siblings: usize) -> Vec<PageItem> {
    use PageItem::*;
    if total == 0 {
        return Vec::new();
    }
    let current = current.clamp(1, total);
    // First, last, current, its siblings and two ellipses.
    let slots = 2 * siblings + 5;
    if total <= slots {
        return (1..=total).map(Page).collect();
    }
    // Pages in the run at either end: everything but the far page and
    // one ellipsis.
    let end_run = slots - 2;
    let left = current.saturating_sub(siblings).max(1);
    let right = (current + siblings).min(total);
    let mut items = Vec::with_capacity(slots);
    if left <= 3 {
        items.extend((1..=end_run).map(Page));
        items.extend([Ellipsis, Page(total)]);
    } else if right >= total - 2 {
        items.extend([Page(1), Ellipsis]);
        items.extend((total - end_run + 1..=total).map(Page));
    } else {
        items.extend([Page(1), Ellipsis]);
        items.extend((left..=right).map(Page));
        items.extend([Ellipsis, Page(total)]);
    }
    items
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type ChangeHandler = std::rc::Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>;

/// The row that holds the parts, in reading direction.
#[derive(IntoElement, Default)]
pub struct PaginationContent {
    children: Vec<AnyElement>,
}

impl PaginationContent {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for PaginationContent {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PaginationContent {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .row_direction(cx.direction())
            .items_center()
            .gap_1()
            .children(self.children)
    }
}

/// The shared look of a link or button: ghost, or outline when active.
struct LinkBase {
    id: ElementId,
    active: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl LinkBase {
    fn new(id: ElementId) -> Self {
        Self {
            id,
            active: false,
            disabled: false,
            on_click: None,
        }
    }

    fn render(
        self,
        content: impl IntoIterator<Item = AnyElement>,
        square: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let focus = (!self.disabled).then(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| {
                    cx.focus_handle().tab_stop(true)
                })
                .read(cx)
                .clone()
        });
        let theme = cx.theme();
        let variant = if self.active {
            ButtonVariant::Outline
        } else {
            ButtonVariant::Ghost
        };
        let colors = variant.colors(theme);
        let base = div()
            .id(self.id)
            .flex()
            // Icon and label read in the app's direction too: in RTL,
            // Previous shows its chevron on the right of its label.
            .row_direction(cx.direction())
            .flex_none()
            .items_center()
            .justify_center()
            .gap_1()
            .h(px(36.))
            .rounded(theme.radius)
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .bg(colors.bg)
            .text_color(colors.fg);
        let base = if square {
            base.w(px(36.))
        } else {
            base.px_2p5()
        };
        let base = match colors.border {
            Some(border) => base.border_1().border_color(border),
            None => base,
        };
        let el = match focus {
            None => base.opacity(0.5).cursor_not_allowed(),
            Some(focus) => {
                let hover = colors.hover_bg;
                let mut el = base
                    .track_focus(&focus)
                    .focus_ring(theme)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover));
                if let Some(handler) = self.on_click {
                    el = el.on_click(handler);
                }
                el
            }
        };
        el.children(content).into_any_element()
    }
}

/// A link to one page; `active` marks the current page.
#[derive(IntoElement)]
pub struct PaginationLink {
    base: LinkBase,
    label: SharedString,
}

impl PaginationLink {
    /// `id` keys the link's focus handle; keep it stable across renders.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            base: LinkBase::new(id.into()),
            label: label.into(),
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.base.active = active;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.base.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for PaginationLink {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self.label.into_any_element();
        self.base.render([label], true, window, cx)
    }
}

macro_rules! step_link {
    ($name:ident, $text:literal, $ltr_icon:ident, $rtl_icon:ident, $icon_first:literal) => {
        #[derive(IntoElement)]
        pub struct $name {
            base: LinkBase,
        }

        impl $name {
            /// `id` keys the button's focus handle; keep it stable.
            pub fn new(id: impl Into<ElementId>) -> Self {
                Self {
                    base: LinkBase::new(id.into()),
                }
            }

            /// A disabled button is dimmed, skipped by Tab and ignores
            /// clicks and keys.
            pub fn disabled(mut self, disabled: bool) -> Self {
                self.base.disabled = disabled;
                self
            }

            pub fn on_click(
                mut self,
                handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
            ) -> Self {
                self.base.on_click = Some(Box::new(handler));
                self
            }
        }

        impl RenderOnce for $name {
            fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
                let icon = cx
                    .direction()
                    .pick(IconName::$ltr_icon, IconName::$rtl_icon);
                let icon = div()
                    .debug_selector(|| concat!(stringify!($name), "-icon").into())
                    .child(Icon::new(icon))
                    .into_any_element();
                let text = div()
                    .debug_selector(|| concat!(stringify!($name), "-label").into())
                    .child($text)
                    .into_any_element();
                let content = if $icon_first {
                    [icon, text]
                } else {
                    [text, icon]
                };
                self.base.render(content, false, window, cx)
            }
        }
    };
}

step_link!(
    PaginationPrevious,
    "Previous",
    ChevronLeft,
    ChevronRight,
    true
);
step_link!(PaginationNext, "Next", ChevronRight, ChevronLeft, false);

/// Stands in for skipped pages. Not focusable.
#[derive(IntoElement, Default)]
pub struct PaginationEllipsis;

impl PaginationEllipsis {
    pub fn new() -> Self {
        Self
    }
}

impl RenderOnce for PaginationEllipsis {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = cx.theme().colors.foreground;
        let dot = || div().size(px(3.)).rounded_full().bg(color);
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .size(px(36.))
            .child(dot())
            .child(dot())
            .child(dot())
    }
}

/// The whole control, built from the page and the page count.
#[derive(IntoElement)]
pub struct Pagination {
    id: ElementId,
    page: usize,
    total: usize,
    siblings: usize,
    on_change: Option<ChangeHandler>,
}

impl Pagination {
    /// `id` prefixes the focus keys of the links; keep it stable.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            page: 1,
            total: 1,
            siblings: 1,
            on_change: None,
        }
    }

    /// The current page, 1-based.
    pub fn page(mut self, page: usize) -> Self {
        self.page = page;
        self
    }

    /// How many pages there are.
    pub fn total(mut self, total: usize) -> Self {
        self.total = total;
        self
    }

    /// Pages shown either side of the current one (1 by default).
    pub fn siblings(mut self, siblings: usize) -> Self {
        self.siblings = siblings;
        self
    }

    /// Called with the page to go to.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for Pagination {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let total = self.total;
        let page = self.page.clamp(1, total.max(1));
        let key = |part: &str| ElementId::from(SharedString::from(format!("{}-{part}", self.id)));
        let go = |target: usize| {
            let on_change = self.on_change.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                if let Some(on_change) = &on_change {
                    on_change(&target, window, cx);
                }
            }
        };

        let mut content = PaginationContent::new().child(
            PaginationPrevious::new(key("previous"))
                .disabled(page <= 1)
                .on_click(go(page.saturating_sub(1))),
        );
        for item in page_items(page, total, self.siblings) {
            content = match item {
                PageItem::Page(n) => content.child(
                    PaginationLink::new(key(&format!("page-{n}")), n.to_string())
                        .active(n == page)
                        .on_click(go(n)),
                ),
                PageItem::Ellipsis => content.child(PaginationEllipsis::new()),
            };
        }
        content.child(
            PaginationNext::new(key("next"))
                .disabled(page >= total)
                .on_click(go(page + 1)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::direction::{Direction, set_direction};
    use PageItem::{Ellipsis as E, Page as P};
    use gpui::{
        AppContext, Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render,
        TestAppContext, VisualTestContext, point,
    };
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn few_pages_show_them_all() {
        assert_eq!(page_items(1, 0, 1), []);
        assert_eq!(page_items(1, 1, 1), [P(1)]);
        assert_eq!(page_items(4, 7, 1), (1..=7).map(P).collect::<Vec<_>>());
    }

    #[test]
    fn ellipses_appear_on_the_far_side_of_the_current_page() {
        assert_eq!(
            page_items(1, 10, 1),
            [P(1), P(2), P(3), P(4), P(5), E, P(10)]
        );
        assert_eq!(
            page_items(4, 10, 1),
            [P(1), P(2), P(3), P(4), P(5), E, P(10)]
        );
        assert_eq!(page_items(5, 10, 1), [P(1), E, P(4), P(5), P(6), E, P(10)]);
        assert_eq!(
            page_items(7, 10, 1),
            [P(1), E, P(6), P(7), P(8), P(9), P(10)]
        );
        assert_eq!(
            page_items(10, 10, 1),
            [P(1), E, P(6), P(7), P(8), P(9), P(10)]
        );
        assert_eq!(
            page_items(50, 100, 2),
            [P(1), E, P(48), P(49), P(50), P(51), P(52), E, P(100)]
        );
        assert_eq!(page_items(1, 10, 0), [P(1), P(2), P(3), E, P(10)]);
    }

    #[test]
    fn out_of_range_pages_are_clamped() {
        assert_eq!(page_items(0, 10, 1), page_items(1, 10, 1));
        assert_eq!(page_items(99, 10, 1), page_items(10, 10, 1));
    }

    #[test]
    fn every_row_is_well_formed() {
        for siblings in 0..=3 {
            let slots = 2 * siblings + 5;
            for total in 1..=30 {
                for current in 1..=total {
                    let items = page_items(current, total, siblings);
                    let ctx = format!("current {current} of {total}, siblings {siblings}");
                    assert_eq!(items.first(), Some(&P(1)), "{ctx}");
                    assert_eq!(items.last(), Some(&P(total)), "{ctx}");
                    assert!(items.contains(&P(current)), "{ctx}");
                    if total > slots {
                        assert_eq!(items.len(), slots, "constant length: {ctx}");
                    }
                    // Increasing, and every ellipsis hides two or more pages.
                    for (i, item) in items.iter().enumerate() {
                        if *item == E {
                            let (P(before), P(after)) = (items[i - 1], items[i + 1]) else {
                                panic!("ellipsis next to an ellipsis: {ctx}");
                            };
                            assert!(after - before >= 3, "{ctx}: {items:?}");
                        }
                    }
                    let pages: Vec<usize> = items
                        .iter()
                        .filter_map(|i| match i {
                            P(n) => Some(*n),
                            E => None,
                        })
                        .collect();
                    assert!(pages.windows(2).all(|w| w[0] < w[1]), "{ctx}: {items:?}");
                    // The current page's siblings are always shown.
                    for n in
                        current.saturating_sub(siblings).max(1)..=(current + siblings).min(total)
                    {
                        assert!(pages.contains(&n), "{ctx}: missing {n}");
                    }
                }
            }
        }
    }

    struct View {
        page: usize,
        requests: Rc<RefCell<Vec<usize>>>,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let requests = self.requests.clone();
            div().flex().items_start().child(
                Pagination::new("p")
                    .page(self.page)
                    .total(3)
                    .on_change(move |page, _, _| requests.borrow_mut().push(*page)),
            )
        }
    }

    async fn open(
        cx: &mut TestAppContext,
        page: usize,
        direction: Direction,
    ) -> (VisualTestContext, Rc<RefCell<Vec<usize>>>) {
        cx.update(|cx| {
            crate::theme::init(cx);
            set_direction(direction, cx);
        });
        let requests = Rc::new(RefCell::new(Vec::new()));
        let view_requests = requests.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| View {
                        page,
                        requests: view_requests,
                    })
                })
            })
            .await
            .unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        (cx, requests)
    }

    fn tab_and_press(cx: &mut VisualTestContext, key: &'static str) {
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }

    fn click(cx: &mut VisualTestContext, x: f32) {
        cx.simulate_click(point(px(x), px(18.)), Modifiers::none());
    }

    #[gpui::test]
    async fn previous_and_next_step_and_disable_at_the_ends(cx: &mut TestAppContext) {
        // Page 1 of 3: Previous (leftmost) is disabled.
        let (mut cx, requests) = open(cx, 1, Direction::Ltr).await;
        click(&mut cx, 5.);
        assert_eq!(*requests.borrow(), [] as [usize; 0]);
        // Tab skips Previous: it lands on page 1, then 2, 3 and Next.
        for _ in 0..4 {
            tab_and_press(&mut cx, "enter");
        }
        assert_eq!(*requests.borrow(), [1, 2, 3, 2]);
    }

    #[gpui::test]
    async fn last_page_disables_next(cx: &mut TestAppContext) {
        let (mut cx, requests) = open(cx, 3, Direction::Ltr).await;
        // Previous, pages 1..3; Next is skipped, so the fifth Tab wraps to
        // Previous again.
        for _ in 0..5 {
            tab_and_press(&mut cx, "space");
        }
        assert_eq!(*requests.borrow(), [2, 1, 2, 3, 2]);
    }

    #[gpui::test]
    async fn rtl_puts_next_on_the_left(cx: &mut TestAppContext) {
        let (mut cx, requests) = open(cx, 2, Direction::Rtl).await;
        click(&mut cx, 5.);
        assert_eq!(*requests.borrow(), [3], "leftmost is Next in RTL");
        // Tab order is still Previous first.
        tab_and_press(&mut cx, "enter");
        assert_eq!(*requests.borrow(), [3, 1]);
    }

    #[gpui::test]
    async fn ltr_puts_previous_on_the_left(cx: &mut TestAppContext) {
        let (mut cx, requests) = open(cx, 2, Direction::Ltr).await;
        click(&mut cx, 5.);
        assert_eq!(*requests.borrow(), [1]);
    }

    /// Whether `name`'s chevron sits before (left of) its label.
    fn icon_is_left(cx: &mut VisualTestContext, name: &'static str) -> bool {
        let (icon, label) = match name {
            "previous" => ("PaginationPrevious-icon", "PaginationPrevious-label"),
            _ => ("PaginationNext-icon", "PaginationNext-label"),
        };
        let icon = cx.debug_bounds(icon).unwrap();
        let label = cx.debug_bounds(label).unwrap();
        icon.right() <= label.left()
    }

    #[gpui::test]
    async fn chevrons_sit_on_the_outer_side_in_both_directions(cx: &mut TestAppContext) {
        // LTR: "‹ Previous ... Next ›".
        let (mut cx, _) = open(cx, 2, Direction::Ltr).await;
        assert!(icon_is_left(&mut cx, "previous"));
        assert!(!icon_is_left(&mut cx, "next"));
    }

    #[gpui::test]
    async fn rtl_mirrors_icon_and_label_inside_previous_and_next(cx: &mut TestAppContext) {
        // RTL: "‹ Next ... Previous ›" — each chevron on the outer side.
        let (mut cx, _) = open(cx, 2, Direction::Rtl).await;
        assert!(!icon_is_left(&mut cx, "previous"), "Previous ›");
        assert!(icon_is_left(&mut cx, "next"), "‹ Next");
    }
}
