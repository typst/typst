use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::fmt::{self, Debug, Formatter};
use std::hash::Hash;
use std::sync::Arc;

use ecow::{EcoString, EcoVec};
use kurbo::Vec2;
use typst_syntax::{Span, Spanned};

use crate::diag::{At, SourceResult, bail, warning};
use crate::engine::Engine;
use crate::foundations::{
    Args, Array, Cast, Func, IntoValue, Repr, Smart, array, cast, func, scope, ty,
};
use crate::layout::{Angle, Axes, Dir, Ratio};
use crate::visualize::{
    Color, ColorSpace, ProcessColorSpace, ShapeOrText, WeightedColor, resolve_color_space,
};

/// A color gradient.
///
/// Typst supports linear gradients through the
/// @gradient.linear[`gradient.linear` function], radial gradients through the
/// @gradient.radial[`gradient.radial` function], and conic gradients through
/// the @gradient.conic[`gradient.conic` function].
///
/// A gradient can be used for the following purposes:
/// - As a fill to paint the interior of a shape:
///   `{rect(fill: gradient.linear(..))}`
/// - As a stroke to paint the outline of a shape:
///   `{rect(stroke: 1pt + gradient.linear(..))}`
/// - As the fill of text: `{set text(fill: gradient.linear(..))}`
/// - As a color map you can @gradient.sample[sample] from:
///   `{gradient.linear(..).sample(50%)}`
///
/// = Examples <examples>
/// ```example
/// >>> #set square(size: 50pt)
/// #stack(
///   dir: ltr,
///   spacing: 1fr,
///   square(fill: gradient.linear(..color.map.rainbow)),
///   square(fill: gradient.radial(..color.map.rainbow)),
///   square(fill: gradient.conic(..color.map.rainbow)),
/// )
/// ```
///
/// Gradients are also supported on text, but only when setting the
/// @gradient.relative[relativeness] to either `{auto}` (the default value) or
/// `{"parent"}`. To create word-by-word or glyph-by-glyph gradients, you can
/// wrap the words or characters of your text in @box[boxes] manually or through
/// a @reference:styling:show-rules[show rule].
///
/// ```example
/// >>> #set page(width: auto, height: auto, margin: 12pt)
/// >>> #set text(size: 12pt)
/// #set text(fill: gradient.linear(red, blue))
/// #let rainbow(content) = {
///   set text(fill: gradient.linear(..color.map.rainbow))
///   box(content)
/// }
///
/// This is a gradient on text, but with a #rainbow[twist]!
/// ```
///
/// = Stops <stops>
/// A gradient is composed of a series of stops. Each of these stops has a color
/// and an offset. The offset is a @ratio[ratio] between `{0%}` and `{100%}` or
/// an angle between `{0deg}` and `{360deg}`. The offset is a relative position
/// that determines how far along the gradient the stop is located. The stop's
/// color defines the color the gradient should have at that position.
///
/// Each stop is passed as a positional argument and can take one of two forms:
/// - Just a color, like `{red}`, to let Typst place the stop automatically.
/// - An array of a color and its offset, like `{(red, 30%)}`, to place the stop
///   yourself.
///
/// You can choose to omit the offsets when defining a gradient. In this case,
/// Typst will space all stops evenly. Otherwise, offsets must be provided for
/// _every_ stop. They must not decrease from one stop to the next, the first
/// must be `{0%}`, and the last must be `{100%}`.
///
/// ```example
/// #rect(
///   width: 100%,
///   fill: gradient.linear(
///     (green, 0%),
///     (red, 30%),
///     (blue, 100%),
///   ),
/// )
/// ```
///
/// Giving two stops the same offset creates a hard edge instead of a smooth
/// transition:
///
/// ```example
/// #rect(
///   width: 100%,
///   fill: gradient.linear(
///     (orange, 0%),
///     (orange, 50%),
///     (blue, 50%),
///     (blue, 100%),
///   ),
/// )
/// ```
///
/// Typst provides the @gradient.sharp[`sharp`] method on gradients to
/// automatically turn a smooth gradient into one with hard edges. The
/// example above can equivalently be written as:
///
/// ```example
/// #rect(
///   width: 100%,
///   fill: gradient.linear(orange, blue)
///     .sharp(2),
/// )
/// ```
///
/// Typst predefines color maps that you can use as stops in @color.map.
///
/// = Relativeness <relativeness>
/// The location of the `{0%}` and `{100%}` stops depends on the dimensions of a
/// container. This container can either be the shape that it is being painted
/// on, or the closest surrounding container. This is controlled by the
/// `relative` argument of a gradient constructor. By default, gradients are
/// relative to the shape they are being painted on, unless the gradient is
/// applied on text, in which case they are relative to the closest ancestor
/// container.
///
/// Typst determines the ancestor container as follows:
/// - For shapes that are placed at the root/top level of the document, the
///   closest ancestor is the page itself.
/// - For other shapes, the ancestor is the innermost @block or @box that
///   contains the shape.
///
/// = Color spaces and interpolation <color-spaces-and-interpolation>
/// Gradients can be interpolated in any color space. By default, gradients are
/// interpolated in the @color.oklab[Oklab] color space, which is a
/// #link("https://programmingdesignsystems.com/color/perceptually-uniform-color-spaces/index.html")[perceptually uniform]
/// color space. This means that the gradient will be perceived as having a
/// smooth progression of colors. This is particularly useful for data
/// visualization.
///
/// However, you can choose to interpolate the gradient in any supported color
/// space you want, but beware that some color spaces are not suitable for
/// perceptually interpolating between colors. Consult the table below when
/// choosing an interpolation space.
///
/// #docs-table(
///   table.header[Color space][Perceptually uniform?],
///
///   [@color.oklab[Oklab]],
///   [_Yes_],
///
///   [@color.oklch[Oklch]],
///   [_Yes_],
///
///   [@color.rgb[sRGB]],
///   [_No_],
///
///   [@color.linear-rgb[linear-RGB]],
///   [_Yes_],
///
///   [@color.cmyk[CMYK]],
///   [_No_],
///
///   [@color.luma[Grayscale]],
///   [_Yes_],
///
///   [@color.hsl[HSL]],
///   [_No_],
///
///   [@color.hsv[HSV]],
///   [_No_],
/// )
///
/// ```preview
/// >>> #set text(fill: white, font: "IBM Plex Sans", 8pt)
/// >>> #set block(spacing: 0pt)
/// #let spaces = (
///   ("Oklab", color.oklab),
///   ("Oklch", color.oklch),
///   ("sRGB", color.rgb),
///   ("linear-RGB", color.linear-rgb),
///   ("CMYK", color.cmyk),
///   ("Grayscale", color.luma),
///   ("HSL", color.hsl),
///   ("HSV", color.hsv),
/// )
///
/// #for (name, space) in spaces {
///   block(
///     width: 100%,
///     inset: 4pt,
///     fill: gradient.linear(
///       red,
///       blue,
///       space: space,
///     ),
///     strong(upper(name)),
///   )
/// }
/// ```
///
/// = Direction <direction>
/// Some gradients are sensitive to direction. For example, a linear gradient
/// has an angle that determines its direction. Typst uses a clockwise angle,
/// with 0° being from left to right, 90° from top to bottom, 180° from right to
/// left, and 270° from bottom to top.
///
/// ```example
/// >>> #set square(size: 50pt)
/// #stack(
///   dir: ltr,
///   spacing: 1fr,
///   square(fill: gradient.linear(red, blue, angle: 0deg)),
///   square(fill: gradient.linear(red, blue, angle: 90deg)),
///   square(fill: gradient.linear(red, blue, angle: 180deg)),
///   square(fill: gradient.linear(red, blue, angle: 270deg)),
/// )
/// ```
///
/// = Note on file sizes <note-on-file-sizes>
/// Gradients can be quite large, especially if they have many stops. This is
/// because gradients are stored as a list of colors and offsets, which can take
/// up a lot of space. In SVG export, gradients are stored as a list of
/// @color.rgb colors replicating the original color space with an optimized
/// number of extra stops in between. In PDF export, the same applies to
/// gradients in the @color.oklab, @color.oklch, @color.hsv, @color.hsl, and
/// @color.linear-rgb color spaces. This avoids needing to encode these color
/// spaces in your PDF file, but it does add extra stops to your gradient, which
/// can increase the file size.
#[ty(scope, cast, since = "0.9.0")]
#[derive(Clone, Eq, PartialEq, Hash)]
pub enum Gradient {
    Linear(Arc<LinearGradient>),
    Radial(Arc<RadialGradient>),
    Conic(Arc<ConicGradient>),
}

