//! The path to the current page (shadcn `Breadcrumb` and its parts).
//!
//! `Breadcrumb` is the list (shadcn's `Breadcrumb` + `BreadcrumbList`).
//! Put in it, in reading order: `BreadcrumbLink`s to earlier pages,
//! `BreadcrumbSeparator`s between them, an optional `BreadcrumbEllipsis`
//! for collapsed levels, and the `BreadcrumbPage` you are on. Links with
//! `on_click` take keyboard focus (Tab, then Enter or Space); a link
//! without one is plain text, and the current page is never focusable.
//!
//! It follows `cx.direction()`: in RTL the trail starts on the right and
//! the separator chevrons point left. Tab order stays the reading order.
//!
//! ```text
//! Breadcrumb::new()
//!     .child(BreadcrumbLink::new("home", "Home").on_click(|_, _, cx| go_home(cx)))
//!     .child(BreadcrumbSeparator::new())
//!     .child(BreadcrumbEllipsis::new().on_click("more", |_, _, cx| open_menu(cx)))
//!     .child(BreadcrumbSeparator::new())
//!     .child(BreadcrumbPage::new("Breadcrumb"))
//! ```

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::components::direction::{ActiveDirection, Direction, DirectionalRow};
use crate::components::focus_ring::FocusRing;
use crate::components::icon::{Icon, IconName};
use crate::theme::ActiveTheme;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// The default separator's chevron: it points along the reading direction.
pub fn separator_icon(direction: Direction) -> IconName {
    direction.pick(IconName::ChevronRight, IconName::ChevronLeft)
}

/// The trail.
#[derive(IntoElement, Default)]
pub struct Breadcrumb {
    children: Vec<AnyElement>,
}

impl Breadcrumb {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for Breadcrumb {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Breadcrumb {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .row_direction(cx.direction())
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .text_sm()
            .text_color(cx.theme().colors.muted_foreground)
            .children(self.children)
    }
}

/// A link to an earlier page: muted, foreground on hover, focusable.
#[derive(IntoElement)]
pub struct BreadcrumbLink {
    id: ElementId,
    label: SharedString,
    on_click: Option<ClickHandler>,
}

impl BreadcrumbLink {
    /// `id` keys the link's focus handle; keep it stable across renders.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on_click: None,
        }
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for BreadcrumbLink {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let link = div()
            .id(self.id.clone())
            .rounded(cx.theme().radius_sm)
            .child(self.label);
        // A link with nowhere to go is plain text: no focus, no hover.
        let Some(handler) = self.on_click else {
            return link;
        };
        let focus = window
            .use_keyed_state(self.id, cx, |_, cx| cx.focus_handle().tab_stop(true))
            .read(cx)
            .clone();
        let theme = cx.theme();
        let hover = theme.colors.foreground;
        link.track_focus(&focus)
            .focus_ring(theme)
            .cursor_pointer()
            .hover(move |s| s.text_color(hover))
            .on_click(handler)
    }
}

/// The page you are on: foreground text, not a link.
#[derive(IntoElement)]
pub struct BreadcrumbPage {
    label: SharedString,
}

impl BreadcrumbPage {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

impl RenderOnce for BreadcrumbPage {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .text_color(cx.theme().colors.foreground)
            .child(self.label)
    }
}

/// Goes between items. A chevron by default; any element via `.child`.
#[derive(IntoElement, Default)]
pub struct BreadcrumbSeparator {
    children: Vec<AnyElement>,
}

impl BreadcrumbSeparator {
    pub fn new() -> Self {
        Self::default()
    }
}

/// A custom separator (e.g. a slash) instead of the chevron.
impl ParentElement for BreadcrumbSeparator {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for BreadcrumbSeparator {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let separator = div().flex().items_center();
        if self.children.is_empty() {
            separator.child(Icon::new(separator_icon(cx.direction())).size(px(14.)))
        } else {
            separator.children(self.children)
        }
    }
}

/// Stands in for collapsed levels. With `on_click` (e.g. to open a menu of
/// them) it is a focusable button.
#[derive(IntoElement, Default)]
pub struct BreadcrumbEllipsis {
    on_click: Option<(ElementId, ClickHandler)>,
}

impl BreadcrumbEllipsis {
    pub fn new() -> Self {
        Self::default()
    }

    /// `id` keys the button's focus handle; keep it stable across renders.
    pub fn on_click(
        mut self,
        id: impl Into<ElementId>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some((id.into(), Box::new(handler)));
        self
    }
}

