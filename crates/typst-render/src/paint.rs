use std::sync::Arc;

use tiny_skia as sk;
use typst_library::layout::{Abs, Axes};
use typst_library::visualize::{
    Gradient, Paint, ProcessColor, RelativeTo, ShapeOrText, StrokeOrFill, Tiling,
};
use typst_utils::Numeric;

use crate::{State, to_sk_transform};

/// Trait for sampling of a paint, used as a generic
/// abstraction over solid colors and gradients.
pub trait PaintSampler: Copy {
    /// Sample the color at the `pos` in the pixmap.
    fn sample(self, pos: (u32, u32)) -> sk::PremultipliedColorU8;
}

impl PaintSampler for sk::PremultipliedColorU8 {
    fn sample(self, _: (u32, u32)) -> sk::PremultipliedColorU8 {
        self
    }
}

/// State used when sampling colors for text.
///
/// It caches the inverse transform to the parent, so that we can
/// reuse it instead of recomputing it for each pixel.
#[derive(Copy, Clone)]
pub struct TextGradientSampler<'a> {
    gradient: &'a Gradient,
    inverse_transform: sk::Transform,
    size: Axes<f32>,
}

impl<'a> TextGradientSampler<'a> {
    pub fn new(gradient: &'a Gradient, state: &State) -> Self {
        let relative = gradient.unwrap_relative(ShapeOrText::Text);
        let (inverse_transform, size) = match relative {
            RelativeTo::Self_ => {
                unreachable!("gradients on text must be parent relative")
            }
            RelativeTo::Parent => {
                (state.container_transform.invert().unwrap(), state.size)
            }
        };

        // Handle zero sized dimensions.
        let size = size.map(|val| if val.is_zero() { 1.0 } else { val.to_pt_f32() });

        Self { gradient, inverse_transform, size }
    }
}

impl PaintSampler for TextGradientSampler<'_> {
    /// Samples a single point in a glyph.
    fn sample(self, (x, y): (u32, u32)) -> sk::PremultipliedColorU8 {
        // Compute the point in the gradient's coordinate space.
        // Offset by 0.5, so our discrete positions are symmetrically
        // distributed along the continuous sampling interval.
        let mut point = sk::Point::from_xy(x as f32 + 0.5, y as f32 + 0.5);
        self.inverse_transform.map_point(&mut point);

        // Sample the gradient
        to_sk_color_u8(
            self.gradient
                .sample_at((point.x, point.y), (self.size.x, self.size.y))
                .to_process(),
        )
        .premultiply()
    }
}

/// State used when sampling tilings for text.
///
/// It caches the inverse transform to the parent, so that we can
/// reuse it instead of recomputing it for each pixel.
#[derive(Copy, Clone)]
pub struct TextTilingSampler<'a> {
    pixmap: &'a sk::Pixmap,
    inverse_transform: sk::Transform,
    size: Axes<f32>,
    pixel_per_pt: f32,
}

impl<'a> TextTilingSampler<'a> {
    pub fn new(tiling: &'a Tiling, pixmap: &'a sk::Pixmap, state: &State) -> Self {
        let relative = tiling.unwrap_relative(ShapeOrText::Text);
        let base_transform = match relative {
            RelativeTo::Self_ => sk::Transform::identity(),
            RelativeTo::Parent => state.container_transform.invert().unwrap(),
        };

        let inverse_transform = base_transform.post_concat(to_sk_transform(
            &tiling.transform().invert().unwrap_or_default(),
        ));

        let size = (tiling.size() + tiling.spacing()) * state.pixel_per_pt as f64;
        let size = size.map(|val| if val.is_zero() { 1.0 } else { val.to_pt_f32() });

        Self {
            pixmap,
            inverse_transform,
            size,
            pixel_per_pt: state.pixel_per_pt,
        }
    }
}

impl PaintSampler for TextTilingSampler<'_> {
    /// Samples a single point in a glyph.
    fn sample(self, (x, y): (u32, u32)) -> sk::PremultipliedColorU8 {
        // Compute the point in the tilings's coordinate space.
        let mut point = sk::Point::from_xy(x as f32 + 0.5, y as f32 + 0.5);
        self.inverse_transform.map_point(&mut point);

        let x = (point.x * self.pixel_per_pt).rem_euclid(self.size.x).floor() as u32;
        let y = (point.y * self.pixel_per_pt).rem_euclid(self.size.y).floor() as u32;

        // Sample the tilings
        self.pixmap.pixel(x, y).unwrap()
    }
}

