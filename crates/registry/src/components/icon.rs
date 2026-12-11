//! A small icon set drawn with GPUI paths, so it needs no asset files.
//!
//! Each icon is geometry on a 24x24 grid, stroked 2 units wide with round
//! caps and joins (the common outline-icon look), scaled to the element's
//! size. The color defaults to the inherited text color, like SVG's
//! `currentColor`.
//!
//! ```text
//! Icon::new(IconName::Check).size(px(16.)).color(cx.theme().colors.primary)
//! ```

use gpui::{
    App, Bounds, Hsla, IntoElement, LineCap, LineJoin, ParentElement, PathBuilder, PathStyle,
    Pixels, Point, RenderOnce, StrokeOptions, Styled, Window, canvas, div, point, px,
};

/// The icons in the set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconName {
    Calendar,
    Check,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    Circle,
    Copy,
    Dot,
    Loader,
    Minus,
    Plus,
    Search,
    X,
}

/// One piece of an icon, in 24x24 grid units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// An open polyline, stroked.
    Line(&'static [(f32, f32)]),
    /// A rounded rectangle outline, stroked.
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
    },
    /// A circle outline, stroked.
    Circle { cx: f32, cy: f32, r: f32 },
    /// A filled circle.
    Disc { cx: f32, cy: f32, r: f32 },
    /// A circular arc, stroked, from `start` degrees (0 = 3 o'clock)
    /// clockwise through `sweep` degrees.
    Arc {
        cx: f32,
        cy: f32,
        r: f32,
        start: f32,
        sweep: f32,
    },
}

/// The grid an icon is drawn on.
pub const VIEW_BOX: f32 = 24.;
/// The stroke width, in grid units.
pub const STROKE: f32 = 2.;

impl IconName {
    pub const ALL: [IconName; 14] = [
        IconName::Calendar,
        IconName::Check,
        IconName::ChevronDown,
        IconName::ChevronLeft,
        IconName::ChevronRight,
        IconName::ChevronUp,
        IconName::Circle,
        IconName::Copy,
        IconName::Dot,
        IconName::Loader,
        IconName::Minus,
        IconName::Plus,
        IconName::Search,
        IconName::X,
    ];

    /// The icon's kebab-case name, e.g. `chevron-down`.
    pub fn name(self) -> &'static str {
        match self {
            IconName::Calendar => "calendar",
            IconName::Check => "check",
            IconName::ChevronDown => "chevron-down",
            IconName::ChevronLeft => "chevron-left",
            IconName::ChevronRight => "chevron-right",
            IconName::ChevronUp => "chevron-up",
            IconName::Circle => "circle",
            IconName::Copy => "copy",
            IconName::Dot => "dot",
            IconName::Loader => "loader",
            IconName::Minus => "minus",
            IconName::Plus => "plus",
            IconName::Search => "search",
            IconName::X => "x",
        }
    }

    /// The icon's geometry on the 24x24 grid.
    pub fn shapes(self) -> &'static [Shape] {
        use Shape::*;
        match self {
            IconName::Calendar => &[
                Rect {
                    x: 3.,
                    y: 4.,
                    w: 18.,
                    h: 18.,
                    r: 2.,
                },
                Line(&[(8., 2.), (8., 6.)]),
                Line(&[(16., 2.), (16., 6.)]),
                Line(&[(3., 10.), (21., 10.)]),
            ],
            IconName::Check => &[Line(&[(20., 6.), (9., 17.), (4., 12.)])],
            IconName::ChevronDown => &[Line(&[(6., 9.), (12., 15.), (18., 9.)])],
            IconName::ChevronLeft => &[Line(&[(15., 6.), (9., 12.), (15., 18.)])],
            IconName::ChevronRight => &[Line(&[(9., 6.), (15., 12.), (9., 18.)])],
            IconName::ChevronUp => &[Line(&[(6., 15.), (12., 9.), (18., 15.)])],
            IconName::Circle => &[Circle {
                cx: 12.,
                cy: 12.,
                r: 10.,
            }],
            IconName::Copy => &[
                Rect {
                    x: 8.,
                    y: 8.,
                    w: 14.,
                    h: 14.,
                    r: 2.,
                },
                // The sheet behind, visible above and left of the front one.
                Line(&[(4., 16.), (2., 16.), (2., 2.), (16., 2.), (16., 4.)]),
            ],
            IconName::Dot => &[Disc {
                cx: 12.,
                cy: 12.,
                r: 4.,
            }],
            IconName::Loader => &[Arc {
                cx: 12.,
                cy: 12.,
                r: 9.,
                start: 0.,
                sweep: 300.,
            }],
            IconName::Minus => &[Line(&[(5., 12.), (19., 12.)])],
            IconName::Plus => &[
                Line(&[(5., 12.), (19., 12.)]),
                Line(&[(12., 5.), (12., 19.)]),
            ],
            IconName::Search => &[
                Circle {
                    cx: 11.,
                    cy: 11.,
                    r: 8.,
                },
                Line(&[(21., 21.), (16.65, 16.65)]),
            ],
            IconName::X => &[Line(&[(18., 6.), (6., 18.)]), Line(&[(6., 6.), (18., 18.)])],
        }
    }
}

