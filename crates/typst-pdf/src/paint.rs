//! Convert paint types from Typst to krilla.

use std::f64::consts::PI;

use krilla::color::separation::SeparationSpace;
use krilla::color::{self, cmyk, luma, rgb, separation};
use krilla::num::NormalizedF32;
use krilla::paint::{
    Fill, LinearGradient, Pattern, RadialGradient, SpreadMethod, Stop, Stroke,
    StrokeDash, SweepGradient,
};
use krilla::surface::Surface;
use typst_library::diag::SourceResult;
use typst_library::foundations::Smart;
use typst_library::layout::{Abs, Angle, Point, Quadrant, Ratio, Sides, Size, Transform};
use typst_library::visualize::{
    CmykConversion, Color, ColorSpace, DashPattern, FillRule, FixedStroke, Geometry,
    Gradient, Paint, ProcessColor, ProcessColorSpace, RelativeTo, Shape, SpotColor,
    Tiling, WeightedColor,
};
use typst_utils::Numeric;

use crate::convert::{FrameContext, GlobalContext, State, handle_frame};
use crate::tags;
use crate::util::{
    FillRuleExt, LineCapExt, LineJoinExt, SpotColorantToNameExt, TransformExt,
};

pub(crate) fn convert_fill(
    gc: &mut GlobalContext,
    state: &State,
    surface: &mut Surface,
    paint_: &Paint,
    fill_rule_: FillRule,
    on_text: bool,
    shape: Option<&Shape>,
) -> SourceResult<Fill> {
    let (paint, opacity) =
        convert_paint(gc, state, surface, paint_, on_text, shape, false)?;

    Ok(Fill {
        paint,
        rule: fill_rule_.to_krilla(),
        opacity: NormalizedF32::new(opacity as f32 / 255.0).unwrap(),
    })
}

pub(crate) fn convert_stroke(
    gc: &mut GlobalContext,
    state: &State,
    surface: &mut Surface,
    stroke: &FixedStroke,
    on_text: bool,
    shape: Option<&Shape>,
) -> SourceResult<Stroke> {
    let (paint, opacity) =
        convert_paint(gc, state, surface, &stroke.paint, on_text, shape, true)?;

    Ok(Stroke {
        paint,
        width: stroke.thickness.to_pt_f32(),
        miter_limit: stroke.miter_limit.get_f32(),
        line_join: stroke.join.to_krilla(),
        line_cap: stroke.cap.to_krilla(),
        opacity: NormalizedF32::new(opacity as f32 / 255.0).unwrap(),
        dash: stroke.dash.as_ref().map(convert_dash),
    })
}

fn convert_paint(
    gc: &mut GlobalContext,
    state: &State,
    surface: &mut Surface,
    paint: &Paint,
    on_text: bool,
    shape: Option<&Shape>,
    include_stroke_in_bbox: bool,
) -> SourceResult<(krilla::paint::Paint, u8)> {
    let (offset, mut size) = if let Some(s) = shape {
        let bbox = s.bbox(include_stroke_in_bbox);
        let (mut offset, mut size) = (bbox.min, bbox.size());
        // Special handling for rectangles (mirrors gradients for negative sizes)
        if let Geometry::Rect(rect) = s.geometry {
            if rect.x.signum() < 1.0 {
                offset.x += size.x;
                size.x *= -1.0;
            }
            if rect.y.signum() < 1.0 {
                offset.y += size.y;
                size.y *= -1.0;
            }
        }
        (offset, size)
    } else {
        (Point::zero(), Size::zero())
    };

    if size.x.is_zero() {
        size.x = Abs::pt(1.0);
    }
    if size.y.is_zero() {
        size.y = Abs::pt(1.0);
    }

    match paint {
        Paint::Solid(c) => {
            let (c, a) = convert_solid(gc.cmyk.as_ref(), c);
            Ok((c.into(), a))
        }
        Paint::Gradient(g) => {
            Ok(convert_gradient(gc.cmyk.as_ref(), state, g, on_text, size, offset))
        }
        Paint::Tiling(p) => convert_pattern(gc, state, surface, p, on_text),
    }
}

/// Converts a solid color, turning it into CMYK first if a conversion is
/// given.
pub(crate) fn convert_solid(
    conversion: Option<&CmykConversion>,
    color: &Color,
) -> (color::Color, u8) {
    match color {
        Color::Process(color) => {
            let (color, alpha) = convert_process_solid(conversion, *color);
            (color.into(), alpha)
        }
        Color::Spot(color) => (convert_spot(conversion, color).into(), 255),
    }
}

fn convert_process_solid(
    conversion: Option<&CmykConversion>,
    color: ProcessColor,
) -> (color::RegularColor, u8) {
    if let Some(conversion) = conversion {
        let (cmyk, alpha) = conversion.convert(color);
        let alpha = (alpha * 255.0).round() as u8;
        return (convert_cmyk(ProcessColor::Cmyk(cmyk)).into(), alpha);
    }

    match color.space() {
        ProcessColorSpace::D65Gray => {
            let (c, a) = convert_luma(color);
            (c.into(), a)
        }
        ProcessColorSpace::Cmyk => (convert_cmyk(color).into(), 255),
        // Convert all other colors in different color spaces into RGB.
        _ => {
            let (c, a) = convert_rgb(color);
            (c.into(), a)
        }
    }
}