#[scope]
#[expect(clippy::too_many_arguments)]
impl Gradient {
    /// Creates a new linear gradient, in which colors transition along a
    /// straight line.
    ///
    /// ```example
    /// #rect(
    ///   width: 100%,
    ///   height: 20pt,
    ///   fill: gradient.linear(
    ///     ..color.map.viridis,
    ///   ),
    /// )
    /// ```
    #[func(title = "Linear Gradient", since = "0.9.0")]
    pub fn linear(
        engine: &mut Engine,
        args: &mut Args,
        span: Span,
        /// The color @gradient:stops[stops] of the gradient.
        ///
        /// Each stop is given as a separate positional argument. It can either
        /// be a color, like `{red}`, or an array of a color and its offset,
        /// like `{(red, 30%)}`. If offsets are given, they must be provided for
        /// all stops, not decrease from one stop to the next, start at `{0%}`,
        /// and end at `{100%}`.
        ///
        /// When using a predefined color map from the `color.map` module, the
        /// @arguments:spreading[spreading operator] `..` is used to pass each
        /// stop as a separate argument.
        #[variadic]
        stops: Vec<Spanned<GradientStop>>,
        /// The color space in which to interpolate the gradient.
        ///
        /// Defaults to a perceptually uniform color space called
        /// @color.oklab[Oklab].
        #[named]
        #[default(Spanned::detached(Smart::Auto))]
        space: Spanned<Smart<ColorSpace>>,
        /// The @gradient:relativeness[relative placement] of the gradient.
        ///
        /// The parent of an element is the innermost @box or @block that
        /// contains the element, or, if there is none, the page itself.
        #[named]
        #[default(Smart::Auto)]
        relative: Smart<RelativeTo>,
        /// The direction of the gradient.
        ///
        /// If specified as an angle, it is measured clockwise, with `{0deg}`
        /// corresponding to @direction.ltr[`ltr`].
        #[named]
        #[default(AngleOrDirection(Angle::zero()))]
        angle: AngleOrDirection,
    ) -> SourceResult<Gradient> {
        let angle = if let Some(dir) = args.named::<Spanned<Dir>>("dir")? {
            engine.sink.warn(warning!(
                dir.span,
                "the `dir` parameter is deprecated";
                hint: "use the `angle` parameter instead, which also accepts a direction";
            ));
            dir.v.into()
        } else {
            angle
        };

        if stops.len() < 2 {
            bail!(
                span, "a gradient must have at least two stops";
                hint: "try filling the shape with a single color instead";
            );
        }

        let (stops, space) = process_stops(&stops, space)?;

        Ok(Self::Linear(Arc::new(LinearGradient {
            stops,
            angle: angle.0,
            space,
            relative,
            anti_alias: true,
        })))
    }

