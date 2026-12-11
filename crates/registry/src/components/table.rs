//! A data table (shadcn `Table` and its parts).
//!
//! `Table` holds an optional `TableHeader`, a `TableBody`, an optional
//! `TableFooter` and a `TableCaption` under it. Each section holds
//! `TableRow`s of `TableHead` (header) or `TableCell` cells. GPUI has no
//! table layout, so the table sets column widths once with `.columns(..)`
//! (equal shares by default) and every row follows them, which keeps the
//! columns lined up.
//!
//! Rows tint on hover. `.selected(true)` marks a row (shadcn's
//! `data-state=selected`). A row with `on_click` is also a tab stop with a
//! focus ring, and Enter or Space activates it.
//!
//! ```text
//! Table::new("invoices")
//!     .columns([Column::Fixed(px(100.)), Column::Flex(1.), Column::Fixed(px(100.))])
//!     .caption("A list of your recent invoices.")
//!     .header(TableHeader::new().row(TableRow::new()
//!         .cell(TableHead::new("Invoice")).cell(TableHead::new("Status"))
//!         .cell(TableHead::new("Amount").align_end())))
//!     .body(TableBody::new().row(TableRow::new().selected(true)
//!         .on_click(|_, _, cx| open_invoice(cx))
//!         .cell(TableCell::new("INV001")).cell(TableCell::new("Paid"))
//!         .cell(TableCell::new("$250.00").align_end())))
//! ```

use gpui::{
    AnyElement, App, ClickEvent, DefiniteLength, Div, ElementId, FontWeight, Hsla,
    InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::components::focus_ring::FocusRing;
use crate::theme::{ActiveTheme, Theme};

/// How wide a column is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Column {
    /// A fixed width.
    Fixed(Pixels),
    /// A share of the width left after the fixed columns.
    Flex(f32),
}

impl Default for Column {
    fn default() -> Self {
        Column::Flex(1.)
    }
}

impl Column {
    /// Sizes a cell for this column.
    fn apply(self, cell: Div) -> Div {
        match self {
            Column::Fixed(width) => cell.flex_none().w(width),
            Column::Flex(share) => {
                let mut cell = cell
                    .flex_basis(DefiniteLength::Absolute(px(0.).into()))
                    .min_w_0();
                cell.style().flex_grow = Some(share.max(0.));
                cell.style().flex_shrink = Some(1.);
                cell
            }
        }
    }
}

/// The column of `index` in `columns`; columns past the end share the
/// remaining space equally.
pub fn column_at(columns: &[Column], index: usize) -> Column {
    columns.get(index).copied().unwrap_or_default()
}

/// Horizontal alignment of a cell's content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// One cell: a `TableHead` or a `TableCell`.
pub struct Cell {
    content: AnyElement,
    head: bool,
    align: Align,
}

macro_rules! cell_type {
    ($name:ident, $head:literal, $doc:literal) => {
        #[doc = $doc]
        pub struct $name(Cell);

        impl $name {
            pub fn new(content: impl IntoElement) -> Self {
                Self(Cell {
                    content: content.into_any_element(),
                    head: $head,
                    align: Align::Start,
                })
            }

            pub fn align(mut self, align: Align) -> Self {
                self.0.align = align;
                self
            }

            /// Right-aligns the content (shadcn's `text-right`), e.g. for
            /// amounts.
            pub fn align_end(self) -> Self {
                self.align(Align::End)
            }
        }

        impl From<$name> for Cell {
            fn from(cell: $name) -> Cell {
                cell.0
            }
        }
    };
}

cell_type!(TableHead, true, "A header cell: medium weight, 40px tall.");
cell_type!(TableCell, false, "A body or footer cell.");

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(Default)]
pub struct TableRow {
    cells: Vec<Cell>,
    selected: bool,
    on_click: Option<ClickHandler>,
}

impl TableRow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cell(mut self, cell: impl Into<Cell>) -> Self {
        self.cells.push(cell.into());
        self
    }

    pub fn cells(mut self, cells: impl IntoIterator<Item = impl Into<Cell>>) -> Self {
        self.cells.extend(cells.into_iter().map(Into::into));
        self
    }

    /// Marks the row as selected (a muted background).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Makes the row clickable and a tab stop.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

macro_rules! section_type {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Default)]
        pub struct $name {
            rows: Vec<TableRow>,
        }

        impl $name {
            pub fn new() -> Self {
                Self::default()
            }

            pub fn row(mut self, row: TableRow) -> Self {
                self.rows.push(row);
                self
            }

            pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
                self.rows.extend(rows);
                self
            }
        }
    };
}