fn convert_cmyk(color: ProcessColor) -> cmyk::Color {
    let components = color.to_space(ProcessColorSpace::Cmyk).to_vec4_u8();

    cmyk::Color::new(components[0], components[1], components[2], components[3])
}

fn convert_rgb(color: ProcessColor) -> (rgb::Color, u8) {
    let components = color.to_space(ProcessColorSpace::Srgb).to_vec4_u8();
    (rgb::Color::new(components[0], components[1], components[2]), components[3])
}

fn convert_luma(color: ProcessColor) -> (luma::Color, u8) {
    let components = color.to_space(ProcessColorSpace::D65Gray).to_vec4_u8();
    (luma::Color::new(components[0]), components[3])
}

fn convert_spot(
    conversion: Option<&CmykConversion>,
    color: &SpotColor,
) -> separation::Color {
    separation::Color::new(
        (color.tint.get() * 255.0).round() as u8,
        SeparationSpace::new(
            color.colorant.name.to_krilla(),
            convert_process_solid(conversion, color.colorant.fallback).0,
        ),
    )
}

fn convert_pattern(
    gc: &mut GlobalContext,
    state: &State,
    surface: &mut Surface,
    pattern: &Tiling,
    on_text: bool,
) -> SourceResult<(krilla::paint::Paint, u8)> {
    let transform = correct_transform(state, pattern.unwrap_relative(on_text))
        .pre_concat(pattern.transform());

    let mut stream_builder = surface.stream_builder();
    let mut surface = stream_builder.surface();
    tags::tiling(gc, &mut surface, pattern.size(), |gc, surface| {
        let mut fc = FrameContext::new(None, pattern.frame().size());
        handle_frame(
            gc,
            &mut fc,
            surface,
            pattern.frame(),
            Sides::splat(Abs::zero()),
            None,
        )
    })?;
    surface.finish();
    let stream = stream_builder.finish();
    let pattern = Pattern {
        stream,
        transform: transform.to_krilla(),
        width: (pattern.size().x + pattern.spacing().x).to_pt_f32(),
        height: (pattern.size().y + pattern.spacing().y).to_pt_f32(),
    };

    Ok((pattern.into(), 255))
}

fn convert_gradient(
    conversion: Option<&CmykConversion>,
    state: &State,
    gradient: &Gradient,
    on_text: bool,
    size: Size,
    offset: Point,
) -> (krilla::paint::Paint, u8) {
    let (size, offset) = match gradient.unwrap_relative(on_text) {
        RelativeTo::Self_ => (size, offset),
        RelativeTo::Parent => (state.container_size(), Point::zero()),
    };

    let angle = gradient.angle().unwrap_or_else(Angle::zero);
    let base_transform = correct_transform(state, gradient.unwrap_relative(on_text));
    // krilla writes conic gradients as PostScript functions with exactly
    // three outputs, which breaks for CMYK stops. Such gradients thus stay in
    // their original colors.
    let conversion = conversion.filter(|_| !matches!(gradient, Gradient::Conic(_)));
    let stops = convert_gradient_stops(conversion, gradient);
    match &gradient {
        Gradient::Linear(_) => {
            let angle = Gradient::correct_aspect_ratio(angle, size.aspect_ratio());
            let (sin, cos) = (angle.sin(), angle.cos());

            // Scale to edges of unit square.
            let factor = cos.abs() + sin.abs();

            let (x1, y1) = match angle.quadrant() {
                Quadrant::First => (0.0, 0.0),
                Quadrant::Second => (1.0, 0.0),
                Quadrant::Third => (1.0, 1.0),
                Quadrant::Fourth => (0.0, 1.0),
            };
            let x2 = x1 + (cos * factor) as f32;
            let y2 = y1 + (sin * factor) as f32;

            let linear = LinearGradient {
                x1,
                y1,
                x2,
                y2,
                // x and y coordinates are normalized, so need to scale by the size.
                transform: base_transform
                    .pre_concat(Transform::translate(offset.x, offset.y))
                    .pre_concat(Transform::scale(
                        Ratio::new(size.x.to_pt()),
                        Ratio::new(size.y.to_pt()),
                    ))
                    .to_krilla(),
                spread_method: SpreadMethod::Pad,
                stops,
                anti_alias: gradient.anti_alias(),
            };

            (linear.into(), 255)
        }
        Gradient::Radial(radial) => {
            let radial = RadialGradient {
                fx: radial.focal_center.x.get_f32(),
                fy: radial.focal_center.y.get_f32(),
                fr: radial.focal_radius.get_f32(),
                cx: radial.center.x.get_f32(),
                cy: radial.center.y.get_f32(),
                cr: radial.radius.get_f32(),
                transform: base_transform
                    .pre_concat(Transform::translate(offset.x, offset.y))
                    .pre_concat(Transform::scale(
                        Ratio::new(size.x.to_pt()),
                        Ratio::new(size.y.to_pt()),
                    ))
                    .to_krilla(),
                spread_method: SpreadMethod::Pad,
                stops,
                anti_alias: gradient.anti_alias(),
            };

            (radial.into(), 255)
        }
        Gradient::Conic(conic) => {
            // Correct the gradient's angle.
            let cx = conic.center.x.of(size.x);
            let cy = conic.center.y.of(size.y);
            let actual_transform = base_transform
                // Adjust for the angle.
                .pre_concat(Transform::rotate_at(angle + Angle::rad(PI), cx, cy))
                .pre_concat(Transform::translate(offset.x, offset.y));

            let sweep = SweepGradient {
                cx: cx.to_pt_f32(),
                cy: cy.to_pt_f32(),
                start_angle: 0.0,
                end_angle: 360.0,
                transform: actual_transform.to_krilla(),
                spread_method: SpreadMethod::Pad,
                stops,
                anti_alias: gradient.anti_alias(),
            };

            (sweep.into(), 255)
        }
    }
}