    /// Creates a new radial gradient, in which colors radiate away from an
    /// origin.
    ///
    /// The gradient is defined by two circles: the focal circle and the end
    /// circle. The focal circle is a circle with center `focal-center` and
    /// radius `focal-radius`, that defines the points at which the gradient
    /// starts and has the color of the first stop. The end circle is a circle
    /// with center `center` and radius `radius`, that defines the points at
    /// which the gradient ends and has the color of the last stop. The gradient
    /// is then interpolated between these two circles.
    ///
    /// Using these four values, also called the focal point for the starting
    /// circle and the center and radius for the end circle, we can define a
    /// gradient with more interesting properties than a basic radial gradient.
    ///
    /// ```example
    /// >>> #set circle(radius: 30pt)
    /// #stack(
    ///   dir: ltr,
    ///   spacing: 1fr,
    ///   circle(fill: gradient.radial(
    ///     ..color.map.viridis,
    ///   )),
    ///   circle(fill: gradient.radial(
    ///     ..color.map.viridis,
    ///     focal-center: (10%, 40%),
    ///     focal-radius: 5%,
    ///   )),
    /// )
    /// ```
    #[func(title = "Radial Gradient", since = "0.9.0")]
    fn radial(
        span: Span,
        /// The color @gradient:stops[stops] of the gradient.
        ///
        /// Also see the @gradient.linear.stops[linear gradient's documentation]
        /// for more details.
        #[variadic]
        stops: Vec<Spanned<GradientStop>>,
        /// The color space in which to interpolate the gradient.
        ///
        /// Defaults to a perceptually uniform color space called
        /// @color.oklab[Oklab].
        #[named]
        #[default(Spanned::detached(Smart::Auto))]
        space: Spanned<Smart<ColorSpace>>,
        /// The @gradient:relativeness[relative placement] of the gradient.
        ///
        /// The parent of an element is the innermost @box or @block that
        /// contains the element, or, if there is none, the page itself.
        #[named]
        #[default(Smart::Auto)]
        relative: Smart<RelativeTo>,
        /// The center of the end circle of the gradient.
        ///
        /// A value of `{(50%, 50%)}` means that the end circle is centered
        /// inside of its container.
        #[named]
        #[default(Axes::splat(Ratio::new(0.5)))]
        center: Axes<Ratio>,
        /// The radius of the end circle of the gradient.
        ///
        /// By default, it is set to `{50%}`. The ending radius must be bigger
        /// than the focal radius.
        #[named]
        #[default(Spanned::detached(Ratio::new(0.5)))]
        radius: Spanned<Ratio>,
        /// The center of the focal circle of the gradient.
        ///
        /// The focal center must be inside of the end circle.
        ///
        /// A value of `{(50%, 50%)}` means that the focal circle is centered
        /// inside of its container.
        ///
        /// By default it is set to the same as the center of the last circle.
        #[named]
        #[default(Smart::Auto)]
        focal_center: Smart<Axes<Ratio>>,
        /// The radius of the focal circle of the gradient.
        ///
        /// The focal center must be inside of the end circle.
        ///
        /// By default, it is set to `{0%}`. The focal radius must be smaller
        /// than the ending radius.
        #[named]
        #[default(Spanned::detached(Ratio::new(0.0)))]
        focal_radius: Spanned<Ratio>,
    ) -> SourceResult<Gradient> {
        if stops.len() < 2 {
            bail!(
                span, "a gradient must have at least two stops";
                hint: "try filling the shape with a single color instead";
            );
        }

        if focal_radius.v > radius.v {
            bail!(
                focal_radius.span,
                "the focal radius must be smaller than the end radius";
                hint: "try using a focal radius of `0%` instead";
            );
        }

        let focal_center = focal_center.unwrap_or(center);
        let dist_center = Vec2::new(
            (focal_center.x - center.x).get(),
            (focal_center.y - center.y).get(),
        );
        if dist_center.hypot() >= (radius.v - focal_radius.v).get() {
            bail!(
                span,
                "the focal circle must be inside of the end circle";
                hint: "try using a focal center of `auto` instead";
            );
        }

        let (stops, space) = process_stops(&stops, space)?;

        Ok(Gradient::Radial(Arc::new(RadialGradient {
            stops,
            center,
            radius: radius.v,
            focal_center,
            focal_radius: focal_radius.v,
            space,
            relative,
            anti_alias: true,
        })))
    }

    /// Creates a new conic gradient, in which colors change radially around a
    /// center point.
    ///
    /// You can control the center point of the gradient by using the `center`
    /// argument. By default, the center point is the center of the shape.
    ///
    /// ```example
    /// >>> #set circle(radius: 30pt)
    /// #stack(
    ///   dir: ltr,
    ///   spacing: 1fr,
    ///   circle(fill: gradient.conic(
    ///     ..color.map.viridis,
    ///   )),
    ///   circle(fill: gradient.conic(
    ///     ..color.map.viridis,
    ///     center: (20%, 30%),
    ///   )),
    /// )
    /// ```
    #[func(title = "Conic Gradient", since = "0.9.0")]
    pub fn conic(
        span: Span,
        /// The color @gradient:stops[stops] of the gradient.
        ///
        /// Also see the @gradient.linear.stops[linear gradient's documentation]
        /// for more details.
        #[variadic]
        stops: Vec<Spanned<GradientStop>>,
        /// The angle of the gradient.
        #[named]
        #[default(Angle::zero())]
        angle: Angle,
        /// The color space in which to interpolate the gradient.
        ///
        /// Defaults to a perceptually uniform color space called
        /// @color.oklab[Oklab].
        #[named]
        #[default(Spanned::detached(Smart::Auto))]
        space: Spanned<Smart<ColorSpace>>,
        /// The @gradient:relativeness[relative placement] of the gradient.
        ///
        /// The parent of an element is the innermost @box or @block that
        /// contains the element, or, if there is none, the page itself.
        #[named]
        #[default(Smart::Auto)]
        relative: Smart<RelativeTo>,
        /// The center of the circle of the gradient.
        ///
        /// A value of `{(50%, 50%)}` means that the circle is centered inside
        /// of its container.
        #[named]
        #[default(Axes::splat(Ratio::new(0.5)))]
        center: Axes<Ratio>,
    ) -> SourceResult<Gradient> {
        if stops.len() < 2 {
            bail!(
                span, "a gradient must have at least two stops";
                hint: "try filling the shape with a single color instead";
            );
        }

        let (stops, space) = process_stops(&stops, space)?;

        Ok(Gradient::Conic(Arc::new(ConicGradient {
            stops,
            angle,
            center,
            space,
            relative,
            anti_alias: true,
        })))
    }

