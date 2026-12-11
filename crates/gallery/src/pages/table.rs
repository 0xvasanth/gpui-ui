use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, px};
use registry::components::{
    badge::{Badge, BadgeVariant},
    table::{Column, Table, TableBody, TableCell, TableFooter, TableHead, TableHeader, TableRow},
};

use crate::layout::{note, page as layout_page, section};

pub const TITLE: &str = "Table";

const INVOICES: [(&str, &str, &str, &str); 7] = [
    ("INV001", "Paid", "Credit Card", "$250.00"),
    ("INV002", "Pending", "PayPal", "$150.00"),
    ("INV003", "Unpaid", "Bank Transfer", "$350.00"),
    ("INV004", "Paid", "Credit Card", "$450.00"),
    ("INV005", "Paid", "PayPal", "$550.00"),
    ("INV006", "Pending", "Bank Transfer", "$200.00"),
    ("INV007", "Unpaid", "Credit Card", "$300.00"),
];

fn status(status: &'static str) -> Badge {
    let variant = match status {
        "Paid" => BadgeVariant::Secondary,
        "Unpaid" => BadgeVariant::Destructive,
        _ => BadgeVariant::Outline,
    };
    Badge::new(status).variant(variant)
}

fn header() -> TableHeader {
    TableHeader::new().row(
        TableRow::new()
            .cell(TableHead::new("Invoice"))
            .cell(TableHead::new("Status"))
            .cell(TableHead::new("Method"))
            .cell(TableHead::new("Amount").align_end()),
    )
}

pub fn page(window: &mut Window, cx: &mut App) -> AnyElement {
    let selected = window.use_keyed_state("table-page-selected", cx, |_, _| Some(1usize));
    let current = *selected.read(cx);

    let columns = [
        Column::Fixed(px(100.)),
        Column::Flex(1.),
        Column::Flex(1.),
        Column::Fixed(px(110.)),
    ];

    let plain = Table::new("table-plain")
        .columns(columns)
        .caption("A list of your recent invoices.")
        .header(header())
        .body(
            TableBody::new().rows(INVOICES.iter().map(|(id, s, method, amount)| {
                TableRow::new()
                    .cell(TableCell::new(*id))
                    .cell(TableCell::new(*s))
                    .cell(TableCell::new(*method))
                    .cell(TableCell::new(*amount).align_end())
            })),
        )
        .footer(
            TableFooter::new().row(
                TableRow::new()
                    .cell(TableCell::new("Total"))
                    .cell(TableCell::new(""))
                    .cell(TableCell::new(""))
                    .cell(TableCell::new("$2,250.00").align_end()),
            ),
        );

    let selectable = Table::new("table-select")
        .columns(columns)
        .header(header())
        .body(
            TableBody::new().rows(INVOICES.iter().take(4).enumerate().map(
                |(i, (id, s, method, amount))| {
                    let selected = selected.clone();
                    TableRow::new()
                        .selected(current == Some(i))
                        .on_click(move |_, _, cx| {
                            selected.update(cx, |sel, cx| {
                                *sel = if *sel == Some(i) { None } else { Some(i) };
                                cx.notify();
                            })
                        })
                        .cell(TableCell::new(*id))
                        .cell(TableCell::new(status(s)))
                        .cell(TableCell::new(*method))
                        .cell(TableCell::new(*amount).align_end())
                },
            )),
        );

    layout_page(TITLE)
        .child(
            section("Header, body, footer and caption")
                .child(note("Hover a row to tint it.", cx))
                .child(div().w(px(640.)).child(plain)),
        )
        .child(
            section("Selectable rows")
                .child(note(
                    "Click a row, or Tab to it and press Enter or Space, to select it.",
                    cx,
                ))
                .child(div().w(px(640.)).child(selectable))
                .child(note(
                    match current {
                        Some(i) => format!("Selected {}", INVOICES[i].0),
                        None => "Nothing selected".into(),
                    },
                    cx,
                )),
        )
        .into_any_element()
}
