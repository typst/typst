//! Marks, such as arrow heads, at the open ends of strokes.

use kurbo::{ParamCurve, PathSeg};
use typst_library::foundations::Smart;
use typst_library::layout::{Abs, Frame, FrameItem, GroupItem, Point, Size};
use typst_library::visualize::{
    Curve, CurveItem, FixedStroke, Geometry, LineCap, Mark, MarkKind, Marks, Paint,
    RelativeTo,
};
use typst_syntax::Span;

/// Strokes the curve and draws the marks at its open ends.
///
/// Arrow heads end at the curve's end points, so the stroke is shortened to
/// not poke through them. The returned items are positioned relative to the
/// curve's origin.
pub fn stroke_with_marks(
    curve: &Curve,
    mut stroke: FixedStroke,
    marks: Marks,
    span: Span,
) -> Vec<(Point, FrameItem)> {
    // A paint relative to the shape itself would span only the shortened
    // stroke or a single mark. To keep it spanning the whole stroke, as it
    // does without marks, everything goes into a hard frame covering the
    // unmarked stroke, and the paint becomes relative to that frame instead.
    let frame_bbox = relative_to_self(&stroke.paint).then(|| {
        let bbox = Geometry::Curve(curve.clone()).stroked(stroke.clone()).bbox(true);
        stroke.paint = stroke.paint.as_decoration();
        bbox
    });

    let mut subpaths = Subpath::split(curve);
    let mut heads = vec![];
    if let Some(mark) = marks.start
        && let Some(first) = subpaths.first_mut()
    {
        heads.extend(first.attach(End::Start, mark, &stroke));
    }
    if let Some(mark) = marks.end
        && let Some(last) = subpaths.last_mut()
    {
        heads.extend(last.attach(End::End, mark, &stroke));
    }

    let mut shaft = Curve::new();
    for subpath in &subpaths {
        subpath.write(&mut shaft);
    }

    let mut shapes = vec![];
    if !shaft.is_empty() {
        shapes.push(Geometry::Curve(shaft).stroked(stroke.clone()));
    }
    for head in heads {
        shapes.push(Geometry::Curve(head).filled(stroke.paint.clone()));
    }

    let Some(bbox) = frame_bbox else {
        return shapes
            .into_iter()
            .map(|shape| (Point::zero(), FrameItem::Shape(shape, span)))
            .collect();
    };

    let mut frame = Frame::hard(bbox.size());
    frame.push_multiple(
        shapes
            .into_iter()
            .map(|shape| (-bbox.min, FrameItem::Shape(shape, span))),
    );
    vec![(bbox.min, FrameItem::Group(GroupItem::new(frame)))]
}

/// Whether the paint's coordinate system is the bounding box of the shape it
/// is applied to.
fn relative_to_self(paint: &Paint) -> bool {
    !matches!(paint, Paint::Solid(_))
        && matches!(paint.relative(), Smart::Auto | Smart::Custom(RelativeTo::Self_))
}

/// One of the two ends of a subpath.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum End {
    Start,
    End,
}

/// A position on a subpath: a segment index and a parameter on it.
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd)]
struct Pos {
    seg: usize,
    t: f64,
}

/// A sequence of connected segments, started by a move.
struct Subpath {
    segs: Vec<PathSeg>,
    closed: bool,
    /// The part of the segments that is stroked, from `from` to `to`. The
    /// bounds only move inwards. Once they cross, nothing is stroked.
    from: Pos,
    to: Pos,
}

impl Subpath {
    /// Splits a curve into its subpaths, dropping those without segments.
    fn split(curve: &Curve) -> Vec<Self> {
        let mut subpaths = vec![];
        let mut start = kurbo::Point::ZERO;
        let mut cursor = start;
        let mut segs = vec![];

        let mut flush = |segs: &mut Vec<PathSeg>, closed: bool| {
            if !segs.is_empty() {
                let to = Pos { seg: segs.len() - 1, t: 1.0 };
                subpaths.push(Self {
                    segs: std::mem::take(segs),
                    closed,
                    from: Pos { seg: 0, t: 0.0 },
                    to,
                });
            }
        };

        for item in &curve.0 {
            match *item {
                CurveItem::Move(p) => {
                    flush(&mut segs, false);
                    start = to_kurbo(p);
                    cursor = start;
                }
                CurveItem::Line(p) => {
                    let p = to_kurbo(p);
                    segs.push(PathSeg::Line(kurbo::Line::new(cursor, p)));
                    cursor = p;
                }
                CurveItem::Cubic(c1, c2, p) => {
                    let p = to_kurbo(p);
                    segs.push(PathSeg::Cubic(kurbo::CubicBez::new(
                        cursor,
                        to_kurbo(c1),
                        to_kurbo(c2),
                        p,
                    )));
                    cursor = p;
                }
                CurveItem::Close => {
                    flush(&mut segs, true);
                    cursor = start;
                }
            }
        }
        flush(&mut segs, false);
        subpaths
    }

