//! A round user image with a text fallback (shadcn `Avatar`,
//! `AvatarImage`, `AvatarFallback` and `AvatarGroup`).
//!
//! The fallback (initials, by default from `.name(..)`) shows when there is
//! no image, while it loads and when it fails to load, so a broken URL
//! never leaves an empty circle. `AvatarGroup` overlaps several avatars and
//! can end with a "+N" count.
//!
//! ```text
//! Avatar::new().src("https://github.com/shadcn.png").name("Shad CN")
//! AvatarGroup::new().child(Avatar::new().name("Ada Lovelace")).count(3)
//! ```

use gpui::{
    AnyElement, App, FontWeight, ImageSource, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Pixels, RenderOnce, SharedString, Styled, StyledImage, Window, div, img, px,
};

use crate::theme::ActiveTheme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarSize {
    /// 24px.
    Sm,
    /// 32px.
    #[default]
    Default,
    /// 40px.
    Lg,
}

impl AvatarSize {
    pub fn pixels(self) -> Pixels {
        match self {
            AvatarSize::Sm => px(24.),
            AvatarSize::Default => px(32.),
            AvatarSize::Lg => px(40.),
        }
    }
}

/// Up to two letters for `name`: the first letters of its first and last
/// words, upper-cased ("Ada Lovelace" -> "AL", "plato" -> "P").
pub fn initials(name: &str) -> SharedString {
    let mut words = name.split_whitespace().filter_map(|w| w.chars().next());
    let first = words.next();
    let last = words.next_back();
    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect::<String>()
        .into()
}

#[derive(IntoElement, Default)]
pub struct Avatar {
    src: Option<ImageSource>,
    fallback: Option<SharedString>,
    size: AvatarSize,
}

impl Avatar {
    pub fn new() -> Self {
        Self::default()
    }

    /// The image: a URL, a file path or any GPUI `ImageSource`.
    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }

    /// The fallback text, shown as is (usually initials).
    pub fn fallback(mut self, text: impl Into<SharedString>) -> Self {
        self.fallback = Some(text.into());
        self
    }

    /// Sets the fallback to the initials of `name`.
    pub fn name(self, name: &str) -> Self {
        self.fallback(initials(name))
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (bg, fg) = (theme.colors.muted, theme.colors.muted_foreground);
        let side = self.size.pixels();
        let text = self.fallback.unwrap_or_default();
        let small = self.size == AvatarSize::Sm;
        let fallback = move || {
            let el = div()
                .debug_selector(|| "avatar-fallback".into())
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(bg)
                .text_color(fg)
                .font_weight(FontWeight::MEDIUM)
                .child(text.clone());
            if small { el.text_xs() } else { el.text_sm() }.into_any_element()
        };

        let content = match self.src {
            None => fallback(),
            Some(src) => {
                let loading = fallback.clone();
                // The id gives the image the element state GPUI needs to
                // time its loading view.
                img(src)
                    .id("avatar-image")
                    .size_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover)
                    .with_loading(loading)
                    .with_fallback(fallback)
                    .into_any_element()
            }
        };

        div()
            .flex_none()
            .size(side)
            .rounded_full()
            .overflow_hidden()
            .child(content)
    }
}

/// Avatars that overlap, each ringed in the background color, optionally
/// ending with a "+N" count of the ones not shown.
#[derive(IntoElement, Default)]
pub struct AvatarGroup {
    children: Vec<AnyElement>,
    count: Option<usize>,
    size: AvatarSize,
}

impl AvatarGroup {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ends the group with "+`hidden`" (shadcn `AvatarGroupCount`).
    pub fn count(mut self, hidden: usize) -> Self {
        self.count = Some(hidden);
        self
    }

    /// The size of the count bubble; match it to the avatars.
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }
}

impl ParentElement for AvatarGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for AvatarGroup {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ring = theme.colors.background;
        let side = self.size.pixels();
        let count = self.count.map(|hidden| {
            div()
                .size(side)
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme.colors.muted)
                .text_color(theme.colors.muted_foreground)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .child(format!("+{hidden}"))
                .into_any_element()
        });
        let items = self.children.into_iter().chain(count);
        div()
            .flex()
            .items_center()
            .children(items.enumerate().map(|(i, item)| {
                // Each one tucks 8px under the previous; a 2px ring in the
                // page color separates them.
                let wrap = div().rounded_full().border_2().border_color(ring);
                if i == 0 { wrap } else { wrap.ml(px(-8.)) }.child(item)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, ImageCacheError, LOADING_DELAY, Render, TestAppContext,
        VisualTestContext,
    };
    use std::sync::Arc;

    #[test]
    fn initials_take_the_first_and_last_words() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("Grace Brewster Murray Hopper"), "GH");
        assert_eq!(initials("plato"), "P");
        assert_eq!(initials("  jean   paul  "), "JP");
        assert_eq!(initials("élodie ßeta"), "ÉSS", "full Unicode upper-casing");
        assert_eq!(initials(""), "");
        assert_eq!(initials("   "), "");
    }

    #[test]
    fn sizes_grow() {
        assert!(AvatarSize::Sm.pixels() < AvatarSize::Default.pixels());
        assert!(AvatarSize::Default.pixels() < AvatarSize::Lg.pixels());
    }

    enum Source {
        None,
        Failing,
        Loading,
    }

    struct View(Source);

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let avatar = Avatar::new().name("Ada Lovelace");
            let avatar = match self.0 {
                Source::None => avatar,
                Source::Failing => avatar.src(ImageSource::Custom(Arc::new(|_, _| {
                    Some(Err(ImageCacheError::Io(Arc::new(std::io::Error::other(
                        "no such image",
                    )))))
                }))),
                Source::Loading => avatar.src(ImageSource::Custom(Arc::new(|_, _| None))),
            };
            div().child(avatar)
        }
    }

    async fn fallback_shown(cx: &mut TestAppContext, source: Source) -> bool {
        cx.update(crate::theme::init);
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| View(source))))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        // GPUI holds an image's loading view back for LOADING_DELAY of wall
        // time (like Radix's fallback `delayMs`) so fast loads don't flash,
        // then wakes the view with a timer.
        std::thread::sleep(LOADING_DELAY + std::time::Duration::from_millis(20));
        cx.executor().advance_clock(LOADING_DELAY);
        cx.run_until_parked();
        cx.debug_bounds("avatar-fallback").is_some()
    }

    #[gpui::test]
    async fn fallback_shows_without_an_image(cx: &mut TestAppContext) {
        assert!(fallback_shown(cx, Source::None).await);
    }

    #[gpui::test]
    async fn fallback_shows_when_the_image_fails(cx: &mut TestAppContext) {
        assert!(fallback_shown(cx, Source::Failing).await);
    }

    #[gpui::test]
    async fn fallback_shows_while_the_image_loads(cx: &mut TestAppContext) {
        assert!(fallback_shown(cx, Source::Loading).await);
    }
}
