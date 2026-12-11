use gpui::{
    Action, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window, actions, div, px,
};
use registry::{
    components::button::{Button, ButtonSize, ButtonVariant},
    theme::{ActiveTheme, Appearance, set_appearance},
};

use crate::pages::PAGES;

actions!(gallery, [ToggleTheme, FocusNext, FocusPrev]);

/// The gallery: a sidebar with one entry per row of the generated
/// [`PAGES`] table, and the selected page.
pub struct Gallery {
    /// Index into [`PAGES`].
    pub selected: usize,
    pub(crate) focus_handle: FocusHandle,
}

impl Gallery {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            selected: 0,
            focus_handle: cx.focus_handle(),
        }
    }

    /// Selects the page of the registry item `name`; false if it has none.
    pub fn select(&mut self, name: &str) -> bool {
        match PAGES.iter().position(|(n, _, _)| *n == name) {
            Some(index) => {
                self.selected = index;
                true
            }
            None => false,
        }
    }

    fn toggle_theme(&mut self, _: &ToggleTheme, _window: &mut Window, cx: &mut Context<Self>) {
        let next = match cx.theme().appearance {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        };
        set_appearance(next, cx);
    }

    fn focus_next(&mut self, _: &FocusNext, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_next(cx);
    }

    fn focus_prev(&mut self, _: &FocusPrev, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_prev(cx);
    }
}

impl Focusable for Gallery {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let label = match cx.theme().appearance {
            Appearance::Light => "Dark mode",
            Appearance::Dark => "Light mode",
        };

        let mut nav = div()
            .id("nav")
            .flex()
            .flex_col()
            .gap_1()
            .flex_1()
            .overflow_y_scroll();
        for (index, (name, title, _)) in PAGES.iter().enumerate() {
            nav = nav.child(
                Button::new(*name)
                    .label(*title)
                    .variant(if index == self.selected {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = index;
                        cx.notify();
                    })),
            );
        }
        let sidebar = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(200.))
            .flex_none()
            .h_full()
            .p_3()
            .bg(colors.sidebar)
            .text_color(colors.sidebar_foreground)
            .border_r_1()
            .border_color(colors.sidebar_border)
            .child(nav)
            .child(
                Button::new("toggle-theme")
                    .label(label)
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Default)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(ToggleTheme.boxed_clone(), cx);
                    }),
            );

        let page = PAGES
            .get(self.selected)
            .map(|(_, _, page)| page(window, cx));

        div()
            .id("gallery")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::toggle_theme))
            .on_action(cx.listener(Self::focus_next))
            .on_action(cx.listener(Self::focus_prev))
            .flex()
            .size_full()
            .bg(colors.background)
            .text_color(colors.foreground)
            .child(sidebar)
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .p_6()
                    .children(page),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use registry::theme::{ActiveTheme, Appearance};

    async fn open(cx: &mut TestAppContext) -> (Entity<Gallery>, VisualTestContext) {
        cx.update(registry::init);
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(Gallery::new)))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let gallery = window.root(&mut cx).unwrap();
        (gallery, cx)
    }

    #[gpui::test]
    async fn theme_toggle_switches_appearance(cx: &mut TestAppContext) {
        let (gallery, mut cx) = open(cx).await;
        let focus_handle = gallery.read_with(&cx, |g, _| g.focus_handle.clone());

        cx.update(|_, cx| assert_eq!(cx.theme().appearance, Appearance::Light));

        cx.update(|window, cx| focus_handle.dispatch_action(&ToggleTheme, window, cx));
        cx.update(|_, cx| assert_eq!(cx.theme().appearance, Appearance::Dark));

        cx.update(|window, cx| focus_handle.dispatch_action(&ToggleTheme, window, cx));
        cx.update(|_, cx| assert_eq!(cx.theme().appearance, Appearance::Light));
    }

    #[test]
    fn pages_are_sorted_by_title_with_unique_names() {
        let titles: Vec<&str> = PAGES.iter().map(|(_, t, _)| *t).collect();
        let mut sorted = titles.clone();
        sorted.sort();
        assert_eq!(titles, sorted);
        let mut names: Vec<&str> = PAGES.iter().map(|(n, _, _)| *n).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), PAGES.len());
    }

    #[gpui::test]
    async fn select_switches_page_by_item_name(cx: &mut TestAppContext) {
        let (gallery, mut cx) = open(cx).await;
        let last = PAGES.len() - 1;
        let (name, _, _) = PAGES[last];
        gallery.update(&mut cx, |g, _| {
            assert!(g.select(name));
            assert_eq!(g.selected, last);
            assert!(!g.select("no-such-item"));
            assert_eq!(g.selected, last);
        });
    }

    /// Every page draws, in both themes, without panicking (a page fn that
    /// unwraps a missing global or indexes out of range fails here).
    #[gpui::test]
    async fn every_page_draws_in_both_themes(cx: &mut TestAppContext) {
        let (gallery, mut cx) = open(cx).await;
        for appearance in [Appearance::Light, Appearance::Dark] {
            cx.update(|_, cx| set_appearance(appearance, cx));
            for index in 0..PAGES.len() {
                gallery.update(&mut cx, |g, cx| {
                    g.selected = index;
                    cx.notify();
                });
                cx.run_until_parked();
            }
        }
    }
}
