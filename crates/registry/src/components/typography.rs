//! Text styles for prose (shadcn's Typography page): headings, paragraph,
//! lead, large, small, muted, blockquote, inline code and lists.
//!
//! shadcn ships these as Tailwind classes rather than components; here each
//! is a constructor on `Typography`, and `List` is a bulleted list. They
//! read colors from the theme, so they work in both themes.
//!
//! ```text
//! Typography::h1("Taxing Laughter: The Joke Tax Chronicles")
//! Typography::p("The king thought long and hard...")
//! List::new(["1st level of puns: 5 gold coins", "2nd level of jokes: 10 gold coins"])
//! ```

use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, px, relative, rems,
};

use crate::theme::{ActiveTheme, Theme};

/// The text styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypographyStyle {
    H1,
    H2,
    H3,
    H4,
    P,
    Lead,
    Large,
    Small,
    Muted,
    Blockquote,
    InlineCode,
}

/// The color token a style reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextColor {
    Foreground,
    MutedForeground,
}

/// How a style is set: size, weight, line height and color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSpec {
    /// Font size in rems.
    pub size: f32,
    pub weight: FontWeight,
    /// Line height as a multiple of the size.
    pub line_height: f32,
    pub color: TextColor,
}

impl TypographyStyle {
    pub const ALL: [TypographyStyle; 11] = [
        Self::H1,
        Self::H2,
        Self::H3,
        Self::H4,
        Self::P,
        Self::Lead,
        Self::Large,
        Self::Small,
        Self::Muted,
        Self::Blockquote,
        Self::InlineCode,
    ];

    /// shadcn's classes for each style, as numbers.
    pub fn spec(self) -> TextSpec {
        use TextColor::*;
        let spec = |size, weight, line_height, color| TextSpec {
            size,
            weight,
            line_height,
            color,
        };
        match self {
            // text-4xl font-extrabold
            Self::H1 => spec(2.25, FontWeight::EXTRA_BOLD, 1.11, Foreground),
            // text-3xl font-semibold
            Self::H2 => spec(1.875, FontWeight::SEMIBOLD, 1.2, Foreground),
            // text-2xl font-semibold
            Self::H3 => spec(1.5, FontWeight::SEMIBOLD, 1.33, Foreground),
            // text-xl font-semibold
            Self::H4 => spec(1.25, FontWeight::SEMIBOLD, 1.4, Foreground),
            // leading-7
            Self::P => spec(1., FontWeight::NORMAL, 1.75, Foreground),
            // text-xl text-muted-foreground
            Self::Lead => spec(1.25, FontWeight::NORMAL, 1.4, MutedForeground),
            // text-lg font-semibold
            Self::Large => spec(1.125, FontWeight::SEMIBOLD, 1.55, Foreground),
            // text-sm font-medium leading-none
            Self::Small => spec(0.875, FontWeight::MEDIUM, 1., Foreground),
            // text-sm text-muted-foreground
            Self::Muted => spec(0.875, FontWeight::NORMAL, 1.43, MutedForeground),
            // border-l-2 pl-6 italic
            Self::Blockquote => spec(1., FontWeight::NORMAL, 1.75, Foreground),
            // font-mono text-sm font-semibold
            Self::InlineCode => spec(0.875, FontWeight::SEMIBOLD, 1.43, Foreground),
        }
    }
}

impl TextColor {
    pub fn resolve(self, theme: &Theme) -> gpui::Hsla {
        match self {
            TextColor::Foreground => theme.colors.foreground,
            TextColor::MutedForeground => theme.colors.muted_foreground,
        }
    }
}

/// A run of text in one of the [`TypographyStyle`]s.
#[derive(IntoElement)]
pub struct Typography {
    style: TypographyStyle,
    text: SharedString,
}

macro_rules! constructors {
    ($($name:ident => $style:ident),* $(,)?) => {
        $(
            pub fn $name(text: impl Into<SharedString>) -> Self {
                Self::new(TypographyStyle::$style, text)
            }
        )*
    };
}

impl Typography {
    pub fn new(style: TypographyStyle, text: impl Into<SharedString>) -> Self {
        Self {
            style,
            text: text.into(),
        }
    }

    constructors!(
        h1 => H1,
        h2 => H2,
        h3 => H3,
        h4 => H4,
        p => P,
        lead => Lead,
        large => Large,
        small => Small,
        muted => Muted,
        blockquote => Blockquote,
        inline_code => InlineCode,
    );
}

impl RenderOnce for Typography {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let spec = self.style.spec();
        let text = div()
            .text_size(rems(spec.size))
            .font_weight(spec.weight)
            .line_height(relative(spec.line_height))
            .text_color(spec.color.resolve(theme));
        match self.style {
            TypographyStyle::H2 => text
                .pb_2()
                .border_b_1()
                .border_color(theme.colors.border)
                .child(self.text),
            TypographyStyle::Blockquote => text
                .italic()
                .pl_6()
                .border_l_2()
                .border_color(theme.colors.border)
                .child(self.text),
            TypographyStyle::InlineCode => div().flex().child(
                text.px(px(5.))
                    .py(px(3.))
                    .rounded(theme.radius_sm)
                    .bg(theme.colors.muted)
                    .font_family(MONOSPACE)
                    .child(self.text),
            ),
            _ => text.child(self.text),
        }
    }
}

