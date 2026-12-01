//! Styling and geometry for the supplied resource-to-dependency links.
use pitwall_extension::{canvas::Shape, style::Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    Normal,
    DependsOn,
    RequiredBy,
    Dimmed,
}
impl Emphasis {
    pub fn for_edge((from, to): (usize, usize), selected: Option<usize>) -> Self {
        match selected {
            None => Self::Normal,
            Some(index) if from == index => Self::DependsOn,
            Some(index) if to == index => Self::RequiredBy,
            Some(_) => Self::Dimmed,
        }
    }
}

type Point = (f32, f32);
#[derive(Debug)]
pub struct Bend {
    pub before: Point,
    pub at: Point,
    pub after: Point,
}
#[derive(Debug)]
pub struct Route {
    pub start: Point,
    pub end: Point,
    pub bends: Vec<Bend>,
    /// Tip first; always points to the supplied dependency endpoint.
    pub arrow: [Point; 3],
}

pub fn route(points: &[Point]) -> Option<Route> {
    if points.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return None;
    }
    let mut distinct: Vec<Point> = Vec::new();
    for &point in points {
        if distinct.last().copied() != Some(point) {
            distinct.push(point);
        }
    }
    if distinct.len() < 2 {
        return None;
    }
    if distinct
        .windows(2)
        .any(|p| !(p[1].0 - p[0].0).hypot(p[1].1 - p[0].1).is_finite())
    {
        return None;
    }
    let start = distinct[0];
    let end = *distinct.last()?;
    let previous = distinct[distinct.len() - 2];
    let (dx, dy) = (end.0 - previous.0, end.1 - previous.1);
    let distance = dx.hypot(dy);
    let (ux, uy) = (dx / distance, dy / distance);
    let length = distance.min(10.);
    let half_width = length * 0.48;
    let arrow = [
        end,
        (
            end.0 - ux * length - uy * half_width,
            end.1 - uy * length + ux * half_width,
        ),
        (
            end.0 - ux * length + uy * half_width,
            end.1 - uy * length - ux * half_width,
        ),
    ];
    let bends = distinct
        .windows(3)
        .map(|points| {
            let (a, b, c) = (points[0], points[1], points[2]);
            let (ax, ay) = (b.0 - a.0, b.1 - a.1);
            let (bx, by) = (c.0 - b.0, c.1 - b.1);
            let (al, bl) = (ax.hypot(ay), bx.hypot(by));
            // Limit both neighboring corners to less than half a segment; curves
            // stay inside the original bend and cannot cross each other.
            let radius = if (ax * by - ay * bx).abs() < 0.001 {
                0.
            } else {
                6_f32.min(al * 0.4).min(bl * 0.4)
            };
            Bend {
                before: (b.0 - ax / al * radius, b.1 - ay / al * radius),
                at: b,
                after: (b.0 + bx / bl * radius, b.1 + by / bl * radius),
            }
        })
        .collect();
    Some(Route {
        start,
        end,
        bends,
        arrow,
    })
}

pub fn draw(route: &Route, emphasis: Emphasis) -> Vec<Shape> {
    let mut path = Shape::path().move_to(route.start.0, route.start.1);
    for bend in &route.bends {
        path = path.line_to(bend.before.0, bend.before.1);
        if bend.before != bend.after {
            path = path.quad_to(bend.at.0, bend.at.1, bend.after.0, bend.after.1);
        }
    }
    path = path.line_to(route.end.0, route.end.1);
    let (color, head, width) = match emphasis {
        Emphasis::Normal => (Token::Text3, Token::Text2, 1.7),
        Emphasis::DependsOn | Emphasis::RequiredBy => (Token::Focus, Token::Focus, 2.5),
        Emphasis::Dimmed => (Token::Text4, Token::Text4, 1.1),
    };
    let halo = path.clone().stroke(Token::Surface, width + 3.);
    let mut line = path.stroke(color, width);
    if emphasis == Emphasis::RequiredBy {
        line = line.dash([6., 3.]);
    }
    let [tip, left, right] = route.arrow;
    let arrow = Shape::path()
        .move_to(tip.0, tip.1)
        .line_to(left.0, left.1)
        .line_to(right.0, right.1)
        .close()
        .fill(head);
    vec![halo, line, arrow]
}
