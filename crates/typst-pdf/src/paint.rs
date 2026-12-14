//! Convert paint types from Typst to krilla.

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
use typst_library::layout::{Abs, Angle, Quadrant, Ratio, Sides, Transform};
use typst_library::visualize::{
    Color, ColorSpace, DashPattern, FillRule, FixedStroke, Gradient, Paint, ProcessColor,
    ProcessColorSpace, RelativeTo, ShapeOrText, SpotColor, StrokeOrFill, Tiling,
    WeightedColor,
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
    shape_or_text: ShapeOrText,
) -> SourceResult<Fill> {
    let (paint, opacity) =
        convert_paint(gc, state, surface, paint_, shape_or_text, StrokeOrFill::Fill)?;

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
    shape_or_text: ShapeOrText,
) -> SourceResult<Stroke> {
    let (paint, opacity) = convert_paint(
        gc,
        state,
        surface,
        &stroke.paint,
        shape_or_text,
        StrokeOrFill::Stroke,
    )?;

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
    shape_or_text: ShapeOrText,
    stroke_or_fill: StrokeOrFill,
) -> SourceResult<(krilla::paint::Paint, u8)> {
    match paint {
        Paint::Solid(c) => {
            let (c, a) = convert_solid(c);
            Ok((c.into(), a))
        }
        Paint::Gradient(g) => {
            Ok(convert_gradient(state, g, shape_or_text, stroke_or_fill))
        }
        Paint::Tiling(p) => convert_tiling(gc, state, surface, p, shape_or_text),
    }
}

pub(crate) fn convert_solid(color: &Color) -> (color::Color, u8) {
    match color {
        Color::Process(color) => {
            let (color, alpha) = convert_process_solid(*color);
            (color.into(), alpha)
        }
        Color::Spot(color) => (convert_spot(color).into(), 255),
    }
}

fn convert_process_solid(color: ProcessColor) -> (color::RegularColor, u8) {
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

fn convert_spot(color: &SpotColor) -> separation::Color {
    separation::Color::new(
        (color.tint.get() * 255.0).round() as u8,
        SeparationSpace::new(
            color.colorant.name.to_krilla(),
            convert_process_solid(color.colorant.fallback).0,
        ),
    )
}

fn convert_tiling(
    gc: &mut GlobalContext,
    state: &State,
    surface: &mut Surface,
    tiling: &Tiling,
    shape_or_text: ShapeOrText,
) -> SourceResult<(krilla::paint::Paint, u8)> {
    let relative = tiling.unwrap_relative(shape_or_text);
    let base_transform = match relative {
        RelativeTo::Self_ => Transform::identity(),
        RelativeTo::Parent => parent_transform(state),
    };
    let transform = base_transform.pre_concat(tiling.transform());

    let mut stream_builder = surface.stream_builder();
    let mut surface = stream_builder.surface();
    tags::tiling(gc, &mut surface, tiling.size(), |gc, surface| {
        let mut fc = FrameContext::new(None, tiling.frame().size());
        handle_frame(
            gc,
            &mut fc,
            surface,
            tiling.frame(),
            Sides::splat(Abs::zero()),
            None,
        )
    })?;
    surface.finish();
    let stream = stream_builder.finish();
    let pattern = Pattern {
        stream,
        transform: transform.to_krilla(),
        width: (tiling.size().x + tiling.spacing().x).to_pt_f32(),
        height: (tiling.size().y + tiling.spacing().y).to_pt_f32(),
    };

    Ok((pattern.into(), 255))
}

fn convert_gradient(
    state: &State,
    gradient: &Gradient,
    shape_or_text: ShapeOrText,
    stroke_or_fill: StrokeOrFill,
) -> (krilla::paint::Paint, u8) {
    let relative = gradient.unwrap_relative(shape_or_text);
    let (base_transform, size) = match relative {
        RelativeTo::Self_ => {
            let (offset, size) = match shape_or_text {
                ShapeOrText::Shape(shape) => shape.gradient_bounds(stroke_or_fill),
                ShapeOrText::Text => {
                    unreachable!("gradients on text must be parent relative")
                }
            };
            (offset.to_transform(), size)
        }
        RelativeTo::Parent => (parent_transform(state), state.container_size()),
    };

    // Handle zero sized dimensions.
    let size = size.map(|val| if val.is_zero() { Abs::pt(1.0) } else { val });

    // Linear and radial gradient coordinates are normalized, so stretch them to
    // the size of the bounding box.
    let scale = Transform::scale(Ratio::new(size.x.to_pt()), Ratio::new(size.y.to_pt()));

    let angle = gradient.angle().unwrap_or_else(Angle::zero);
    let stops = convert_gradient_stops(gradient);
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
                transform: base_transform.pre_concat(scale).to_krilla(),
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
                transform: base_transform.pre_concat(scale).to_krilla(),
                spread_method: SpreadMethod::Pad,
                stops,
                anti_alias: gradient.anti_alias(),
            };

            (radial.into(), 255)
        }
        Gradient::Conic(conic) => {
            let cx = conic.center.x.of(size.x);
            let cy = conic.center.y.of(size.y);
            let actual_transform = base_transform
                .pre_concat(Transform::translate(cx, cy))
                // Mirror the gradient, if the size of the container is
                // negative, but don't scale it to the container bounds, so it
                // stays in screen space.
                .pre_concat(Transform::scale(
                    Ratio::new(-size.x.signum()),
                    Ratio::new(-size.y.signum()),
                ))
                // Rotate the gradient in the screen space, so the angle of the
                // gradient doesn't need to be corrected *and* the angle of the
                // stops matches the aspect ratio the gradient is rendered at.
                .pre_concat(Transform::rotate(angle))
                .pre_concat(Transform::translate(-cx, -cy));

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

fn convert_gradient_stops(gradient: &Gradient) -> Vec<Stop> {
    let mut stops = vec![];

    let mut add_single = |color: &Color, offset: Ratio| {
        let (color, opacity) = convert_solid(color);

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

/// In krilla, if we have a shape with a transform and a complex paint,
/// then the paint will inherit the transform of the shape. So we need to first
/// reverse the transform that will be applied from the shape, and then re-apply
/// the transform that is used for the next parent container.
fn parent_transform(state: &State) -> Transform {
    let reset = state.transform().invert().unwrap();
    reset.pre_concat(state.container_transform())
}
