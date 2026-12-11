//! A flexible row for a list entry: media, title and description, and
//! actions (shadcn `Item` and its parts).
//!
//! `Item` has three variants (default, outline, muted) and two sizes.
//! Inside it go `ItemMedia` (an icon tile or image), `ItemContent` (with
//! `ItemTitle` and `ItemDescription`) and `ItemActions`; `ItemHeader` and
//! `ItemFooter` take a full row above or below. `ItemGroup` stacks items,
//! with `ItemSeparator` between them. Give an item `on_click` to make the
//! whole row a link: it then takes focus, draws the ring and activates
//! with Enter or Space. Clicks on controls inside `ItemActions` stay with
//! those controls and don't also activate the item.
//!
//! ```text
//! Item::new().variant(ItemVariant::Outline)
//!     .child(ItemMedia::icon(IconName::Check))
//!     .child(ItemContent::new()
//!         .child(ItemTitle::new("Your profile has been verified."))
//!         .child(ItemDescription::new("All checks passed.")))
//!     .child(ItemActions::new().child(Button::new("review").label("Review")))
//! ```

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Refineable, RenderOnce, SharedString, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, div, px, relative, transparent_black,
};

use crate::components::focus_ring::FocusRing;
use crate::components::icon::{Icon, IconName};
use crate::components::separator::Separator;
use crate::theme::{ActiveTheme, Theme};

macro_rules! container {
    ($name:ident) => {
        impl ParentElement for $name {
            fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
                self.children.extend(elements);
            }
        }

        impl Styled for $name {
            fn style(&mut self) -> &mut StyleRefinement {
                &mut self.style
            }
        }
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemVariant {
    /// No background or border.
    #[default]
    Default,
    /// A border.
    Outline,
    /// A muted background.
    Muted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemSize {
    #[default]
    Default,
    Sm,
}

/// Resolved colors for an item variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemColors {
    pub bg: Hsla,
    pub border: Hsla,
    /// Background while a clickable item is hovered.
    pub hover_bg: Hsla,
}

impl ItemVariant {
    pub fn colors(self, theme: &Theme) -> ItemColors {
        let c = &theme.colors;
        let hover_bg = c.accent.opacity(0.5);
        match self {
            Self::Default => ItemColors {
                bg: transparent_black(),
                border: transparent_black(),
                hover_bg,
            },
            Self::Outline => ItemColors {
                bg: transparent_black(),
                border: c.border,
                hover_bg,
            },
            Self::Muted => ItemColors {
                bg: c.muted.opacity(0.5),
                border: transparent_black(),
                hover_bg,
            },
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement, Default)]
pub struct Item {
    variant: ItemVariant,
    size: ItemSize,
    on_click: Option<(ElementId, ClickHandler)>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Item {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn variant(mut self, variant: ItemVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ItemSize) -> Self {
        self.size = size;
        self
    }

    /// Makes the whole item a link. `id` keys its focus handle, so keep it
    /// stable across renders.
    pub fn on_click(
        mut self,
        id: impl Into<ElementId>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some((id.into(), Box::new(handler)));
        self
    }
}

container!(Item);

impl RenderOnce for Item {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let colors = self.variant.colors(&theme);
        let item = div()
            .flex()
            .flex_wrap()
            .items_center()
            .rounded(theme.radius)
            .border_1()
            .border_color(colors.border)
            .bg(colors.bg)
            .text_sm();
        let mut item = match self.size {
            ItemSize::Default => item.p_4().gap_4(),
            ItemSize::Sm => item.py_3().px_4().gap_2p5(),
        };
        item.style().refine(&self.style);
        let item = item.children(self.children);

        match self.on_click {
            None => item.into_any_element(),
            Some((id, handler)) => {
                let focus = window
                    .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
                    .read(cx)
                    .clone();
                let hover_bg = colors.hover_bg;
                item.id(id)
                    .track_focus(&focus)
                    .focus_ring(&theme)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(handler)
                    .into_any_element()
            }
        }
    }
}

/// shadcn `ItemMedia`'s variants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemMediaVariant {
    /// The content as is.
    #[default]
    Default,
    /// A 32px bordered, muted tile for an icon.
    Icon,
    /// A 40px rounded frame that clips an image.
    Image,
}

#[derive(IntoElement, Default)]
pub struct ItemMedia {
    variant: ItemMediaVariant,
    children: Vec<AnyElement>,
}

impl ItemMedia {
    pub fn new() -> Self {
        Self::default()
    }

    /// `icon` in a bordered tile.
    pub fn icon(icon: IconName) -> Self {
        Self::new()
            .variant(ItemMediaVariant::Icon)
            .child(Icon::new(icon).size(px(16.)))
    }

    pub fn variant(mut self, variant: ItemMediaVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl ParentElement for ItemMedia {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ItemMedia {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let media = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap_2();
        match self.variant {
            ItemMediaVariant::Default => media,
            ItemMediaVariant::Icon => media
                .size(px(32.))
                .rounded(theme.radius_sm)
                .border_1()
                .border_color(theme.colors.border)
                .bg(theme.colors.muted),
            ItemMediaVariant::Image => media
                .size(px(40.))
                .rounded(theme.radius_sm)
                .overflow_hidden(),
        }
        .children(self.children)
    }
}

/// Title and description, taking the row's free space.
#[derive(IntoElement, Default)]
pub struct ItemContent {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl ItemContent {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(ItemContent);

impl RenderOnce for ItemContent {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut content = div().flex().flex_col().flex_1().min_w_0().gap_1();
        content.style().refine(&self.style);
        content.children(self.children)
    }
}

#[derive(IntoElement)]
pub struct ItemTitle {
    text: SharedString,
    children: Vec<AnyElement>,
}

impl ItemTitle {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            children: Vec::new(),
        }
    }
}

/// Elements after the title text, e.g. a badge.
impl ParentElement for ItemTitle {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ItemTitle {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.375))
            .child(self.text)
            .children(self.children)
    }
}