/// Maps a grid point into `bounds`: the grid is scaled to the shorter side
/// and centered, so icons never stretch.
pub fn to_px((x, y): (f32, f32), bounds: Bounds<Pixels>) -> Point<Pixels> {
    let side = bounds.size.width.min(bounds.size.height);
    let scale = side / VIEW_BOX;
    let left = bounds.origin.x + (bounds.size.width - side) / 2.;
    let top = bounds.origin.y + (bounds.size.height - side) / 2.;
    point(left + scale * x, top + scale * y)
}

/// A path builder for `shape` drawn into `bounds`.
pub fn path(shape: &Shape, bounds: Bounds<Pixels>) -> PathBuilder {
    let scale = bounds.size.width.min(bounds.size.height) / VIEW_BOX;
    let at = |x: f32, y: f32| to_px((x, y), bounds);
    let radii = |r: f32| point(scale * r, scale * r);
    let mut builder = match shape {
        Shape::Disc { .. } => PathBuilder::fill(),
        _ => PathBuilder::stroke(scale * STROKE).with_style(PathStyle::Stroke(StrokeOptions {
            line_width: f32::from(scale * STROKE),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        })),
    };
    match *shape {
        Shape::Line(points) => {
            let points: Vec<Point<Pixels>> = points.iter().map(|&(x, y)| at(x, y)).collect();
            builder.add_polygon(&points, false);
        }
        Shape::Rect { x, y, w, h, r } => {
            let (right, bottom) = (x + w, y + h);
            builder.move_to(at(x + r, y));
            builder.line_to(at(right - r, y));
            builder.arc_to(radii(r), px(0.), false, true, at(right, y + r));
            builder.line_to(at(right, bottom - r));
            builder.arc_to(radii(r), px(0.), false, true, at(right - r, bottom));
            builder.line_to(at(x + r, bottom));
            builder.arc_to(radii(r), px(0.), false, true, at(x, bottom - r));
            builder.line_to(at(x, y + r));
            builder.arc_to(radii(r), px(0.), false, true, at(x + r, y));
            builder.close();
        }
        Shape::Circle { cx, cy, r } | Shape::Disc { cx, cy, r } => {
            builder.move_to(at(cx + r, cy));
            builder.arc_to(radii(r), px(0.), false, true, at(cx - r, cy));
            builder.arc_to(radii(r), px(0.), false, true, at(cx + r, cy));
            builder.close();
        }
        Shape::Arc {
            cx,
            cy,
            r,
            start,
            sweep,
        } => {
            let on_circle = |degrees: f32| {
                let t = degrees.to_radians();
                at(cx + r * t.cos(), cy + r * t.sin())
            };
            builder.move_to(on_circle(start));
            builder.arc_to(
                radii(r),
                px(0.),
                sweep > 180.,
                true,
                on_circle(start + sweep),
            );
        }
    }
    builder
}