    /// Shortens the subpath at one end for the mark and returns the mark's
    /// outline, if the end is open and has a direction.
    fn attach(&mut self, end: End, mark: Mark, stroke: &FixedStroke) -> Option<Curve> {
        let thickness = stroke.thickness.to_raw();
        if self.closed || thickness <= 0.0 {
            return None;
        }

        let (outline, inset) = outline(mark, thickness);
        let anchor = self.anchor(end);
        let toward = if inset > 0.0 {
            // Round and square caps reach beyond the end of the stroke.
            let cap = match stroke.cap {
                LineCap::Butt => 0.0,
                LineCap::Round | LineCap::Square => thickness / 2.0,
            };
            match self.at_distance(end, inset + cap) {
                Some((pos, point)) => {
                    match end {
                        End::Start if pos > self.from => self.from = pos,
                        End::End if pos < self.to => self.to = pos,
                        _ => {}
                    }
                    point
                }
                // The whole subpath is hidden under the mark.
                None => {
                    self.from = Pos { seg: self.segs.len() - 1, t: 1.0 };
                    self.to = Pos { seg: 0, t: 0.0 };
                    self.other_end(end)?
                }
            }
        } else {
            self.tangent_point(end)?
        };

        let dir = anchor - toward;
        let length = len(dir);
        if length < 1e-9 {
            return None;
        }

        Some(place(outline, to_typst(anchor), dir / length))
    }

    /// The end point of the subpath at the given end.
    fn anchor(&self, end: End) -> kurbo::Point {
        match end {
            End::Start => self.segs[0].start(),
            End::End => self.segs[self.segs.len() - 1].end(),
        }
    }

    /// The segment indices, ordered from the given end inwards.
    fn inwards(&self, end: End) -> impl Iterator<Item = usize> {
        let n = self.segs.len();
        (0..n).map(move |k| if end == End::Start { k } else { n - 1 - k })
    }

    /// Finds the position closest to the given end, measured along the
    /// subpath, that lies at the given straight distance from the end point.
    fn at_distance(&self, end: End, distance: f64) -> Option<(Pos, kurbo::Point)> {
        const SAMPLES: usize = 16;

        let anchor = self.anchor(end);
        let near = |seg: usize, f: f64| Pos {
            seg,
            t: if end == End::Start { f } else { 1.0 - f },
        };
        let dist = |pos: Pos| len(self.segs[pos.seg].eval(pos.t) - anchor);

        for seg in self.inwards(end) {
            let steps = match self.segs[seg] {
                PathSeg::Line(_) => 1,
                _ => SAMPLES,
            };
            let mut inside = near(seg, 0.0);
            for step in 1..=steps {
                let outside = near(seg, step as f64 / steps as f64);
                if dist(outside) < distance {
                    inside = outside;
                    continue;
                }

                let (mut a, mut b) = (inside.t, outside.t);
                for _ in 0..50 {
                    let mid = Pos { seg, t: (a + b) / 2.0 };
                    if dist(mid) < distance {
                        a = mid.t;
                    } else {
                        b = mid.t;
                    }
                }
                let pos = Pos { seg, t: b };
                return Some((pos, self.segs[seg].eval(b)));
            }
        }
        None
    }

    /// The end point at the other end, if it differs from this one.
    fn other_end(&self, end: End) -> Option<kurbo::Point> {
        let other = match end {
            End::Start => End::End,
            End::End => End::Start,
        };
        let point = self.anchor(other);
        (point != self.anchor(end)).then_some(point)
    }

    /// A point from which the subpath runs into the given end along its
    /// tangent there.
    fn tangent_point(&self, end: End) -> Option<kurbo::Point> {
        let anchor = self.anchor(end);
        self.inwards(end)
            .flat_map(|seg| {
                let mut points = match self.segs[seg] {
                    PathSeg::Line(line) => vec![line.p0, line.p1],
                    PathSeg::Cubic(cubic) => vec![cubic.p0, cubic.p1, cubic.p2, cubic.p3],
                    PathSeg::Quad(quad) => vec![quad.p0, quad.p1, quad.p2],
                };
                if end == End::End {
                    points.reverse();
                }
                points
            })
            .find(|&point| len(point - anchor) > 1e-9)
    }

