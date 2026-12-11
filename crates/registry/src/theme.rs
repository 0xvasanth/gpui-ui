use gpui::{App, Global, Hsla, Pixels, hsla, px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeColors {
    pub background: Hsla,
    pub foreground: Hsla,
    pub card: Hsla,
    pub card_foreground: Hsla,
    pub popover: Hsla,
    pub popover_foreground: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub secondary: Hsla,
    pub secondary_foreground: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub destructive: Hsla,
    pub destructive_foreground: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    /// Chart series colors, in order (`chart-1` .. `chart-5`).
    pub chart_1: Hsla,
    pub chart_2: Hsla,
    pub chart_3: Hsla,
    pub chart_4: Hsla,
    pub chart_5: Hsla,
    /// Sidebar surface and its own set of foreground/primary/accent tokens.
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_primary: Hsla,
    pub sidebar_primary_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_accent_foreground: Hsla,
    pub sidebar_border: Hsla,
    pub sidebar_ring: Hsla,
}

impl ThemeColors {
    /// `chart-1` .. `chart-5`, for components that cycle through series.
    pub fn charts(&self) -> [Hsla; 5] {
        [
            self.chart_1,
            self.chart_2,
            self.chart_3,
            self.chart_4,
            self.chart_5,
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub appearance: Appearance,
    pub colors: ThemeColors,
    pub radius: Pixels,
    pub radius_sm: Pixels,
    pub radius_lg: Pixels,
}

impl Global for Theme {}

/// Builds an `Hsla` from shadcn-style values: hue in degrees, saturation and
/// lightness in percent.
fn hsl(h: f32, s: f32, l: f32) -> Hsla {
    hsla(h / 360., s / 100., l / 100., 1.)
}

impl Theme {
    /// shadcn "neutral" palette, light mode.
    pub fn light() -> Self {
        Self {
            appearance: Appearance::Light,
            colors: ThemeColors {
                background: hsl(0., 0., 100.),
                foreground: hsl(0., 0., 3.9),
                card: hsl(0., 0., 100.),
                card_foreground: hsl(0., 0., 3.9),
                popover: hsl(0., 0., 100.),
                popover_foreground: hsl(0., 0., 3.9),
                primary: hsl(0., 0., 9.),
                primary_foreground: hsl(0., 0., 98.),
                secondary: hsl(0., 0., 96.1),
                secondary_foreground: hsl(0., 0., 9.),
                muted: hsl(0., 0., 96.1),
                muted_foreground: hsl(0., 0., 45.1),
                accent: hsl(0., 0., 96.1),
                accent_foreground: hsl(0., 0., 9.),
                destructive: hsl(0., 84.2, 60.2),
                destructive_foreground: hsl(0., 0., 98.),
                border: hsl(0., 0., 89.8),
                input: hsl(0., 0., 89.8),
                ring: hsl(0., 0., 3.9),
                chart_1: hsl(12., 76., 61.),
                chart_2: hsl(173., 58., 39.),
                chart_3: hsl(197., 37., 24.),
                chart_4: hsl(43., 74., 66.),
                chart_5: hsl(27., 87., 67.),
                sidebar: hsl(0., 0., 98.),
                sidebar_foreground: hsl(0., 0., 3.9),
                sidebar_primary: hsl(0., 0., 9.),
                sidebar_primary_foreground: hsl(0., 0., 98.),
                sidebar_accent: hsl(0., 0., 96.1),
                sidebar_accent_foreground: hsl(0., 0., 9.),
                sidebar_border: hsl(0., 0., 89.8),
                sidebar_ring: hsl(0., 0., 3.9),
            },
            radius: px(8.),
            radius_sm: px(4.),
            radius_lg: px(12.),
        }
    }

    /// shadcn "neutral" palette, dark mode.
    pub fn dark() -> Self {
        Self {
            appearance: Appearance::Dark,
            colors: ThemeColors {
                background: hsl(0., 0., 3.9),
                foreground: hsl(0., 0., 98.),
                card: hsl(0., 0., 3.9),
                card_foreground: hsl(0., 0., 98.),
                popover: hsl(0., 0., 3.9),
                popover_foreground: hsl(0., 0., 98.),
                primary: hsl(0., 0., 98.),
                primary_foreground: hsl(0., 0., 9.),
                secondary: hsl(0., 0., 14.9),
                secondary_foreground: hsl(0., 0., 98.),
                muted: hsl(0., 0., 14.9),
                muted_foreground: hsl(0., 0., 63.9),
                accent: hsl(0., 0., 14.9),
                accent_foreground: hsl(0., 0., 98.),
                destructive: hsl(0., 62.8, 30.6),
                destructive_foreground: hsl(0., 0., 98.),
                border: hsl(0., 0., 14.9),
                input: hsl(0., 0., 14.9),
                ring: hsl(0., 0., 83.1),
                chart_1: hsl(220., 70., 50.),
                chart_2: hsl(160., 60., 45.),
                chart_3: hsl(30., 80., 55.),
                chart_4: hsl(280., 65., 60.),
                chart_5: hsl(340., 75., 55.),
                sidebar: hsl(0., 0., 9.),
                sidebar_foreground: hsl(0., 0., 98.),
                sidebar_primary: hsl(224.3, 76.3, 48.),
                sidebar_primary_foreground: hsl(0., 0., 100.),
                sidebar_accent: hsl(0., 0., 14.9),
                sidebar_accent_foreground: hsl(0., 0., 98.),
                sidebar_border: hsl(0., 0., 14.9),
                sidebar_ring: hsl(0., 0., 83.1),
            },
            radius: px(8.),
            radius_sm: px(4.),
            radius_lg: px(12.),
        }
    }

    pub fn for_appearance(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Light => Self::light(),
            Appearance::Dark => Self::dark(),
        }
    }
}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

/// Installs the light theme as a global.
pub fn init(cx: &mut App) {
    cx.set_global(Theme::light());
}

/// Replaces the global theme and redraws all windows.
pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    cx.set_global(Theme::for_appearance(appearance));
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn init_installs_light_theme(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            init(cx);
            assert_eq!(cx.theme().appearance, Appearance::Light);
        });
    }

    #[gpui::test]
    fn set_appearance_swaps_tokens(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            init(cx);
            let light_bg = cx.theme().colors.background;
            set_appearance(Appearance::Dark, cx);
            assert_eq!(cx.theme().appearance, Appearance::Dark);
            assert_ne!(cx.theme().colors.background, light_bg);
        });
    }

    #[test]
    fn chart_colors_are_five_distinct_hues_in_both_themes() {
        for t in [Theme::light(), Theme::dark()] {
            let charts = t.colors.charts();
            for (i, a) in charts.iter().enumerate() {
                assert!(a.s > 0.3, "chart-{} should be saturated: {a:?}", i + 1);
                for b in &charts[i + 1..] {
                    assert_ne!(a, b);
                }
            }
        }
        // shadcn neutral: chart-1 is orange in light, blue in dark.
        assert_eq!(Theme::light().colors.chart_1, hsl(12., 76., 61.));
        assert_eq!(Theme::dark().colors.chart_1, hsl(220., 70., 50.));
    }

    #[test]
    fn sidebar_tokens_follow_the_page_tokens() {
        for t in [Theme::light(), Theme::dark()] {
            let c = &t.colors;
            assert!((c.sidebar.l - c.sidebar_foreground.l).abs() > 0.5);
            assert!((c.sidebar_primary.l - c.sidebar_primary_foreground.l).abs() > 0.3);
            assert!((c.sidebar_accent.l - c.sidebar_accent_foreground.l).abs() > 0.5);
            // The sidebar sits a step off the page background.
            assert_ne!(c.sidebar, c.background);
            assert_eq!(c.sidebar_ring, c.ring);
        }
    }

    #[test]
    fn foreground_contrasts_with_background_in_both_themes() {
        for t in [Theme::light(), Theme::dark()] {
            assert!((t.colors.background.l - t.colors.foreground.l).abs() > 0.5);
            assert!((t.colors.primary.l - t.colors.primary_foreground.l).abs() > 0.5);
        }
    }
}