/// Transforms a [`Paint`] into a [`sk::Paint`].
/// Applying the necessary transform, if the paint is a gradient.
pub fn to_sk_paint<'a>(
    paint: &Paint,
    state: State,
    pixmap: &'a mut Option<Arc<sk::Pixmap>>,
    shape_or_text: ShapeOrText,
    stroke_or_fill: StrokeOrFill,
) -> sk::Paint<'a> {
    /// Actual sampling of the gradient, cached for performance.
    #[comemo::memoize]
    fn cached(gradient: &Gradient, width: u32, height: u32) -> Arc<sk::Pixmap> {
        let width = width.max(1);
        let height = height.max(1);
        let mut pixmap = sk::Pixmap::new(width, height).unwrap();
        for y in 0..height {
            for x in 0..width {
                // Offset by 0.5, so our discrete positions are symmetrically
                // distributed along the continuous sampling interval.
                let color = gradient.sample_at(
                    (x as f32 + 0.5, y as f32 + 0.5),
                    (width as f32, height as f32),
                );

                pixmap.pixels_mut()[(y * width + x) as usize] =
                    to_sk_color(color.to_process()).premultiply().to_color_u8();
            }
        }

        Arc::new(pixmap)
    }

    let mut sk_paint: sk::Paint<'_> = sk::Paint::default();
    match paint {
        Paint::Solid(color) => {
            sk_paint.set_color(to_sk_color(color.to_process()));
            sk_paint.anti_alias = true;
        }
        Paint::Gradient(gradient) => {
            let relative = gradient.unwrap_relative(shape_or_text);
            let (base_transform, size) = match relative {
                RelativeTo::Self_ => {
                    let (offset, size) = match shape_or_text {
                        ShapeOrText::Shape(shape) => {
                            shape.gradient_bounds(stroke_or_fill)
                        }
                        ShapeOrText::Text => {
                            unreachable!("gradients on text must be parent relative")
                        }
                    };
                    (to_sk_transform(&offset.to_transform()), size)
                }
                RelativeTo::Parent => (parent_transform(&state), state.size),
            };

            // Handle zero sized dimensions.
            let size = size.map(|val| if val.is_zero() { Abs::pt(1.0) } else { val });

            let width = (size.x.to_pt_f32().abs() * state.pixel_per_pt).ceil() as u32;
            let height = (size.y.to_pt_f32().abs() * state.pixel_per_pt).ceil() as u32;

            *pixmap = Some(cached(
                gradient,
                width.max(state.pixel_per_pt.ceil() as u32),
                height.max(state.pixel_per_pt.ceil() as u32),
            ));

            // We can use FilterQuality::Nearest here because we're
            // rendering to a pixmap that is already at native resolution.
            sk_paint.shader = sk::Pattern::new(
                pixmap.as_ref().unwrap().as_ref().as_ref(),
                sk::SpreadMode::Pad,
                sk::FilterQuality::Nearest,
                1.0,
                base_transform.pre_scale(
                    size.x.signum() as f32 / state.pixel_per_pt,
                    size.y.signum() as f32 / state.pixel_per_pt,
                ),
            );

            sk_paint.anti_alias = gradient.anti_alias();
        }
        Paint::Tiling(tiling) => {
            let relative = tiling.unwrap_relative(shape_or_text);
            let transform = match relative {
                RelativeTo::Self_ => sk::Transform::identity(),
                RelativeTo::Parent => parent_transform(&state),
            };

            let transform = transform
                .pre_concat(to_sk_transform(&tiling.transform()))
                .pre_scale(1.0 / state.pixel_per_pt, 1.0 / state.pixel_per_pt);

            let canvas = render_tiling_frame(&state, tiling);
            *pixmap = Some(Arc::new(canvas));

            // Create the shader
            sk_paint.shader = sk::Pattern::new(
                pixmap.as_ref().unwrap().as_ref().as_ref(),
                sk::SpreadMode::Repeat,
                sk::FilterQuality::Nearest,
                1.0,
                transform,
            );
        }
    }

    sk_paint
}

pub fn to_sk_color(color: ProcessColor) -> sk::Color {
    let (r, g, b, a) = color.to_rgb().into_components();
    sk::Color::from_rgba(r, g, b, a)
        .expect("components must always be in the range [0..=1]")
}

pub fn to_sk_color_u8(color: ProcessColor) -> sk::ColorU8 {
    let (r, g, b, a) = color.to_rgb().into_format::<u8, u8>().into_components();
    sk::ColorU8::from_rgba(r, g, b, a)
}

pub fn render_tiling_frame(state: &State, tilings: &Tiling) -> sk::Pixmap {
    let size = tilings.size() + tilings.spacing();
    let mut canvas = sk::Pixmap::new(
        (size.x.to_pt_f32() * state.pixel_per_pt).round() as u32,
        (size.y.to_pt_f32() * state.pixel_per_pt).round() as u32,
    )
    .unwrap();

    // Render the tilings into a new canvas.
    let ts = sk::Transform::from_scale(state.pixel_per_pt, state.pixel_per_pt);
    let temp_state = State::new(tilings.size(), ts, state.pixel_per_pt);
    crate::render_frame(&mut canvas, temp_state, tilings.frame());
    canvas
}

fn parent_transform(state: &State) -> sk::Transform {
    let reset = state.transform.invert().unwrap();
    reset.pre_concat(state.container_transform)
}
