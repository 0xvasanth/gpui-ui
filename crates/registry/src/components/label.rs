//! A text label for a control (shadcn `Label`).
//!
//! `for_focus` is the GPUI version of HTML's `<label for>`: clicking the
//! label focuses the control. `on_click` lets a checkbox or switch toggle
//! from its label too. A disabled label is dimmed and ignores clicks.
//!
//! ```text
//! Label::new("email-label", "Email").for_focus(&email_input_focus)
//! ```

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    Window, div, relative,
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Label {
    id: ElementId,
    text: SharedString,
    disabled: bool,
    target: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
}

impl Label {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            disabled: false,
            target: None,
            on_click: None,
            children: Vec::new(),
        }
    }

    /// Focus `control` when the label is clicked.
    pub fn for_focus(mut self, control: &FocusHandle) -> Self {
        self.target = Some(control.clone());
        self
    }

    /// Runs after the control (if any) is focused.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Mirrors the labelled control's disabled state (shadcn's
    /// `peer-disabled`).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Elements placed after the text, e.g. a "required" marker.
impl ParentElement for Label {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// shadcn dims a disabled label to 50%.
fn opacity(disabled: bool) -> f32 {
    if disabled { 0.5 } else { 1. }
}

impl RenderOnce for Label {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let label = div()
            .id(self.id)
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.))
            .opacity(opacity(self.disabled))
            .child(self.text)
            .children(self.children);

        if self.disabled {
            return label.cursor_not_allowed();
        }
        let (target, handler) = (self.target, self.on_click);
        if target.is_none() && handler.is_none() {
            return label;
        }
        label.on_click(move |event, window, cx| {
            if let Some(target) = &target {
                target.focus(window, cx);
            }
            if let Some(handler) = &handler {
                handler(event, window, cx);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, FocusHandle, Modifiers, Render, TestAppContext, VisualTestContext,
        point, px,
    };
    use std::{cell::Cell, rc::Rc};

    /// A label over a focusable control (a stand-in for an input).
    struct Form {
        control: FocusHandle,
        clicks: Rc<Cell<u32>>,
        disabled: bool,
        linked: bool,
    }

    impl Render for Form {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            let mut label = Label::new("email-label", "Email")
                .disabled(self.disabled)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1));
            if self.linked {
                label = label.for_focus(&self.control);
            }
            div()
                .flex()
                .flex_col()
                .child(label)
                .child(div().id("control").track_focus(&self.control).size(px(50.)))
        }
    }

    struct Harness {
        cx: VisualTestContext,
        control: FocusHandle,
        clicks: Rc<Cell<u32>>,
    }

    async fn open(cx: &mut TestAppContext, disabled: bool, linked: bool) -> Harness {
        cx.update(crate::theme::init);
        let control = cx.update(|cx| cx.focus_handle());
        let clicks = Rc::new(Cell::new(0));
        let (view_control, view_clicks) = (control.clone(), clicks.clone());
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| Form {
                        control: view_control,
                        clicks: view_clicks,
                        disabled,
                        linked,
                    })
                })
            })
            .await
            .unwrap();
        Harness {
            cx: VisualTestContext::from_window(window.into(), cx),
            control,
            clicks,
        }
    }

    impl Harness {
        fn click_label(&mut self) {
            // The label is the first row, at the window's top-left.
            self.cx
                .simulate_click(point(px(5.), px(5.)), Modifiers::none());
        }

        fn control_focused(&mut self) -> bool {
            let control = self.control.clone();
            self.cx.update(|window, _| control.is_focused(window))
        }
    }

    #[gpui::test]
    async fn clicking_the_label_focuses_its_control(cx: &mut TestAppContext) {
        let mut h = open(cx, false, true).await;
        assert!(!h.control_focused());
        h.click_label();
        assert!(h.control_focused());
        assert_eq!(h.clicks.get(), 1);
    }

    #[gpui::test]
    async fn label_without_a_control_only_runs_its_handler(cx: &mut TestAppContext) {
        let mut h = open(cx, false, false).await;
        h.click_label();
        assert!(!h.control_focused());
        assert_eq!(h.clicks.get(), 1);
    }

    #[gpui::test]
    async fn disabled_label_neither_focuses_nor_clicks(cx: &mut TestAppContext) {
        let mut h = open(cx, true, true).await;
        h.click_label();
        assert!(!h.control_focused());
        assert_eq!(h.clicks.get(), 0);
    }

    #[test]
    fn disabled_label_is_dimmed() {
        assert_eq!(opacity(false), 1.);
        assert!(opacity(true) < 1.);
    }
}