    /// Writes the stroked part of the subpath into the curve.
    fn write(&self, curve: &mut Curve) {
        if self.from >= self.to {
            return;
        }

        let mut first = true;
        for seg in self.from.seg..=self.to.seg {
            let a = if seg == self.from.seg { self.from.t } else { 0.0 };
            let b = if seg == self.to.seg { self.to.t } else { 1.0 };
            let part = match (a, b) {
                (0.0, 1.0) => self.segs[seg],
                _ => self.segs[seg].subsegment(a..b),
            };
            if first {
                curve.move_(to_typst(part.start()));
                first = false;
            }
            if let PathSeg::Line(line) = part {
                curve.line(to_typst(line.p1));
            } else {
                let c = part.to_cubic();
                curve.cubic(to_typst(c.p1), to_typst(c.p2), to_typst(c.p3));
            }
        }

        if self.closed {
            curve.close();
        }
    }
}

/// The outline of a mark pointing along the positive x-axis with its tip at
/// the origin, and the distance from the tip at which the stroke should end.
fn outline(mark: Mark, thickness: f64) -> (Curve, f64) {
    let t = thickness;
    let u = mark.scale.get() * (Abs::pt(0.6).to_raw() + t);
    let mut curve = Curve::new();
    let mut polygon = |points: &[(f64, f64)]| {
        curve.move_(point(points[0].0, points[0].1));
        for &(x, y) in &points[1..] {
            curve.line(point(x, y));
        }
        curve.close();
    };

    let inset = match mark.kind {
        MarkKind::Arrow => {
            let (a, b) = (3.0 * u, 2.4 * u);
            // The sine and cosine of the angle between an arm and the axis.
            let arm = (a * a + b * b).sqrt();
            let (sin, cos) = (b / arm, a / arm);
            let inner = t / sin;
            polygon(&[
                (0.0, 0.0),
                (-a, b),
                (-a - t * sin, b - t * cos),
                (-inner, 0.0),
                (-a - t * sin, -b + t * cos),
                (-a, -b),
            ]);
            inner
        }
        MarkKind::Stealth => {
            let (l, w) = (5.0 * u, 2.0 * u);
            polygon(&[(0.0, 0.0), (-l, w), (-0.7 * l, 0.0), (-l, -w)]);
            0.7 * l - 0.5 * t
        }
        MarkKind::Triangle => {
            let (l, w) = (4.0 * u, 1.5 * u);
            polygon(&[(0.0, 0.0), (-l, w), (-l, -w)]);
            l - 0.5 * t
        }
        MarkKind::Bar => {
            let h = 2.0 * u;
            polygon(&[(-t / 2.0, -h), (t / 2.0, -h), (t / 2.0, h), (-t / 2.0, h)]);
            0.0
        }
        MarkKind::Circle => {
            let r = 1.4 * u;
            curve = Curve::ellipse(Size::splat(Abs::raw(2.0 * r)));
            curve.translate(point(-r, -r));
            r - 0.5 * t
        }
    };

    (curve, inset)
}

/// Rotates the outline to point along the unit vector and moves it to the
/// anchor.
fn place(mut curve: Curve, anchor: Point, dir: kurbo::Vec2) -> Curve {
    let (cos, sin) = (dir.x, dir.y);
    let map = |p: &mut Point| {
        let (x, y) = (p.x.to_raw(), p.y.to_raw());
        *p = anchor + point(x * cos - y * sin, x * sin + y * cos);
    };
    for item in &mut curve.0 {
        match item {
            CurveItem::Move(p) | CurveItem::Line(p) => map(p),
            CurveItem::Cubic(p1, p2, p3) => {
                map(p1);
                map(p2);
                map(p3);
            }
            CurveItem::Close => {}
        }
    }
    curve
}

/// The length of a vector, computed deterministically across platforms.
fn len(v: kurbo::Vec2) -> f64 {
    v.hypot2().sqrt()
}

fn point(x: f64, y: f64) -> Point {
    Point::new(Abs::raw(x), Abs::raw(y))
}

fn to_kurbo(p: Point) -> kurbo::Point {
    kurbo::Point::new(p.x.to_raw(), p.y.to_raw())
}

fn to_typst(p: kurbo::Point) -> Point {
    point(p.x, p.y)
}