    /// Creates a sharp version of this gradient.
    ///
    /// Sharp gradients have discrete jumps between colors, instead of a smooth
    /// transition. They are particularly useful for creating color lists for a
    /// preset gradient.
    ///
    /// ```example
    /// #set rect(width: 100%, height: 20pt)
    /// #let grad = gradient.linear(..color.map.rainbow)
    /// #rect(fill: grad)
    /// #rect(fill: grad.sharp(5))
    /// #rect(fill: grad.sharp(5, smoothness: 20%))
    /// ```
    #[func(since = "0.9.0")]
    pub fn sharp(
        &self,
        /// The number of stops in the gradient.
        steps: Spanned<usize>,
        /// How much to smooth the gradient.
        #[named]
        #[default(Spanned::detached(Ratio::zero()))]
        smoothness: Spanned<Ratio>,
    ) -> SourceResult<Gradient> {
        if steps.v < 2 {
            bail!(steps.span, "sharp gradients must have at least two stops");
        }

        if smoothness.v.get() < 0.0 || smoothness.v.get() > 1.0 {
            bail!(smoothness.span, "smoothness must be between 0 and 1");
        }

        let n = steps.v;
        let smoothness = smoothness.v.get();
        let colors = (0..n)
            .flat_map(|i| {
                let c = self
                    .sample(RatioOrAngle::Ratio(Ratio::new(i as f64 / (n - 1) as f64)));

                [c.clone(), c]
            })
            .collect::<Vec<_>>();

        let mut positions = Vec::with_capacity(n * 2);
        let index_to_progress = |i| i as f64 * 1.0 / n as f64;

        let progress = smoothness * 1.0 / (4.0 * n as f64);
        for i in 0..n {
            let mut j = 2 * i;
            positions.push(index_to_progress(i));
            if j > 0 {
                positions[j] += progress;
            }

            j += 1;
            positions.push(index_to_progress(i + 1));
            if j < colors.len() - 1 {
                positions[j] -= progress;
            }
        }

        let mut stops = colors
            .into_iter()
            .zip(positions)
            .map(|(c, p)| (c, Ratio::new(p)))
            .collect::<Vec<_>>();

        stops.dedup();

        Ok(match self {
            Self::Linear(linear) => Self::Linear(Arc::new(LinearGradient {
                stops,
                angle: linear.angle,
                space: linear.space.clone(),
                relative: linear.relative,
                anti_alias: false,
            })),
            Self::Radial(radial) => Self::Radial(Arc::new(RadialGradient {
                stops,
                center: radial.center,
                radius: radial.radius,
                focal_center: radial.focal_center,
                focal_radius: radial.focal_radius,
                space: radial.space.clone(),
                relative: radial.relative,
                anti_alias: false,
            })),
            Self::Conic(conic) => Self::Conic(Arc::new(ConicGradient {
                stops,
                angle: conic.angle,
                center: conic.center,
                space: conic.space.clone(),
                relative: conic.relative,
                anti_alias: false,
            })),
        })
    }

    /// Repeats this gradient a given number of times, optionally mirroring it
    /// at every second repetition.
    ///
    /// ```example
    /// #circle(
    ///   radius: 40pt,
    ///   fill: gradient
    ///     .radial(aqua, white)
    ///     .repeat(4),
    /// )
    /// ```
    #[func(since = "0.9.0")]
    pub fn repeat(
        &self,
        /// The number of times to repeat the gradient.
        repetitions: Spanned<usize>,
        /// Whether to mirror the gradient at every second repetition, i.e., the
        /// first instance (and all odd ones) stays unchanged.
        ///
        /// ```example
        /// #circle(
        ///   radius: 40pt,
        ///   fill: gradient
        ///     .conic(green, black)
        ///     .repeat(2, mirror: true)
        /// )
        /// ```
        #[named]
        #[default(false)]
        mirror: bool,
    ) -> SourceResult<Gradient> {
        if repetitions.v == 0 {
            bail!(repetitions.span, "must repeat at least once");
        }

        let n = repetitions.v;
        let mut stops = std::iter::repeat_n(self.stops_ref(), n)
            .enumerate()
            .flat_map(|(i, stops)| {
                let mut stops = stops
                    .iter()
                    .map(|(color, offset)| {
                        let r = offset.get();
                        if i % 2 == 1 && mirror {
                            (color.clone(), Ratio::new((i as f64 + 1.0 - r) / n as f64))
                        } else {
                            (color.clone(), Ratio::new((i as f64 + r) / n as f64))
                        }
                    })
                    .collect::<Vec<_>>();

                if i % 2 == 1 && mirror {
                    stops.reverse();
                }

                stops
            })
            .collect::<Vec<_>>();

        stops.dedup();

        Ok(match self {
            Self::Linear(linear) => Self::Linear(Arc::new(LinearGradient {
                stops,
                angle: linear.angle,
                space: linear.space.clone(),
                relative: linear.relative,
                anti_alias: linear.anti_alias,
            })),
            Self::Radial(radial) => Self::Radial(Arc::new(RadialGradient {
                stops,
                center: radial.center,
                radius: radial.radius,
                focal_center: radial.focal_center,
                focal_radius: radial.focal_radius,
                space: radial.space.clone(),
                relative: radial.relative,
                anti_alias: radial.anti_alias,
            })),
            Self::Conic(conic) => Self::Conic(Arc::new(ConicGradient {
                stops,
                angle: conic.angle,
                center: conic.center,
                space: conic.space.clone(),
                relative: conic.relative,
                anti_alias: conic.anti_alias,
            })),
        })
    }

    /// Returns the kind of this gradient.
    #[func(since = "0.9.0")]
    pub fn kind(&self) -> Func {
        match self {
            Self::Linear(_) => Self::linear_data().into(),
            Self::Radial(_) => Self::radial_data().into(),
            Self::Conic(_) => Self::conic_data().into(),
        }
    }

    /// Returns the stops of this gradient.
    #[func(since = "0.9.0")]
    pub fn stops(&self) -> Vec<GradientStop> {
        match self {
            Self::Linear(linear) => linear
                .stops
                .iter()
                .map(|(color, offset)| GradientStop {
                    color: color.clone(),
                    offset: Some(*offset),
                })
                .collect(),
            Self::Radial(radial) => radial
                .stops
                .iter()
                .map(|(color, offset)| GradientStop {
                    color: color.clone(),
                    offset: Some(*offset),
                })
                .collect(),
            Self::Conic(conic) => conic
                .stops
                .iter()
                .map(|(color, offset)| GradientStop {
                    color: color.clone(),
                    offset: Some(*offset),
                })
                .collect(),
        }
    }

