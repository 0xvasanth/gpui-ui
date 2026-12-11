use gpui::{
    Action, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window, actions, div, px,
};
use registry::{
    components::button::{Button, ButtonSize, ButtonVariant},
    theme::{ActiveTheme, Appearance, set_appearance},
};

use crate::pages;

actions!(gallery, [ToggleTheme]);

/// One variant per gallery page. Adding a page is one variant here, one arm in
/// `title`/`ALL`, and one arm in `Gallery::render_page`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Button,
}

impl Page {
    pub const ALL: &'static [Page] = &[Page::Button];

    pub fn title(self) -> &'static str {
        match self {
            Page::Button => "Button",
        }
    }
}

pub struct Gallery {
    pub selected: Page,
    pub(crate) focus_handle: FocusHandle,
}

impl Gallery {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            selected: Page::default(),
            focus_handle: cx.focus_handle(),
        }
    }

    fn toggle_theme(&mut self, _: &ToggleTheme, _window: &mut Window, cx: &mut Context<Self>) {
        let next = match cx.theme().appearance {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        };
        set_appearance(next, cx);
    }

    fn render_page(&self) -> gpui::AnyElement {
        match self.selected {
            Page::Button => pages::button::button_page().into_any_element(),
        }
    }
}

impl Focusable for Gallery {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let label = match cx.theme().appearance {
            Appearance::Light => "Dark mode",
            Appearance::Dark => "Light mode",
        };

        let mut sidebar = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(200.))
            .flex_none()
            .h_full()
            .p_3()
            .bg(colors.muted)
            .border_r_1()
            .border_color(colors.border);
        for page in Page::ALL.iter().copied() {
            sidebar = sidebar.child(
                Button::new(page.title())
                    .label(page.title())
                    .variant(if page == self.selected {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = page;
                        cx.notify();
                    })),
            );
        }
        sidebar = sidebar.child(div().flex_1()).child(
            Button::new("toggle-theme")
                .label(label)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Default)
                .on_click(|_, window, cx| {
                    window.dispatch_action(ToggleTheme.boxed_clone(), cx);
                }),
        );

        div()
            .id("gallery")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::toggle_theme))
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
                    .child(self.render_page()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext as _, TestAppContext, VisualTestContext};
    use registry::theme::{ActiveTheme, Appearance};

    #[gpui::test]
    async fn theme_toggle_switches_appearance(cx: &mut TestAppContext) {
        cx.update(registry::init);
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(Gallery::new)))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let gallery = window.root(&mut cx).unwrap();
        let focus_handle = gallery.read_with(&cx, |g, _| g.focus_handle.clone());

        cx.update(|_, cx| assert_eq!(cx.theme().appearance, Appearance::Light));

        cx.update(|window, cx| focus_handle.dispatch_action(&ToggleTheme, window, cx));
        cx.update(|_, cx| assert_eq!(cx.theme().appearance, Appearance::Dark));

        cx.update(|window, cx| focus_handle.dispatch_action(&ToggleTheme, window, cx));
        cx.update(|_, cx| assert_eq!(cx.theme().appearance, Appearance::Light));
    }
}