/// An icon from [`IconName`], 16px and the inherited text color by default.
#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: Pixels,
    color: Option<Hsla>,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: px(16.),
            color: None,
        }
    }

    /// Width and height.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into();
        self
    }

    /// A fixed color instead of the inherited text color.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl From<IconName> for Icon {
    fn from(name: IconName) -> Self {
        Icon::new(name)
    }
}

impl RenderOnce for Icon {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Icon { name, size, color } = self;
        div().flex_none().size(size).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let color = color.unwrap_or_else(|| window.text_style().color);
                    for shape in name.shapes() {
                        if let Ok(path) = path(shape, bounds).build() {
                            window.paint_path(path, color);
                        }
                    }
                },
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, px, size};

    fn points(shape: &Shape) -> Vec<(f32, f32)> {
        match *shape {
            Shape::Line(points) => points.to_vec(),
            Shape::Rect { x, y, w, h, .. } => vec![(x, y), (x + w, y + h)],
            Shape::Circle { cx, cy, r }
            | Shape::Disc { cx, cy, r }
            | Shape::Arc { cx, cy, r, .. } => vec![(cx - r, cy - r), (cx + r, cy + r)],
        }
    }

    #[test]
    fn every_icon_has_geometry_inside_the_view_box() {
        // The 2-unit stroke reaches 1 unit past a point; keep it all inside
        // the 24-unit box so nothing is clipped at any size.
        for icon in IconName::ALL {
            assert!(!icon.shapes().is_empty(), "{icon:?}");
            for shape in icon.shapes() {
                for (x, y) in points(shape) {
                    assert!(
                        (1. ..=23.).contains(&x) && (1. ..=23.).contains(&y),
                        "{icon:?}: {shape:?} reaches ({x}, {y})"
                    );
                }
            }
        }
    }

    #[test]
    fn all_lists_every_icon_once() {
        let mut names: Vec<&str> = IconName::ALL.iter().map(|i| i.name()).collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
        for name in [
            "check",
            "chevron-up",
            "chevron-down",
            "chevron-left",
            "chevron-right",
            "x",
            "circle",
            "dot",
            "search",
            "loader",
            "minus",
            "plus",
            "calendar",
            "copy",
        ] {
            assert!(names.contains(&name), "missing {name}");
        }
    }

    #[test]
    fn chevrons_mirror_each_other() {
        let line = |icon: IconName| match icon.shapes() {
            [Shape::Line(points)] => points.to_vec(),
            other => panic!("{icon:?}: {other:?}"),
        };
        let flip_x = |p: Vec<(f32, f32)>| -> Vec<(f32, f32)> {
            p.into_iter().map(|(x, y)| (24. - x, y)).collect()
        };
        let flip_y = |p: Vec<(f32, f32)>| -> Vec<(f32, f32)> {
            p.into_iter().map(|(x, y)| (x, 24. - y)).collect()
        };
        assert_eq!(
            line(IconName::ChevronLeft),
            flip_x(line(IconName::ChevronRight))
        );
        assert_eq!(
            line(IconName::ChevronUp),
            flip_y(line(IconName::ChevronDown))
        );
    }

    #[test]
    fn view_box_maps_onto_the_element_bounds() {
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(48.), px(48.)));
        assert_eq!(to_px((0., 0.), bounds), point(px(10.), px(20.)));
        assert_eq!(to_px((24., 24.), bounds), point(px(58.), px(68.)));
        assert_eq!(to_px((12., 6.), bounds), point(px(34.), px(32.)));
        // Non-square bounds: the icon stays square and centered.
        let wide = Bounds::new(point(px(0.), px(0.)), size(px(40.), px(24.)));
        assert_eq!(to_px((0., 0.), wide), point(px(8.), px(0.)));
        assert_eq!(to_px((24., 24.), wide), point(px(32.), px(24.)));
    }

    #[test]
    fn every_shape_builds_a_path_at_common_sizes() {
        for side in [12., 16., 24., 48.] {
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(side), px(side)));
            for icon in IconName::ALL {
                for shape in icon.shapes() {
                    path(shape, bounds)
                        .build()
                        .unwrap_or_else(|e| panic!("{icon:?} at {side}px: {shape:?}: {e}"));
                }
            }
        }
    }
}