    /// Returns the mixing space of this gradient.
    #[func(since = "0.9.0")]
    pub fn space(&self) -> ColorSpace {
        match self {
            Self::Linear(linear) => linear.space.clone(),
            Self::Radial(radial) => radial.space.clone(),
            Self::Conic(conic) => conic.space.clone(),
        }
    }

    /// Returns the relative placement of this gradient.
    #[func(since = "0.9.0")]
    pub fn relative(&self) -> Smart<RelativeTo> {
        match self {
            Self::Linear(linear) => linear.relative,
            Self::Radial(radial) => radial.relative,
            Self::Conic(conic) => conic.relative,
        }
    }

    /// Returns the angle of this gradient.
    ///
    /// Returns `{none}` if the gradient is neither linear nor conic.
    #[func(since = "0.9.0")]
    pub fn angle(&self) -> Option<Angle> {
        match self {
            Self::Linear(linear) => Some(linear.angle),
            Self::Radial(_) => None,
            Self::Conic(conic) => Some(conic.angle),
        }
    }

    /// Returns the center of this gradient.
    ///
    /// Returns `{none}` if the gradient is neither radial nor conic.
    #[func(since = "0.13.0")]
    pub fn center(&self) -> Option<Axes<Ratio>> {
        match self {
            Self::Linear(_) => None,
            Self::Radial(radial) => Some(radial.center),
            Self::Conic(conic) => Some(conic.center),
        }
    }

    /// Returns the radius of this gradient.
    ///
    /// Returns `{none}` if the gradient is not radial.
    #[func(since = "0.13.0")]
    pub fn radius(&self) -> Option<Ratio> {
        match self {
            Self::Linear(_) => None,
            Self::Radial(radial) => Some(radial.radius),
            Self::Conic(_) => None,
        }
    }

    /// Returns the focal-center of this gradient.
    ///
    /// Returns `{none}` if the gradient is not radial.
    #[func(since = "0.13.0")]
    pub fn focal_center(&self) -> Option<Axes<Ratio>> {
        match self {
            Self::Linear(_) => None,
            Self::Radial(radial) => Some(radial.focal_center),
            Self::Conic(_) => None,
        }
    }

    /// Returns the focal-radius of this gradient.
    ///
    /// Returns `{none}` if the gradient is not radial.
    #[func(since = "0.13.0")]
    pub fn focal_radius(&self) -> Option<Ratio> {
        match self {
            Self::Linear(_) => None,
            Self::Radial(radial) => Some(radial.focal_radius),
            Self::Conic(_) => None,
        }
    }

    /// Sample the gradient at a given position.
    ///
    /// The position is either a position along the gradient (a @ratio[ratio]
    /// between `{0%}` and `{100%}`) or an @angle[angle]. Any value outside of
    /// this range will be clamped.
    #[func(since = "0.9.0")]
    pub fn sample(
        &self,
        /// The position at which to sample the gradient.
        t: RatioOrAngle,
    ) -> Color {
        let value = t.to_ratio().get();

        match self {
            Self::Linear(linear) => {
                sample_stops(&linear.stops, linear.space.clone(), value)
            }
            Self::Radial(radial) => {
                sample_stops(&radial.stops, radial.space.clone(), value)
            }
            Self::Conic(conic) => sample_stops(&conic.stops, conic.space.clone(), value),
        }
    }

    /// Samples the gradient at multiple positions at once and returns the
    /// results as an array.
    #[func(since = "0.9.0")]
    pub fn samples(
        &self,
        /// The positions at which to sample the gradient.
        #[variadic]
        ts: Vec<RatioOrAngle>,
    ) -> Array {
        ts.into_iter().map(|t| self.sample(t).into_value()).collect()
    }
}

impl Gradient {
    /// Clones this gradient, but with a different relative placement.
    pub fn with_relative(mut self, relative: RelativeTo) -> Self {
        match &mut self {
            Self::Linear(linear) => {
                Arc::make_mut(linear).relative = Smart::Custom(relative);
            }
            Self::Radial(radial) => {
                Arc::make_mut(radial).relative = Smart::Custom(relative);
            }
            Self::Conic(conic) => {
                Arc::make_mut(conic).relative = Smart::Custom(relative);
            }
        }

        self
    }
    /// Returns a reference to the stops of this gradient.
    pub fn stops_ref(&self) -> &[(Color, Ratio)] {
        match self {
            Gradient::Linear(linear) => &linear.stops,
            Gradient::Radial(radial) => &radial.stops,
            Gradient::Conic(conic) => &conic.stops,
        }
    }