section_type!(TableHeader, "The header rows, with a border underneath.");
section_type!(TableBody, "The body rows.");
section_type!(TableFooter, "Summary rows on a muted background.");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Header,
    Body,
    Footer,
}

impl Section {
    fn name(self) -> &'static str {
        match self {
            Section::Header => "header",
            Section::Body => "body",
            Section::Footer => "footer",
        }
    }
}

#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    columns: Vec<Column>,
    caption: Option<SharedString>,
    header: Option<TableHeader>,
    body: TableBody,
    footer: Option<TableFooter>,
}

impl Table {
    /// `id` keys the focus handles of clickable rows; keep it stable.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            columns: Vec::new(),
            caption: None,
            header: None,
            body: TableBody::new(),
            footer: None,
        }
    }

    /// Column widths, in order. Columns without an entry share the free
    /// space equally.
    pub fn columns(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }

    /// shadcn `TableCaption`: muted text under the table.
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    pub fn header(mut self, header: TableHeader) -> Self {
        self.header = Some(header);
        self
    }

    pub fn body(mut self, body: TableBody) -> Self {
        self.body = body;
        self
    }

    pub fn footer(mut self, footer: TableFooter) -> Self {
        self.footer = Some(footer);
        self
    }
}

/// A row's background: muted when selected (hovering doesn't change it,
/// as in shadcn where the selected state wins), a lighter muted tint while
/// hovered, and none otherwise.
pub fn row_fill(selected: bool, hovered: bool, theme: &Theme) -> Option<Hsla> {
    let muted = theme.colors.muted;
    match (selected, hovered) {
        (true, _) => Some(muted),
        (false, true) => Some(muted.opacity(0.5)),
        (false, false) => None,
    }
}

/// Everything a row needs to draw itself.
struct RowContext<'a> {
    table: &'a ElementId,
    columns: &'a [Column],
    theme: &'a Theme,
    section: Section,
    index: usize,
    /// Rows draw a bottom border, except the last body row.
    border: bool,
}