impl RenderOnce for BreadcrumbEllipsis {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let dot = || {
            div()
                .size(px(3.))
                .rounded_full()
                .bg(theme.colors.muted_foreground)
        };
        let ellipsis = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .size(px(36.))
            .rounded(theme.radius)
            .child(dot())
            .child(dot())
            .child(dot());
        match self.on_click {
            None => ellipsis.into_any_element(),
            Some((id, handler)) => {
                let focus = window
                    .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
                    .read(cx)
                    .clone();
                let theme = cx.theme();
                let hover = theme.colors.accent;
                ellipsis
                    .id(id)
                    .track_focus(&focus)
                    .focus_ring(theme)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(handler)
                    .into_any_element()
            }
        }
    }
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

    #[test]
    fn separator_points_along_the_reading_direction() {
        assert_eq!(separator_icon(Direction::Ltr), IconName::ChevronRight);
        assert_eq!(separator_icon(Direction::Rtl), IconName::ChevronLeft);
    }

    type Log = Rc<RefCell<Vec<&'static str>>>;

    struct View {
        log: Log,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = |name: &'static str| {
                let log = self.log.clone();
                move |_: &ClickEvent, _: &mut Window, _: &mut App| log.borrow_mut().push(name)
            };
            div().w(px(400.)).child(
                Breadcrumb::new()
                    .child(BreadcrumbLink::new("home", "Home").on_click(log("home")))
                    .child(BreadcrumbSeparator::new())
                    .child(BreadcrumbEllipsis::new().on_click("more", log("more")))
                    .child(BreadcrumbSeparator::new())
                    // No on_click: plain text, not a tab stop.
                    .child(BreadcrumbLink::new("inert", "Docs"))
                    .child(BreadcrumbSeparator::new())
                    .child(BreadcrumbPage::new("Current")),
            )
        }
    }

    async fn open(cx: &mut TestAppContext, direction: Direction) -> (VisualTestContext, Log) {
        cx.update(|cx| {
            crate::theme::init(cx);
            set_direction(direction, cx);
        });
        let log = Log::default();
        let view_log = log.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| View { log: view_log })
                })
            })
            .await
            .unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        (cx, log)
    }

    fn tab(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
    }

    fn press(cx: &mut VisualTestContext, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }

    #[gpui::test]
    async fn links_click_and_the_trail_starts_on_the_left_in_ltr(cx: &mut TestAppContext) {
        let (mut cx, log) = open(cx, Direction::Ltr).await;
        // "Home" is the first thing on the left; the ellipsis box is 36px
        // tall, so y = 18 is the row's middle.
        cx.simulate_click(point(px(5.), px(18.)), Modifiers::none());
        assert_eq!(*log.borrow(), ["home"]);
        // The right end of the row is empty in LTR.
        cx.simulate_click(point(px(395.), px(18.)), Modifiers::none());
        assert_eq!(*log.borrow(), ["home"]);
    }

    #[gpui::test]
    async fn rtl_mirrors_the_trail(cx: &mut TestAppContext) {
        let (mut cx, log) = open(cx, Direction::Rtl).await;
        // "Home" now starts the trail at the right edge.
        cx.simulate_click(point(px(395.), px(18.)), Modifiers::none());
        assert_eq!(*log.borrow(), ["home"]);
        cx.simulate_click(point(px(5.), px(18.)), Modifiers::none());
        assert_eq!(*log.borrow(), ["home"], "the left end is empty in RTL");
    }

    #[gpui::test]
    async fn tab_visits_links_in_reading_order_and_skips_the_page(cx: &mut TestAppContext) {
        for direction in [Direction::Ltr, Direction::Rtl] {
            let (mut cx, log) = open(cx, direction).await;
            tab(&mut cx);
            press(&mut cx, "enter");
            tab(&mut cx);
            press(&mut cx, "space");
            // Only two tab stops: Tab wraps back to "Home".
            tab(&mut cx);
            press(&mut cx, "enter");
            assert_eq!(*log.borrow(), ["home", "more", "home"], "{direction:?}");
        }
    }

    #[gpui::test]
    async fn a_link_without_a_handler_is_not_a_tab_stop(cx: &mut TestAppContext) {
        let (mut cx, _) = open(cx, Direction::Ltr).await;
        let mut stops = Vec::new();
        for _ in 0..4 {
            tab(&mut cx);
            stops.push(cx.update(|window, cx| window.focused(cx)).unwrap());
        }
        // Home, the ellipsis, then straight back to Home: "Docs" (no
        // on_click) and the current page are skipped.
        assert_ne!(stops[0], stops[1]);
        assert_eq!(stops[2], stops[0]);
        assert_eq!(stops[3], stops[1]);
    }
}