/// The family for inline code: a monospace font that ships with each
/// platform. GPUI 0.3 has no generic "monospace" family for text, so it is
/// picked per OS; change it to use your app's own code font.
pub const MONOSPACE: &str = monospace_for(std::env::consts::OS);

/// The bundled monospace family on `os` (a `std::env::consts::OS` value).
pub const fn monospace_for(os: &str) -> &'static str {
    match os.as_bytes() {
        b"macos" | b"ios" => "Menlo",
        b"windows" => "Consolas",
        _ => "DejaVu Sans Mono",
    }
}

/// A bulleted list (shadcn's `list`: `my-6 ml-6 list-disc [&>li]:mt-2`).
#[derive(IntoElement)]
pub struct List {
    items: Vec<AnyElement>,
}

impl List {
    pub fn new(items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        Self {
            items: items.into_iter().map(|i| i.into_any_element()).collect(),
        }
    }
}

impl RenderOnce for List {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = cx.theme().colors.foreground;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .ml_6()
            .line_height(relative(1.75))
            .children(self.items.into_iter().map(|item| {
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(
                        // A dot centered on the first line (28px tall).
                        div()
                            .flex_none()
                            .mt(px(11.5))
                            .size(px(5.))
                            .rounded_full()
                            .bg(color),
                    )
                    .child(div().flex_1().child(item))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, InteractiveElement, Render, TestAppContext, VisualTestContext,
    };

    #[test]
    fn headings_step_down_in_size_and_body_sits_below_them() {
        let size = |s: TypographyStyle| s.spec().size;
        use TypographyStyle::*;
        assert!(size(H1) > size(H2) && size(H2) > size(H3) && size(H3) > size(H4));
        assert!(size(H4) > size(P));
        assert!(size(Large) > size(P) && size(P) > size(Small));
        assert_eq!(size(Small), size(Muted));
        assert!(H1.spec().weight > H2.spec().weight, "h1 is extra bold");
    }

    #[test]
    fn only_lead_and_muted_are_muted() {
        let t = Theme::dark();
        for style in TypographyStyle::ALL {
            let muted = matches!(style, TypographyStyle::Lead | TypographyStyle::Muted);
            let color = style.spec().color.resolve(&t);
            if muted {
                assert_eq!(color, t.colors.muted_foreground, "{style:?}");
            } else {
                assert_eq!(color, t.colors.foreground, "{style:?}");
            }
        }
    }

    #[test]
    fn inline_code_uses_a_font_each_platform_ships() {
        assert_eq!(monospace_for("macos"), "Menlo");
        assert_eq!(monospace_for("windows"), "Consolas");
        assert_eq!(monospace_for("linux"), "DejaVu Sans Mono");
        assert_eq!(monospace_for("freebsd"), "DejaVu Sans Mono");
        assert_eq!(MONOSPACE, monospace_for(std::env::consts::OS));
    }

    struct View;

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let probe = |name: &'static str, style: TypographyStyle| {
                div()
                    .debug_selector(move || name.into())
                    .child(Typography::new(style, "Text"))
            };
            let item = |name: &'static str| div().debug_selector(move || name.into()).h(px(20.));
            div()
                .flex()
                .flex_col()
                .w(px(600.))
                .child(probe("h1", TypographyStyle::H1))
                .child(probe("h4", TypographyStyle::H4))
                .child(probe("p", TypographyStyle::P))
                .child(probe("small", TypographyStyle::Small))
                .child(div().debug_selector(|| "list".into()).child(List::new([
                    item("item-0"),
                    item("item-1"),
                    item("item-2"),
                ])))
        }
    }

    #[gpui::test]
    async fn styles_set_their_line_box_and_lists_indent_items(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let window = cx
            .update(|cx| cx.open_window(Default::default(), |_, cx| cx.new(|_| View)))
            .await
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();

        // One line of text is size x line height tall (1rem = 16px).
        for (name, style) in [
            ("h1", TypographyStyle::H1),
            ("h4", TypographyStyle::H4),
            ("p", TypographyStyle::P),
            ("small", TypographyStyle::Small),
        ] {
            let spec = style.spec();
            let expected = 16. * spec.size * spec.line_height;
            let height = f32::from(cx.debug_bounds(name).unwrap().size.height);
            assert!(
                (height - expected).abs() < 1.,
                "{name}: {height} vs {expected}"
            );
        }

        // Items sit past the 24px indent, the 5px bullet and the 12px gap,
        // one under another 8px apart.
        let list = cx.debug_bounds("list").unwrap();
        let items = ["item-0", "item-1", "item-2"].map(|n| cx.debug_bounds(n).unwrap());
        for item in &items {
            assert_eq!(item.left(), list.left() + px(41.));
        }
        assert_eq!(items[1].top(), items[0].bottom() + px(8.));
        assert_eq!(items[2].top(), items[1].bottom() + px(8.));
    }
}