/// Muted text, at most two lines.
#[derive(IntoElement)]
pub struct ItemDescription {
    text: SharedString,
}

impl ItemDescription {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for ItemDescription {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .text_sm()
            .line_height(relative(1.5))
            .line_clamp(2)
            .text_color(cx.theme().colors.muted_foreground)
            .child(self.text)
    }
}

/// Buttons or other controls at the end of the row.
#[derive(IntoElement, Default)]
pub struct ItemActions {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl ItemActions {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(ItemActions);

impl RenderOnce for ItemActions {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        // A press on an action is the action's alone: stop it here, after
        // the action's own handlers ran, so a clickable Item around it
        // doesn't also fire.
        let mut actions = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        actions.style().refine(&self.style);
        actions.children(self.children)
    }
}

/// A full-width row above the item's main row (e.g. an image).
#[derive(IntoElement, Default)]
pub struct ItemHeader {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl ItemHeader {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(ItemHeader);

impl RenderOnce for ItemHeader {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        full_row(self.style, self.children)
    }
}

/// A full-width row below the item's main row.
#[derive(IntoElement, Default)]
pub struct ItemFooter {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl ItemFooter {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(ItemFooter);

impl RenderOnce for ItemFooter {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        full_row(self.style, self.children)
    }
}

fn full_row(style: StyleRefinement, children: Vec<AnyElement>) -> impl IntoElement {
    let mut row = div()
        .flex()
        .flex_basis(relative(1.))
        .items_center()
        .justify_between()
        .gap_2();
    row.style().refine(&style);
    row.children(children)
}

/// Items stacked in a column.
#[derive(IntoElement, Default)]
pub struct ItemGroup {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl ItemGroup {
    pub fn new() -> Self {
        Self::default()
    }
}

container!(ItemGroup);

impl RenderOnce for ItemGroup {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut group = div().flex().flex_col();
        group.style().refine(&self.style);
        group.children(self.children)
    }
}

/// A horizontal line between items in a group.
#[derive(IntoElement, Default)]
pub struct ItemSeparator;

impl ItemSeparator {
    pub fn new() -> Self {
        Self
    }
}

impl RenderOnce for ItemSeparator {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        Separator::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render,
        TestAppContext, VisualTestContext, point,
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn variants_differ_only_where_shadcn_says() {
        for t in [Theme::light(), Theme::dark()] {
            let default = ItemVariant::Default.colors(&t);
            let outline = ItemVariant::Outline.colors(&t);
            let muted = ItemVariant::Muted.colors(&t);
            assert_eq!(default.bg.a, 0.);
            assert_eq!(default.border.a, 0.);
            assert_eq!(outline.border, t.colors.border);
            assert_eq!(outline.bg.a, 0.);
            assert_eq!(muted.bg, t.colors.muted.opacity(0.5));
            assert_eq!(muted.border.a, 0.);
        }
    }

