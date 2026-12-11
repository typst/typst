use crate::path::SvgPathBuilder;
use crate::write::{SvgElem, SvgTransform, SvgUrl, SvgWrite};
use crate::{SVGRenderer, State};
use ecow::EcoString;
use typst_library::layout::{Point, Ratio, Transform};
use typst_library::visualize::{
    Curve, CurveItem, FixedStroke, Geometry, LineCap, LineJoin, Paint, Shape,
    ShapeOrText, StrokeOrFill,
};

impl SVGRenderer<'_> {
    /// Render a shape element.
    pub(super) fn render_shape(
        &mut self,
        svg: &mut SvgElem,
        state: &State,
        shape: &Shape,
    ) {
        let svg = &mut svg.elem("path");

        if let Some(paint) = &shape.fill {
            let (aspect_ratio, transform) = self.paint_transform(
                state,
                paint,
                ShapeOrText::Shape(shape),
                StrokeOrFill::Fill,
            );
            self.write_fill(svg, paint, shape.fill_rule, aspect_ratio, transform);
        } else {
            svg.attr("fill", "none");
        }

        if let Some(stroke) = &shape.stroke {
            let (aspect_ratio, transform) = self.paint_transform(
                state,
                &stroke.paint,
                ShapeOrText::Shape(shape),
                StrokeOrFill::Stroke,
            );
            self.write_stroke(svg, stroke, aspect_ratio, transform);
        }

        if !state.transform.is_identity() {
            svg.attr("transform", SvgTransform(state.transform));
        }

        let path = convert_geometry_to_path(&shape.geometry);
        svg.attr("d", path);
    }

    /// Write a stroke attribute.
    pub(super) fn write_stroke(
        &mut self,
        svg: &mut SvgElem,
        stroke: &FixedStroke,
        aspect_ratio: Ratio,
        transform: Transform,
    ) {
        match &stroke.paint {
            Paint::Solid(color) => {
                svg.attr("stroke", color);
            }
            Paint::Gradient(gradient) => {
                let id = self.push_gradient(gradient, aspect_ratio, transform);
                svg.attr("stroke", SvgUrl(id));
            }
            Paint::Tiling(tiling) => {
                let id = self.push_tiling(tiling, transform);
                svg.attr("stroke", SvgUrl(id));
            }
        }

        svg.attr("stroke-width", stroke.thickness.to_pt());
        svg.attr(
            "stroke-linecap",
            match stroke.cap {
                LineCap::Butt => "butt",
                LineCap::Round => "round",
                LineCap::Square => "square",
            },
        );
        svg.attr(
            "stroke-linejoin",
            match stroke.join {
                LineJoin::Miter => "miter",
                LineJoin::Round => "round",
                LineJoin::Bevel => "bevel",
            },
        );
        svg.attr("stroke-miterlimit", stroke.miter_limit.get());
        if let Some(dash) = &stroke.dash {
            svg.attr("stroke-dashoffset", dash.phase.to_pt());
            svg.attr_with("stroke-dasharray", |attr| {
                attr.push_nums(dash.array.iter().map(|dash| dash.to_pt()));
            });
        }
    }
}

/// Convert a geometry to an SVG path.
#[comemo::memoize]
fn convert_geometry_to_path(geometry: &Geometry) -> EcoString {
    let mut builder = SvgPathBuilder::with_translate(Point::zero());
    match geometry {
        &Geometry::Line(t) => builder.line_to(t),
        &Geometry::Rect(size) => builder.rect(size),
        Geometry::Curve(p) => {
            return convert_curve(p);
        }
    }
    builder.finish()
}

pub fn convert_curve(curve: &Curve) -> EcoString {
    let mut builder = SvgPathBuilder::with_translate(Point::zero());
    for item in &curve.0 {
        match *item {
            CurveItem::Move(pos) => builder.move_to(pos),
            CurveItem::Line(pos) => builder.line_to(pos),
            CurveItem::Cubic(p1, p2, p3) => builder.curve_to(p1, p2, p3),
            CurveItem::Close => builder.close(),
        }
    }
    builder.finish()
}