    /// Generates additional stops to replicate a gradient in
    /// rgb color space interpolation by bisecting
    pub fn generate_intermediate_stops_for_rgb_interpolation(
        &self,
        first: &GradientStop,
        second: &GradientStop,
    ) -> impl Iterator<Item = (Color, Ratio)> {
        const THRESHOLD: f32 = 0.001;
        const MAX_SUBDIVISIONS: u64 = 64;

        let t0 = first.offset.unwrap().get();
        let dt = second.offset.unwrap().get() - t0;
        let mut prev_color = first.color.clone();
        let mut next_stop = second.offset.unwrap();
        let mut next_color = second.color.clone();
        let mut n: u64 = 1; // number of subdivisions
        let mut i: u64 = 1; // next stop at this subdivision

        std::iter::from_fn(move || {
            let mut intermediate_stop = None;
            loop {
                // linear interpolation error at midpoint
                let euclidean_error = {
                    let mid = Ratio::new(t0 + dt * (i as f64 - 0.5) / n as f64);
                    let exact = self.sample(RatioOrAngle::Ratio(mid));
                    let approx = Color::mix_iter(
                        [&prev_color, &next_color]
                            .map(|c| WeightedColor::new(c.clone(), 0.5)),
                        Smart::Custom(ProcessColorSpace::Srgb.into()),
                    )
                    .unwrap();
                    let exact_color = exact.to_rgb().premultiply().color;
                    let approx_color = approx.to_rgb().premultiply().color;
                    let delta = (exact_color - approx_color).into_components();
                    (delta.0 * delta.0 + delta.1 * delta.1 + delta.2 * delta.2).sqrt()
                };

                if n < MAX_SUBDIVISIONS && euclidean_error > THRESHOLD {
                    // deviation to large -> subdivide again
                    n *= 2;
                    i = 2 * i - 1;
                } else if i >= n {
                    // second stop reached -> done
                    break None;
                } else {
                    // intermediate stop found -> yield
                    intermediate_stop = Some((next_color.clone(), next_stop));
                    prev_color = next_color.clone();
                    // next subdivision (largest possible)
                    let shift = i.trailing_zeros();
                    n >>= shift;
                    i >>= shift;
                    i += 1;
                }

                next_stop = Ratio::new(t0 + dt * i as f64 / n as f64);
                next_color = self.sample(RatioOrAngle::Ratio(next_stop));

                if intermediate_stop.is_some() {
                    return intermediate_stop;
                }
            }
        })
    }

    /// Samples the gradient at a given position, in the given container.
    /// Handles the aspect ratio and angle directly.
    pub fn sample_at(&self, (x, y): (f32, f32), (width, height): (f32, f32)) -> Color {
        // Normalize the coordinates.
        let (mut x, mut y) = (x / width, y / height);
        let t = match self {
            Self::Linear(linear) => {
                // Aspect ratio correction.
                let angle = Gradient::correct_aspect_ratio(
                    linear.angle,
                    Ratio::new((width / height) as f64),
                );
                let (sin, cos) = (angle.sin(), angle.cos());

                let factor = sin.abs() + cos.abs();
                if angle.to_rad() > FRAC_PI_2 && angle.to_rad() < 3.0 * FRAC_PI_2 {
                    x = 1.0 - x;
                }

                if angle.to_rad() > PI {
                    y = 1.0 - y;
                }

                (x as f64 * cos.abs() + y as f64 * sin.abs()) / factor
            }
            Self::Radial(radial) => {
                // Source: @Enivex - https://typst.app/project/pYLeS0QyCCe8mf0pdnwoAI
                let cr = radial.radius.get();
                let fr = radial.focal_radius.get();
                let z = Vec2::new(x as f64, y as f64);
                let p = Vec2::new(radial.center.x.get(), radial.center.y.get());
                let q =
                    Vec2::new(radial.focal_center.x.get(), radial.focal_center.y.get());

                if (z - q).hypot() < fr {
                    0.0
                } else if (z - p).hypot() > cr {
                    1.0
                } else {
                    let uz = (z - q).normalize();
                    let az = (q - p).dot(uz);
                    let rho = (cr * cr) - (q - p).hypot2();
                    let bz = ((az * az) + rho).sqrt() - az;

                    ((z - q).hypot() - fr) / (bz - fr)
                }
            }
            Self::Conic(conic) => {
                // The x and y coordinates have been transformed into ratios to
                // compute the position relative to the gradient center.
                let x = x as f64 - conic.center.x.get();
                let y = y as f64 - conic.center.y.get();

                // Transform the angle computed from the ratio positions back
                // into the screen space, to correct for the aspect ratio.
                let sample_angle = Gradient::correct_aspect_ratio(
                    Angle::atan2(y, x),
                    Ratio::new((width / height) as f64),
                );

                // Negate conic angle for clockwise rotation.
                (Angle::rad(PI) + sample_angle - conic.angle).normalized().to_rad() / TAU
            }
        };

        self.sample(RatioOrAngle::Ratio(Ratio::new(t.clamp(0.0, 1.0))))
    }

    /// Does this gradient need to be anti-aliased?
    pub fn anti_alias(&self) -> bool {
        match self {
            Self::Linear(linear) => linear.anti_alias,
            Self::Radial(radial) => radial.anti_alias,
            Self::Conic(conic) => conic.anti_alias,
        }
    }

    /// Returns the relative placement of this gradient, handling
    /// the special case of `auto`.
    pub fn unwrap_relative(&self, shape_or_text: ShapeOrText) -> RelativeTo {
        self.relative().unwrap_or_else(|| match shape_or_text {
            ShapeOrText::Shape(_) => RelativeTo::Self_,
            ShapeOrText::Text => RelativeTo::Parent,
        })
    }

    /// Corrects this angle for the aspect ratio of a gradient.
    ///
    /// This is used specifically for gradients.
    pub fn correct_aspect_ratio(angle: Angle, aspect_ratio: Ratio) -> Angle {
        Angle::atan2(angle.sin() / aspect_ratio.get().abs(), angle.cos()).normalized()
    }
}

impl Debug for Gradient {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Self::Linear(v) => v.fmt(f),
            Self::Radial(v) => v.fmt(f),
            Self::Conic(v) => v.fmt(f),
        }
    }
}

impl Repr for Gradient {
    fn repr(&self) -> EcoString {
        match self {
            Self::Radial(radial) => radial.repr(),
            Self::Linear(linear) => linear.repr(),
            Self::Conic(conic) => conic.repr(),
        }
    }
}

/// A gradient that interpolates between two colors along an axis.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct LinearGradient {
    /// The color stops of this gradient.
    pub stops: Vec<(Color, Ratio)>,
    /// The direction of this gradient.
    pub angle: Angle,
    /// The color space in which to interpolate the gradient.
    pub space: ColorSpace,
    /// The relative placement of the gradient.
    pub relative: Smart<RelativeTo>,
    /// Whether to anti-alias the gradient (used for sharp gradients).
    pub anti_alias: bool,
}