    struct View {
        clicks: Rc<Cell<u32>>,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            ItemGroup::new()
                .w(px(300.))
                .child(
                    Item::new()
                        .h(px(60.))
                        .child(ItemContent::new().child(ItemTitle::new("Static"))),
                )
                .child(ItemSeparator::new())
                .child(
                    Item::new()
                        .h(px(60.))
                        .variant(ItemVariant::Outline)
                        .on_click("link", move |_, _, _| clicks.set(clicks.get() + 1))
                        .child(ItemContent::new().child(ItemTitle::new("Link"))),
                )
        }
    }

    /// A link item with a clickable action inside it.
    struct WithAction {
        item: Rc<Cell<u32>>,
        action: Rc<Cell<u32>>,
    }

    impl Render for WithAction {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (item, action) = (self.item.clone(), self.action.clone());
            div().w(px(300.)).child(
                Item::new()
                    .on_click("row", move |_, _, _| item.set(item.get() + 1))
                    .child(ItemContent::new().child(ItemTitle::new("Row")))
                    .child(
                        ItemActions::new().child(
                            div()
                                .id("action")
                                .debug_selector(|| "action".into())
                                .size(px(40.))
                                .on_click(move |_, _, _| action.set(action.get() + 1)),
                        ),
                    ),
            )
        }
    }

    #[gpui::test]
    async fn clicking_an_action_does_not_also_click_the_item(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let (item, action) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let (view_item, view_action) = (item.clone(), action.clone());
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| WithAction {
                        item: view_item,
                        action: view_action,
                    })
                })
            })
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();

        let button = cx.debug_bounds("action").unwrap().center();
        cx.simulate_click(button, Modifiers::none());
        assert_eq!((action.get(), item.get()), (1, 0), "only the action fires");

        // The rest of the row still works as a link.
        cx.simulate_click(point(px(20.), button.y), Modifiers::none());
        assert_eq!((action.get(), item.get()), (1, 1));
    }

    async fn open(cx: &mut TestAppContext) -> (VisualTestContext, Rc<Cell<u32>>) {
        cx.update(crate::theme::init);
        let clicks = Rc::new(Cell::new(0));
        let view_clicks = clicks.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| View {
                        clicks: view_clicks,
                    })
                })
            })
            .await
            .unwrap();
        (VisualTestContext::from_window(window.into(), cx), clicks)
    }

    #[gpui::test]
    async fn clicking_anywhere_on_a_link_item_activates_it(cx: &mut TestAppContext) {
        let (mut cx, clicks) = open(cx).await;
        cx.simulate_click(point(px(150.), px(30.)), Modifiers::none());
        assert_eq!(clicks.get(), 0, "the static item ignores clicks");
        // Second item: below the first (60px) and the separator (1px).
        for x in [5., 150., 295.] {
            cx.simulate_click(point(px(x), px(90.)), Modifiers::none());
        }
        assert_eq!(clicks.get(), 3);
    }

    #[gpui::test]
    async fn link_item_is_the_only_tab_stop_and_keys_activate_it(cx: &mut TestAppContext) {
        let (mut cx, clicks) = open(cx).await;
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        let focused = cx.update(|window, cx| window.focused(cx));
        assert!(focused.is_some());
        for key in ["enter", "space"] {
            let keystroke = Keystroke::parse(key).unwrap();
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(KeyUpEvent { keystroke });
        }
        assert_eq!(clicks.get(), 2);
        cx.update(|window, cx| window.focus_next(cx));
        assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
    }
}
