use gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Window};
use registry::components::{
    button::{Button, ButtonSize, ButtonVariant},
    direction::{ActiveDirection, Direction, set_direction},
    pagination::{
        Pagination, PaginationContent, PaginationEllipsis, PaginationLink, PaginationNext,
        PaginationPrevious,
    },
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Pagination";

fn pager(
    id: &'static str,
    page: &Entity<usize>,
    total: usize,
    siblings: usize,
    cx: &App,
) -> Pagination {
    let state = page.clone();
    Pagination::new(id)
        .page(*page.read(cx))
        .total(total)
        .siblings(siblings)
        .on_change(move |next, _, cx| {
            state.update(cx, |p, cx| {
                *p = *next;
                cx.notify();
            })
        })
}

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let few = window.use_keyed_state("pagination-page-few", cx, |_, _| 2usize);
    let many = window.use_keyed_state("pagination-page-many", cx, |_, _| 10usize);
    let wide = window.use_keyed_state("pagination-page-wide", cx, |_, _| 50usize);
    let current = *many.read(cx);

    let manual = PaginationContent::new()
        .child(PaginationPrevious::new("pg-manual-prev").disabled(true))
        .child(PaginationLink::new("pg-manual-1", "1").active(true))
        .child(PaginationLink::new("pg-manual-2", "2"))
        .child(PaginationEllipsis::new())
        .child(PaginationNext::new("pg-manual-next"));

    let rtl = cx.direction().is_rtl();
    let flip = Button::new("pg-direction")
        .label(if rtl {
            "Switch to LTR"
        } else {
            "Switch to RTL"
        })
        .size(ButtonSize::Sm)
        .variant(ButtonVariant::Outline)
        .on_click(move |_, _, cx| {
            set_direction(if rtl { Direction::Ltr } else { Direction::Rtl }, cx)
        });

    layout_page(TITLE)
        .child(
            section("Few pages")
                .child(note("Five pages fit, so there is no ellipsis.", cx))
                .child(pager("pg-few", &few, 5, 1, cx)),
        )
        .child(
            section("Many pages")
                .child(note(
                    "Tab through Previous, the pages and Next; Enter or Space goes there. Previous and Next disable at the ends.",
                    cx,
                ))
                .child(pager("pg-many", &many, 20, 1, cx))
                .child(note(format!("Page {current} of 20"), cx)),
        )
        .child(
            section("Two siblings each side")
                .child(pager("pg-wide", &wide, 100, 2, cx)),
        )
        .child(
            section("Built from parts")
                .child(note("PaginationContent with links, an ellipsis and a disabled Previous.", cx))
                .child(manual),
        )
        .child(
            section("Direction")
                .child(note("In RTL Previous sits on the right and the chevrons flip.", cx))
                .child(row().child(flip)),
        )
        .into_any_element()
}