fn render_row(row: TableRow, rc: RowContext, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = rc.theme;
    let c = &theme.colors;
    let cells = row.cells.into_iter().enumerate().map(|(i, cell)| {
        let el = column_at(rc.columns, i)
            .apply(div())
            .flex()
            .items_center()
            .px_2()
            .whitespace_nowrap()
            .overflow_hidden();
        let el = match cell.align {
            Align::Start => el.justify_start(),
            Align::Center => el.justify_center(),
            Align::End => el.justify_end(),
        };
        let el = if cell.head {
            el.h(px(40.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.foreground)
        } else {
            el.p_2()
        };
        el.child(cell.content)
    });

    let id = ElementId::from(SharedString::from(format!(
        "{}-{}-{}",
        rc.table,
        rc.section.name(),
        rc.index
    )));
    let mut el = div()
        .id(id.clone())
        .flex()
        .w_full()
        .items_center()
        .children(cells);
    if let Some(fill) = row_fill(row.selected, false, theme) {
        el = el.bg(fill);
    }
    if let Some(fill) = row_fill(row.selected, true, theme) {
        el = el.hover(move |s| s.bg(fill));
    }
    if rc.border {
        el = el.border_b_1().border_color(c.border);
    }
    match row.on_click {
        None => el.into_any_element(),
        Some(handler) => {
            let focus = window
                .use_keyed_state(id, cx, |_, cx| cx.focus_handle().tab_stop(true))
                .read(cx)
                .clone();
            el.track_focus(&focus)
                .focus_ring(theme)
                .cursor_pointer()
                .on_click(handler)
                .into_any_element()
        }
    }
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let mut sections: Vec<(Section, Vec<TableRow>)> = Vec::new();
        if let Some(header) = self.header {
            sections.push((Section::Header, header.rows));
        }
        sections.push((Section::Body, self.body.rows));
        if let Some(footer) = self.footer {
            sections.push((Section::Footer, footer.rows));
        }

        let mut table = div().flex().flex_col().w_full().text_sm();
        for (section, rows) in sections {
            let len = rows.len();
            let mut group = div().flex().flex_col().w_full();
            group = match section {
                Section::Footer => group
                    .border_t_1()
                    .border_color(theme.colors.border)
                    .bg(theme.colors.muted.opacity(0.5))
                    .font_weight(FontWeight::MEDIUM),
                _ => group,
            };
            for (index, row) in rows.into_iter().enumerate() {
                let border = match section {
                    Section::Header => true,
                    Section::Body => index + 1 < len,
                    Section::Footer => false,
                };
                let rc = RowContext {
                    table: &self.id,
                    columns: &self.columns,
                    theme: &theme,
                    section,
                    index,
                    border,
                };
                group = group.child(render_row(row, rc, window, cx));
            }
            table = table.child(group);
        }
        table.children(self.caption.map(|caption| {
            div()
                .mt_4()
                .w_full()
                .flex()
                .justify_center()
                .text_color(theme.colors.muted_foreground)
                .child(caption)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render,
        TestAppContext, VisualTestContext, point,
    };
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn missing_columns_share_the_space() {
        let columns = [Column::Fixed(px(80.))];
        assert_eq!(column_at(&columns, 0), Column::Fixed(px(80.)));
        assert_eq!(column_at(&columns, 1), Column::Flex(1.));
        assert_eq!(column_at(&[], 5), Column::Flex(1.));
    }

    #[test]
    fn selection_wins_over_hover() {
        for t in [Theme::light(), Theme::dark()] {
            let muted = t.colors.muted;
            assert_eq!(row_fill(false, false, &t), None);
            assert_eq!(row_fill(false, true, &t), Some(muted.opacity(0.5)));
            assert_eq!(row_fill(true, false, &t), Some(muted));
            assert_eq!(
                row_fill(true, true, &t),
                Some(muted),
                "hover doesn't fade it"
            );
        }
    }

    type Log = Rc<RefCell<Vec<usize>>>;

    struct View {
        log: Log,
    }

    fn probe(name: String) -> impl IntoElement {
        div().debug_selector(move || name).size(px(10.))
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = |section: &str, i: usize| {
                TableRow::new()
                    .cells((0..3).map(move |c| TableCell::new(probe(format!("{section}{i}-{c}")))))
            };
            let body = (0..3).map(|i| {
                let log = self.log.clone();
                let r = row("body", i).selected(i == 1);
                // The middle row is not clickable.
                if i == 1 {
                    r
                } else {
                    r.on_click(move |_, _, _| log.borrow_mut().push(i))
                }
            });
            div().w(px(400.)).child(
                Table::new("t")
                    .columns([Column::Fixed(px(100.)), Column::Flex(1.), Column::Flex(1.)])
                    .header(
                        TableHeader::new().row(
                            TableRow::new()
                                .cells((0..3).map(|c| TableHead::new(probe(format!("head-{c}"))))),
                        ),
                    )
                    .body(TableBody::new().rows(body))
                    .footer(TableFooter::new().row(row("foot", 0)))
                    .caption("Caption"),
            )
        }
    }

    async fn open(cx: &mut TestAppContext) -> (VisualTestContext, Log) {
        cx.update(crate::theme::init);
        let log = Log::default();
        let view_log = log.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), move |_, cx| {
                    cx.new(|_| View { log: view_log })
                })
            })
            .await
            .unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        (cx, log)
    }

    #[gpui::test]
    async fn columns_line_up_across_header_body_and_footer(cx: &mut TestAppContext) {
        let (mut cx, _) = open(cx).await;
        let rows: [[&'static str; 3]; 5] = [
            ["head-0", "head-1", "head-2"],
            ["body0-0", "body0-1", "body0-2"],
            ["body1-0", "body1-1", "body1-2"],
            ["body2-0", "body2-1", "body2-2"],
            ["foot0-0", "foot0-1", "foot0-2"],
        ];
        let mut x = |name| cx.debug_bounds(name).unwrap().left();
        let head = rows[0].map(&mut x);
        for row in &rows[1..] {
            assert_eq!(row.map(&mut x), head, "{row:?}");
        }
        // 8px of cell padding; a 100px fixed column, then two equal
        // shares of the remaining 300px.
        assert_eq!(head, [px(8.), px(108.), px(258.)]);
    }

    fn y_of(cx: &mut VisualTestContext, name: &'static str) -> f32 {
        f32::from(cx.debug_bounds(name).unwrap().center().y)
    }

    #[gpui::test]
    async fn clickable_rows_respond_to_mouse_and_keyboard(cx: &mut TestAppContext) {
        let (mut cx, log) = open(cx).await;
        for name in ["body0-1", "body1-1", "body2-1", "head-1"] {
            let y = y_of(&mut cx, name);
            // Click near the row's right edge, away from the probe.
            cx.simulate_click(point(px(390.), px(y)), Modifiers::none());
        }
        assert_eq!(*log.borrow(), [0, 2], "only clickable rows fire");

        // Tab reaches the two clickable rows in order and wraps.
        for _ in 0..3 {
            cx.update(|window, cx| window.focus_next(cx));
            cx.run_until_parked();
            let keystroke = Keystroke::parse("enter").unwrap();
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(KeyUpEvent { keystroke });
        }
        assert_eq!(*log.borrow(), [0, 2, 0, 2, 0]);
    }
}
