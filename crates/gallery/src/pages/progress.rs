use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::components::{
    button::{Button, ButtonSize, ButtonVariant},
    progress::Progress,
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Progress";

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let value = window.use_keyed_state("progress-page-value", cx, |_, _| 40f32);
    let current = *value.read(cx);

    let mut values = div().flex().flex_col().gap_4().w(px(320.));
    for v in [0., 13., 66., 100.] {
        values = values.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(note(format!("{v}%"), cx))
                .child(Progress::new(v)),
        );
    }

    let step = |label: &'static str, delta: f32| {
        let value = value.clone();
        Button::new(label)
            .label(label)
            .size(ButtonSize::Sm)
            .variant(ButtonVariant::Outline)
            .on_click(move |_, _, cx| {
                value.update(cx, |v, cx| {
                    *v = (*v + delta).clamp(0., 100.);
                    cx.notify();
                })
            })
    };

    layout_page(TITLE)
        .child(section("Values").child(values))
        .child(
            section("Custom max and width")
                .child(note("3 of 5 steps, 200px wide", cx))
                .child(Progress::new(3.).max(5.).w(px(200.))),
        )
        .child(
            section("Interactive")
                .child(row().child(step("-10", -10.)).child(step("+10", 10.)))
                .child(div().w(px(320.)).child(Progress::new(current)))
                .child(note(format!("{current}%"), cx)),
        )
        .into_any_element()
}