impl Repr for LinearGradient {
    fn repr(&self) -> EcoString {
        let mut r = EcoString::from("gradient.linear(");

        let angle = self.angle.to_rad().rem_euclid(TAU);
        if angle.abs() < f64::EPSILON {
            // Default value, do nothing
        } else if (angle - FRAC_PI_2).abs() < f64::EPSILON {
            r.push_str("dir: rtl, ");
        } else if (angle - PI).abs() < f64::EPSILON {
            r.push_str("dir: ttb, ");
        } else if (angle - 3.0 * FRAC_PI_2).abs() < f64::EPSILON {
            r.push_str("dir: btt, ");
        } else {
            r.push_str("angle: ");
            r.push_str(&self.angle.repr());
            r.push_str(", ");
        }

        if self.space != ColorSpace::Process(ProcessColorSpace::Oklab) {
            r.push_str("space: ");
            r.push_str(&self.space.clone().into_value().repr());
            r.push_str(", ");
        }

        if self.relative.is_custom() {
            r.push_str("relative: ");
            r.push_str(&self.relative.into_value().repr());
            r.push_str(", ");
        }

        for (i, (color, offset)) in self.stops.iter().enumerate() {
            r.push('(');
            r.push_str(&color.repr());
            r.push_str(", ");
            r.push_str(&offset.repr());
            r.push(')');
            if i != self.stops.len() - 1 {
                r.push_str(", ");
            }
        }

        r.push(')');
        r
    }
}

/// A gradient that interpolates between two colors along a circle.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct RadialGradient {
    /// The color stops of this gradient.
    pub stops: Vec<(Color, Ratio)>,
    /// The center of last circle of this gradient.
    pub center: Axes<Ratio>,
    /// The radius of last circle of this gradient.
    pub radius: Ratio,
    /// The center of first circle of this gradient.
    pub focal_center: Axes<Ratio>,
    /// The radius of first circle of this gradient.
    pub focal_radius: Ratio,
    /// The color space in which to interpolate the gradient.
    pub space: ColorSpace,
    /// The relative placement of the gradient.
    pub relative: Smart<RelativeTo>,
    /// Whether to anti-alias the gradient (used for sharp gradients).
    pub anti_alias: bool,
}

impl Repr for RadialGradient {
    fn repr(&self) -> EcoString {
        let mut r = EcoString::from("gradient.radial(");

        if self.center.x != Ratio::new(0.5) || self.center.y != Ratio::new(0.5) {
            r.push_str("center: (");
            r.push_str(&self.center.x.repr());
            r.push_str(", ");
            r.push_str(&self.center.y.repr());
            r.push_str("), ");
        }

        if self.radius != Ratio::new(0.5) {
            r.push_str("radius: ");
            r.push_str(&self.radius.repr());
            r.push_str(", ");
        }

        if self.focal_center != self.center {
            r.push_str("focal-center: (");
            r.push_str(&self.focal_center.x.repr());
            r.push_str(", ");
            r.push_str(&self.focal_center.y.repr());
            r.push_str("), ");
        }

        if self.focal_radius != Ratio::zero() {
            r.push_str("focal-radius: ");
            r.push_str(&self.focal_radius.repr());
            r.push_str(", ");
        }

        if self.space != ColorSpace::Process(ProcessColorSpace::Oklab) {
            r.push_str("space: ");
            r.push_str(&self.space.clone().into_value().repr());
            r.push_str(", ");
        }

        if self.relative.is_custom() {
            r.push_str("relative: ");
            r.push_str(&self.relative.into_value().repr());
            r.push_str(", ");
        }

        for (i, (color, offset)) in self.stops.iter().enumerate() {
            r.push('(');
            r.push_str(&color.repr());
            r.push_str(", ");
            r.push_str(&offset.repr());
            r.push(')');
            if i != self.stops.len() - 1 {
                r.push_str(", ");
            }
        }

        r.push(')');
        r
    }
}

/// A gradient that interpolates between two colors radially
/// around a center point.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ConicGradient {
    /// The color stops of this gradient.
    pub stops: Vec<(Color, Ratio)>,
    /// The direction of this gradient.
    pub angle: Angle,
    /// The center of circle of this gradient.
    pub center: Axes<Ratio>,
    /// The color space in which to interpolate the gradient.
    pub space: ColorSpace,
    /// The relative placement of the gradient.
    pub relative: Smart<RelativeTo>,
    /// Whether to anti-alias the gradient (used for sharp gradients).
    pub anti_alias: bool,
}

impl Repr for ConicGradient {
    fn repr(&self) -> EcoString {
        let mut r = EcoString::from("gradient.conic(");

        let angle = self.angle.to_rad().rem_euclid(TAU);
        if angle.abs() > f64::EPSILON {
            r.push_str("angle: ");
            r.push_str(&self.angle.repr());
            r.push_str(", ");
        }

        if self.center.x != Ratio::new(0.5) || self.center.y != Ratio::new(0.5) {
            r.push_str("center: (");
            r.push_str(&self.center.x.repr());
            r.push_str(", ");
            r.push_str(&self.center.y.repr());
            r.push_str("), ");
        }

        if self.space != ColorSpace::Process(ProcessColorSpace::Oklab) {
            r.push_str("space: ");
            r.push_str(&self.space.clone().into_value().repr());
            r.push_str(", ");
        }

        if self.relative.is_custom() {
            r.push_str("relative: ");
            r.push_str(&self.relative.into_value().repr());
            r.push_str(", ");
        }

        for (i, (color, offset)) in self.stops.iter().enumerate() {
            r.push('(');
            r.push_str(&color.repr());
            r.push_str(", ");
            r.push_str(&Angle::deg(offset.get() * 360.0).repr());
            r.push(')');
            if i != self.stops.len() - 1 {
                r.push_str(", ");
            }
        }

        r.push(')');
        r
    }
}

/// What is the gradient relative to.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Cast)]
pub enum RelativeTo {
    /// Relative to itself (its own bounding box).
    Self_,
    /// Relative to its parent (the parent's bounding box).
    Parent,
}

/// A color stop.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct GradientStop {
    /// The color for this stop.
    pub color: Color,
    /// The offset of the stop along the gradient.
    pub offset: Option<Ratio>,
}

impl GradientStop {
    /// Create a new stop from a `color` and an `offset`.
    pub fn new(color: Color, offset: Ratio) -> Self {
        Self { color, offset: Some(offset) }
    }
}

