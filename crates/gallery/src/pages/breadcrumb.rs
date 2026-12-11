use gpui::{AnyElement, App, IntoElement, ParentElement, SharedString, Window, div};
use registry::components::{
    breadcrumb::{
        Breadcrumb, BreadcrumbEllipsis, BreadcrumbLink, BreadcrumbPage, BreadcrumbSeparator,
    },
    button::{Button, ButtonSize, ButtonVariant},
    direction::{ActiveDirection, Direction, set_direction},
};

use crate::layout::{note, page as layout_page, row, section};

pub const TITLE: &str = "Breadcrumb";

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let visited = window.use_keyed_state("breadcrumb-page-visited", cx, |_, _| {
        SharedString::from("nothing yet")
    });
    let last = visited.read(cx).clone();
    let go = |name: &'static str| {
        let visited = visited.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            visited.update(cx, |v, cx| {
                *v = name.into();
                cx.notify();
            })
        }
    };

    let basic = Breadcrumb::new()
        .child(BreadcrumbLink::new("bc-home", "Home").on_click(go("Home")))
        .child(BreadcrumbSeparator::new())
        .child(BreadcrumbEllipsis::new().on_click("bc-more", go("the collapsed levels")))
        .child(BreadcrumbSeparator::new())
        .child(BreadcrumbLink::new("bc-components", "Components").on_click(go("Components")))
        .child(BreadcrumbSeparator::new())
        .child(BreadcrumbPage::new("Breadcrumb"));

    let custom = Breadcrumb::new()
        .child(BreadcrumbLink::new("bc2-home", "Home").on_click(go("Home")))
        .child(BreadcrumbSeparator::new().child("/"))
        .child(BreadcrumbLink::new("bc2-docs", "Docs").on_click(go("Docs")))
        .child(BreadcrumbSeparator::new().child("/"))
        .child(BreadcrumbPage::new("Breadcrumb"));

    let collapsed = Breadcrumb::new()
        .child(BreadcrumbLink::new("bc3-home", "Home").on_click(go("Home")))
        .child(BreadcrumbSeparator::new())
        .child(BreadcrumbEllipsis::new())
        .child(BreadcrumbSeparator::new())
        .child(BreadcrumbPage::new("Settings"));

    let rtl = cx.direction().is_rtl();
    let flip = Button::new("bc-direction")
        .label(if rtl {
            "Switch to LTR"
        } else {
            "Switch to RTL"
        })
        .size(ButtonSize::Sm)
        .variant(ButtonVariant::Outline)
        .on_click(move |_, _, cx| {
            let next = if rtl { Direction::Ltr } else { Direction::Rtl };
            set_direction(next, cx);
        });

    layout_page(TITLE)
        .child(
            section("Links, ellipsis and current page")
                .child(note(
                    "Tab moves through the links and the ellipsis button; Enter or Space follows one. The current page isn't a tab stop.",
                    cx,
                ))
                .child(basic)
                .child(note(format!("Last followed: {last}"), cx)),
        )
        .child(section("Custom separator").child(custom))
        .child(section("Static ellipsis").child(collapsed))
        .child(
            section("Direction")
                .child(note(
                    "Sets the app-wide Direction. In RTL the trail starts on the right and the chevrons point left.",
                    cx,
                ))
                .child(row().child(flip).child(div().child(format!("{:?}", cx.direction())))),
        )
        .into_any_element()
}