fn convert_gradient_stops(
    conversion: Option<&CmykConversion>,
    gradient: &Gradient,
) -> Vec<Stop> {
    let mut stops = vec![];

    let mut add_single = |color: &Color, offset: Ratio| {
        let (color, opacity) = convert_solid(conversion, color);

        let opacity = NormalizedF32::new((opacity as f32) / 255.0).unwrap();
        let offset = NormalizedF32::new(offset.get_f32()).unwrap();
        let stop = Stop { offset, color, opacity };
        stops.push(stop);
    };

    // Convert stops.
    match &gradient {
        Gradient::Linear(_) | Gradient::Radial(_) => {
            if let Some(s) = gradient.stops().first() {
                add_single(&s.color, s.offset.unwrap());
            }

            // Create the individual gradient functions for each pair of stops.
            for window in gradient.stops().windows(2) {
                let (first, second) = (&window[0], &window[1]);

                add_single(&first.color, first.offset.unwrap());

                // If we have a hue index or are using Oklab, we will create several
                // stops in-between to make the gradient smoother without interpolation
                // issues with native color spaces.
                if second.offset.unwrap() > first.offset.unwrap()
                    && (gradient.space().hue_index().is_some()
                        || gradient.space()
                            == ColorSpace::Process(ProcessColorSpace::Oklab)
                        || gradient.space()
                            == ColorSpace::Process(ProcessColorSpace::Oklab))
                {
                    gradient
                        .generate_intermediate_stops_for_rgb_interpolation(first, second)
                        .for_each(|(color, at)| add_single(&color, at));
                }
            }

            if let Some(last) = gradient.stops().last() {
                add_single(&last.color, last.offset.unwrap());
            }
        }
        Gradient::Conic(conic) => {
            if let Some((c, t)) = conic.stops.first() {
                add_single(c, *t);
            }

            for window in conic.stops.windows(2) {
                let ((c0, t0), (c1, t1)) = (&window[0], &window[1]);

                // Precision:
                // - On an even color, insert a stop every 90deg.
                // - For a hue-based color space, insert 200 stops minimum.
                // - On any other, insert 20 stops minimum.
                let max_dt = if c0 == c1 {
                    0.25
                } else if conic.space.hue_index().is_some() {
                    0.005
                } else {
                    0.05
                };

                let mut t_x = t0.get();
                let dt = (t1.get() - t0.get()).min(max_dt);

                // Special casing for sharp gradients.
                if t0 == t1 {
                    add_single(c1, *t1);
                    continue;
                }

                while t_x < t1.get() {
                    let t_next = (t_x + dt).min(t1.get());

                    // The current progress in the current window.
                    let t = |t| (t - t0.get()) / (t1.get() - t0.get());

                    let c_next = Color::mix_iter(
                        [
                            WeightedColor::new(c0.clone(), 1.0 - t(t_next)),
                            WeightedColor::new(c1.clone(), t(t_next)),
                        ],
                        Smart::Custom(conic.space.clone()),
                    )
                    .unwrap();

                    add_single(&c_next, Ratio::new(t_next));
                    t_x = t_next;
                }

                add_single(c1, *t1);
            }
        }
    }

    stops
}

fn convert_dash(dash: &DashPattern<Abs, Abs>) -> StrokeDash {
    StrokeDash {
        array: dash.array.iter().map(|e| e.to_pt_f32()).collect(),
        offset: dash.phase.to_pt_f32(),
    }
}

fn correct_transform(state: &State, relative: RelativeTo) -> Transform {
    // In krilla, if we have a shape with a transform and a complex paint,
    // then the paint will inherit the transform of the shape.
    match relative {
        // Because of the above, we don't need to apply an additional transform here.
        RelativeTo::Self_ => Transform::identity(),
        // Because of the above, we need to first reverse the transform that will be
        // applied from the shape, and then re-apply the transform that is used for
        // the next parent container.
        RelativeTo::Parent => state
            .transform()
            .invert()
            .unwrap()
            .pre_concat(state.container_transform()),
    }
}