cast! {
    GradientStop,
    self => if let Some(offset) = self.offset {
        array![self.color.into_value(), offset].into_value()
    } else {
        self.color.into_value()
    },
    color: Color => Self { color, offset: None },
    array: Array => {
        let mut iter = array.into_iter();
        match (iter.next(), iter.next(), iter.next()) {
            (Some(a), Some(b), None) => Self {
                color: a.cast()?,
                offset: Some(b.cast()?)
            },
            _ => Err("a color stop must contain exactly two entries")?,
        }
    }
}

/// A ratio or an angle.
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub enum RatioOrAngle {
    Ratio(Ratio),
    Angle(Angle),
}

impl RatioOrAngle {
    pub fn to_ratio(self) -> Ratio {
        match self {
            Self::Ratio(ratio) => ratio,
            Self::Angle(angle) => Ratio::new(angle.to_rad().rem_euclid(TAU) / TAU),
        }
        .clamp(Ratio::zero(), Ratio::one())
    }
}

cast! {
    RatioOrAngle,
    self => match self {
        Self::Ratio(ratio) => ratio.into_value(),
        Self::Angle(angle) => angle.into_value(),
    },
    ratio: Ratio => Self::Ratio(ratio),
    angle: Angle => Self::Angle(angle),
}

/// An angle that can be specified as a direction.
pub struct AngleOrDirection(Angle);

impl From<Angle> for AngleOrDirection {
    fn from(angle: Angle) -> Self {
        Self(angle)
    }
}

impl From<Dir> for AngleOrDirection {
    fn from(dir: Dir) -> Self {
        Self(match dir {
            Dir::LTR => Angle::rad(0.0),
            Dir::RTL => Angle::rad(PI),
            Dir::TTB => Angle::rad(FRAC_PI_2),
            Dir::BTT => Angle::rad(3.0 * FRAC_PI_2),
        })
    }
}

cast! {
    AngleOrDirection,
    self => self.0.into_value(),
    angle: Angle => angle.into(),
    dir: Dir => dir.into(),
}

/// Pre-processes the stops, checking their offsets are well-formed, computing
/// missing offsets, and converting all of them into the mixing space.
///
/// Returns an error if the stops' offsets are invalid or if they cannot be
/// converted to the mixing space.
///
/// This is split into its own function because it is used by all of the
/// different gradient types.
#[comemo::memoize]
fn process_stops(
    stops: &[Spanned<GradientStop>],
    space: Spanned<Smart<ColorSpace>>,
) -> SourceResult<(Vec<(Color, Ratio)>, ColorSpace)> {
    let space_span: Option<_> = (!space.span.is_detached()).then_some(space.span);

    let has_offset = stops.iter().any(|stop| stop.v.offset.is_some());
    let space = resolve_color_space(space.v, stops.iter().map(|s| s.v.color.clone()));

    let stops_iter = stops.iter().map(|s| -> SourceResult<Spanned<GradientStop>> {
        let color = s.v.color.to_space(&space).at(s.span).map_err(|diagnostics| {
            diagnostics
                .into_iter()
                .enumerate()
                .map(|(i, diag)| {
                    if let Some(span) = space_span
                        && i == 0
                    {
                        diag.with_spanned_hint(
                            "gradient color mixing space specified here",
                            span,
                        )
                    } else {
                        diag
                    }
                })
                .collect::<EcoVec<_>>()
        })?;

        Ok(Spanned::new(GradientStop { color, offset: s.v.offset }, s.span))
    });

    if has_offset {
        let mut last_stop = f64::NEG_INFINITY;
        for Spanned { v: stop, span } in stops {
            let Some(stop) = stop.offset else {
                bail!(
                    *span, "either all stops must have an offset or none of them can";
                    hint: "try adding an offset to all stops";
                );
            };

            if stop.get() < last_stop {
                bail!(*span, "offsets must be in monotonic order");
            }

            last_stop = stop.get();
        }

        let out = stops_iter
            .map(|stop| {
                let Spanned { v: GradientStop { color, offset }, span } = stop?;
                if offset.unwrap().get() > 1.0 || offset.unwrap().get() < 0.0 {
                    bail!(span, "offset must be between 0 and 1");
                }
                Ok((color.clone(), offset.unwrap()))
            })
            .collect::<SourceResult<Vec<_>>>()?;

        if out[0].1 != Ratio::zero() {
            bail!(
                stops[0].span,
                "first stop must have an offset of 0";
                hint: "try setting this stop to `0%`";
            );
        }

        if out[out.len() - 1].1 != Ratio::one() {
            bail!(
                stops[out.len() - 1].span,
                "last stop must have an offset of 100%";
                hint: "try setting this stop to `100%`";
            );
        }

        return Ok((out, space));
    }

    Ok((
        stops_iter
            .enumerate()
            .map(|(i, stop)| {
                let offset = i as f64 / (stops.len() - 1) as f64;
                Ok((stop?.v.color.clone(), Ratio::new(offset)))
            })
            .collect::<SourceResult<Vec<_>>>()?,
        space,
    ))
}

/// Sample the stops at a given position.
fn sample_stops(stops: &[(Color, Ratio)], mixing_space: ColorSpace, t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    let mut j = stops.partition_point(|(_, ratio)| ratio.get() < t);

    if j == 0 {
        while stops.get(j + 1).is_some_and(|(_, r)| r.is_zero()) {
            j += 1;
        }

        return stops[j].0.clone();
    }

    let (col_0, pos_0) = stops[j - 1].clone();
    let (col_1, pos_1) = stops[j].clone();
    let t = (t - pos_0.get()) / (pos_1.get() - pos_0.get());

    // For two colors, positive weights, and `mixing_space` equaling the color
    // space of each color, this function will not return an Error. The relevant
    // Errors are raised in `process_stops` instead.
    Color::mix_iter(
        [WeightedColor::new(col_0, 1.0 - t), WeightedColor::new(col_1, t)],
        Smart::Custom(mixing_space),
    )
    .unwrap()
}
