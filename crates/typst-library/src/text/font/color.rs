//! Utilities for color font handling

use std::io::Read;

use read_fonts::TableProvider;
use read_fonts::model::glyph::color::{
    Brush, Color, ColorGlyph, ColorStop, CompositeMode, Extend, PaintSink,
};
use read_fonts::model::glyph::outline::{
    ControlBoundsSink, DrawMemory, DrawOptions, PathSink, SvgSink, TransformSink,
};
use read_fonts::types::{BoundingBox, GlyphId, Matrix};
use typst_syntax::Span;
use xmlwriter::XmlWriter;

use crate::foundations::Bytes;
use crate::layout::{Abs, Frame, FrameItem, Point, Rect, Size};
use crate::text::FontInstance;
use crate::visualize::{
    ExchangeFormat, FixedStroke, Geometry, Image, RasterImage, Shape, SvgImage,
};

/// Whether this glyph should be rendered via simple outlining instead of via
/// `glyph_frame`.
pub fn should_outline(font: &FontInstance, glyph_id: GlyphId) -> bool {
    let instance = font.read();
    if instance.outline_glyphs().is_empty() {
        return false;
    }
    let has_color = !instance.color_glyphs().is_empty()
        || instance.tables().svg().is_ok()
        || !instance.bitmap_strikes().is_empty();
    !has_color || draw_glyph(font, glyph_id).is_none()
}

/// A frame that can draw a glyph.
#[derive(Clone)]
pub struct GlyphFrame {
    pub upem: Abs,
    pub item: GlyphFrameItem,
}

impl GlyphFrame {
    /// The font unit square.
    pub fn size(&self) -> Size {
        Size::splat(self.upem)
    }
}

impl From<GlyphFrame> for Frame {
    fn from(g: GlyphFrame) -> Self {
        let mut frame = Frame::soft(Size::splat(g.upem));
        match g.item {
            GlyphFrameItem::Tofu(pos, shape) => {
                frame.push(pos, FrameItem::Shape(shape, Span::detached()));
            }
            GlyphFrameItem::Image(pos, image, size) => {
                frame.push(pos, FrameItem::Image(image, size, Span::detached()));
            }
        }
        frame
    }
}

/// The glyph item that is drawn.
#[derive(Clone)]
pub enum GlyphFrameItem {
    /// A fallback rectangle.
    Tofu(Point, Shape),
    /// An image glyph.
    Image(Point, Image, Size),
}

impl GlyphFrameItem {
    /// The position of the glyph item inside the parent frame.
    pub fn pos(&self) -> Point {
        match *self {
            GlyphFrameItem::Tofu(pos, _) => pos,
            GlyphFrameItem::Image(pos, _, _) => pos,
        }
    }
}

/// Returns a frame representing a glyph and whether it is a fallback tofu
/// frame.
///
/// Should only be called on glyphs for which [`should_outline`] returns false.
///
/// The glyphs are sized in font units, [`text.item.size`] is not taken into
/// account.
///
/// [`text.item.size`]: crate::text::TextItem::size
#[comemo::memoize]
pub fn glyph_frame(font: &FontInstance, glyph_id: GlyphId) -> Option<GlyphFrame> {
    let upem = Abs::pt(font.units_per_em());

    if let Some(item) = draw_glyph(font, glyph_id) {
        return Some(GlyphFrame { upem, item });
    }

    // Generate a fallback tofu if the glyph couldn't be drawn, unless it is
    // the space glyph. Then, an empty frame does the job. (This happens for
    // some rare CBDT fonts, which don't define a bitmap for the space, but
    // also don't have a glyf or CFF table.)
    let not_space = font.read().charmap().map_unicode(' ') != Some(glyph_id);
    not_space.then(|| draw_fallback_tofu(font, upem, glyph_id))
}

/// Tries to draw a glyph, preferring COLR, then SVG, then bitmaps.
#[comemo::memoize]
fn draw_glyph(font: &FontInstance, glyph_id: GlyphId) -> Option<GlyphFrameItem> {
    let upem = Abs::pt(font.units_per_em());
    let instance = font.read();
    let colr = || {
        let glyph = instance.color_glyphs().get(glyph_id)?;
        draw_colr_glyph(font, glyph)
    };
    let svg = || {
        let svg = instance.tables().svg().ok()?;
        draw_svg_glyph(svg.glyph_data(glyph_id)?)
    };
    let bitmap = || {
        let raster = instance.bitmap_strikes().select_bitmap(glyph_id, None)?;
        let read_fonts::model::glyph::bitmap::Pixels::Png(data) = raster.pixels() else {
            return None;
        };
        draw_raster_glyph(font, upem, raster, data)
    };
    colr().or_else(svg).or_else(bitmap)
}

/// Draws a fallback tofu box with the advance width of the glyph.
fn draw_fallback_tofu(font: &FontInstance, upem: Abs, glyph_id: GlyphId) -> GlyphFrame {
    let advance = Abs::pt(font.read().glyph_metrics().h_advance_exact(glyph_id).to_f64());
    let inset = 0.15 * advance;
    let height = 0.7 * upem;
    let pos = Point::new(inset, upem - height);
    let size = Size::new(advance - inset * 2.0, height);
    let thickness = upem / 20.0;
    let stroke = FixedStroke { thickness, ..Default::default() };
    let shape = Geometry::Rect(size).stroked(stroke);
    GlyphFrame { upem, item: GlyphFrameItem::Tofu(pos, shape) }
}

/// Draws a raster glyph in a frame.
///
/// Supports only PNG images.
fn draw_raster_glyph(
    font: &FontInstance,
    upem: Abs,
    raster: read_fonts::model::glyph::bitmap::BitmapGlyph,
    data: &[u8],
) -> Option<GlyphFrameItem> {
    let data = Bytes::new(data.to_vec());
    let image = Image::plain(RasterImage::plain(data, ExchangeFormat::Png).ok()?);

    let scale_x = upem / raster.ppem_x() as f64;
    let scale_y = upem / raster.ppem_y() as f64;
    let image_width = scale_x * image.width();
    let image_height = scale_y * image.height();

    let mut x_offset = scale_x * raster.inner_x_bearing() as f64;
    let y = match raster.origin() {
        read_fonts::model::glyph::bitmap::Origin::TopLeft => {
            raster.inner_y_bearing() as f64 - raster.height() as f64
        }
        read_fonts::model::glyph::bitmap::Origin::BottomLeft => {
            raster.inner_y_bearing() as f64
        }
    };
    let mut y_offset = scale_y * y;
    // Apple Color emoji doesn't provide offset information (or at least
    // not in a way read-fonts understands), so we artificially shift their
    // baseline to make it look good.
    if font.info().family.to_lowercase() == "apple color emoji" {
        // This factor is taken from krilla.
        y_offset -= 0.125 * upem;
    } else {
        x_offset += Abs::pt(raster.x_bearing() as f64);
        y_offset += Abs::pt(raster.y_bearing() as f64);
    }

    let position = Point::new(x_offset, -(image_height + y_offset));
    let size = Size::new(image_width, image_height);
    Some(GlyphFrameItem::Image(position, image, size))
}

/// Draws a glyph from the COLR table into the frame.
fn draw_colr_glyph(font: &FontInstance, glyph: ColorGlyph) -> Option<GlyphFrameItem> {
    let svg_string = colr_glyph_to_svg(font, glyph)?;

    let bounds = font.read().metrics().bounds;
    let width = (bounds.x_max - bounds.x_min).to_f64();
    let height = (bounds.y_max - bounds.y_min).to_f64();
    let x_min = bounds.x_min.to_f64();
    let y_max = bounds.y_max.to_f64();

    let data = Bytes::from_string(svg_string);
    let image = Image::plain(SvgImage::new(data).ok()?);

    let position = Point::new(Abs::pt(x_min), Abs::pt(-y_max));
    let size = Size::new(Abs::pt(width), Abs::pt(height));
    Some(GlyphFrameItem::Image(position, image, size))
}

/// Convert a COLR glyph into an SVG file.
fn colr_glyph_to_svg(font: &FontInstance, glyph: ColorGlyph) -> Option<String> {
    let mut svg = XmlWriter::new(xmlwriter::Options::default());

    let instance = font.read();

    // Painting can fail halfway through, so the glyph is first recorded and
    // only written if that succeeds.
    let mut builder = ColrBuilder {
        font: instance,
        // We always use the first palette. `ColorPalettes` handles
        // per-palette record offsets internally.
        palette: instance.palettes().get(0).map_or(&[], |palette| palette.colors()),
        foreground_color: Color { red: 0, green: 0, blue: 0, alpha: 255 },
        transform: Matrix::IDENTITY,
        transforms_stack: vec![Matrix::IDENTITY],
        clips: vec![],
        stack: vec![(vec![], true)],
        bounds: None,
        error: false,
    };
    glyph.paint(&mut builder).ok()?;
    let (instructions, glyph_bounds) = builder.finish()?;

    let bounds = instance.metrics().bounds;
    let x_min = bounds.x_min.to_f64();
    let y_max = bounds.y_max.to_f64();
    let width = bounds.x_max.to_f64() - x_min;
    let height = y_max - bounds.y_min.to_f64();
    let tx = -x_min;
    let ty = -y_max;

    svg.start_element("svg");
    svg.write_attribute("xmlns", "http://www.w3.org/2000/svg");
    svg.write_attribute("xmlns:xlink", "http://www.w3.org/1999/xlink");
    svg.write_attribute("width", &width);
    svg.write_attribute("height", &height);
    svg.write_attribute_fmt("viewBox", format_args!("0 0 {width} {height}"));

    let gradient_index = 1;
    let clip_path_index = 1;

    svg.start_element("g");
    svg.write_attribute_fmt(
        "transform",
        format_args!("matrix(1 0 0 -1 0 0) matrix(1 0 0 1 {tx} {ty})"),
    );

    if let Some(glyph_bounds) = glyph_bounds {
        let mut glyph_painter = GlyphPainter {
            svg: &mut svg,
            bounds: glyph_bounds,
            gradient_index,
            clip_path_index,
            mask_index: 1,
        };
        glyph_painter.interpret(instructions);
    }

    svg.end_element();

    Some(svg.end_document())
}

/// Draws an SVG glyph in a frame.
fn draw_svg_glyph(data: &[u8]) -> Option<GlyphFrameItem> {
    // TODO: Our current conversion of the SVG table works for Twitter Color Emoji,
    // but might not work for others. See also: https://github.com/RazrFalcon/resvg/pull/776

    // Decompress SVGZ.
    let mut decoded = vec![];
    let data = if data.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = flate2::read::GzDecoder::new(data);
        decoder.read_to_end(&mut decoded).ok()?;
        &decoded
    } else {
        data
    };

    // Parse and simplify the SVG.
    let xml = str::from_utf8(data).ok()?;
    let document = roxmltree::Document::parse(xml).ok()?;
    let opts = usvg::Options::default();
    let tree =
        usvg::Tree::from_xmltree(&document, &opts, &usvg::Resolvers::default()).ok()?;
    let mut data = tree.to_string(&usvg::WriteOptions {
        indent: usvg::Indent::None,
        attributes_indent: usvg::Indent::None,
        ..Default::default()
    });

    // The SVG coordinates and the font coordinates are not the same: the Y axis
    // is mirrored. But the origin of the axes are the same (which means that
    // the horizontal axis in the SVG document corresponds to the baseline). See
    // the reference for more details:
    // https://learn.microsoft.com/en-us/typography/opentype/spec/svg#coordinate-systems-and-glyph-metrics
    //
    // Using this SVG directly can result in a cropped glyph. In order to avoid
    // clipping issues, we apply a translate transform so the top-left corner of
    // the bounding box is moved into the origin (0, 0) to make it fully fit
    // into the view port defined by `viewBox="0 0 width height"`, like a
    // conventional SVG.
    let view_box = tree.root().bounding_box().map_or(
        Rect::new(Point::zero(), Point::zero()),
        |bbox| {
            Rect::new(
                Point::new(Abs::pt(bbox.left() as f64), Abs::pt(bbox.top() as f64)),
                Point::new(Abs::pt(bbox.right() as f64), Abs::pt(bbox.bottom() as f64)),
            )
        },
    );
    fixup_svg(&mut data, view_box);

    let data = Bytes::from_string(data);
    let image = Image::plain(SvgImage::new(data).ok()?);

    let position = Point::new(view_box.min.x, view_box.min.y);
    let size = view_box.size();
    Some(GlyphFrameItem::Image(position, image, size))
}

/// Replace or insert the size attributes (viewBox, width and height), and
/// insert a group with a transform that translates the `viewBox` so that the
/// top-left point is at the origin (0, 0).
fn fixup_svg(svg: &mut String, view_box: Rect) {
    let mut viewbox_range = None;
    let mut width_range = None;
    let mut height_range = None;

    let mut s = unscanny::Scanner::new(svg);
    s.eat_until("<svg");
    s.expect("<svg");

    let svg_attr_start = s.cursor();

    while !s.eat_if('>') && !s.done() {
        s.eat_whitespace();
        let start = s.cursor();

        let attr_name = s.eat_until('=').trim();
        // Eat the equal sign and the quote.
        s.expect('=');
        s.eat_until('"');
        s.expect('"');

        while !s.eat_if('"') && !s.done() {
            s.eat();
        }

        match attr_name {
            "viewBox" => viewbox_range = Some(start..s.cursor()),
            "width" => width_range = Some(start..s.cursor()),
            "height" => height_range = Some(start..s.cursor()),
            _ => {}
        }
    }

    let svg_body_start = s.cursor();
    let Some(svg_body_end) = svg.rfind("</svg>") else {
        return;
    };

    svg.insert_str(svg_body_end, "</g>");
    svg.insert_str(
        svg_body_start,
        &format!(
            r#"<g transform="translate({} {})">"#,
            -view_box.min.x.to_pt(),
            -view_box.min.y.to_pt()
        ),
    );

    let size = view_box.size();
    let mut edits = [
        (
            viewbox_range,
            format!("viewBox=\"0 0 {} {}\"", size.x.to_pt(), size.y.to_pt(),),
        ),
        (width_range, format!("width=\"{}\"", size.x.to_pt())),
        (height_range, format!("height=\"{}\"", size.y.to_pt())),
    ];

    // Sort edits by ranges; missing ranges will be moved to the start.
    edits.sort_by_key(|(range, _)| range.clone().map(|r| r.start));

    // Replace or insert the attribute. Iterate in reverse, so the modifying the
    // string doesn't affect the ranges of the edits that are applied later on.
    for (range, str) in edits.into_iter().rev() {
        if let Some(range) = range {
            svg.replace_range(range, &str);
        } else {
            svg.insert_str(svg_attr_start, &str);
            svg.insert(svg_attr_start, ' ');
        }
    }
}

/// Writes an outline as SVG path data and collects its control bounds, both in
/// the root coordinate space.
struct ColrSink {
    path: TransformSink<SvgSink>,
    bounds: TransformSink<ControlBoundsSink>,
}

impl ColrSink {
    /// Starts a new path that is drawn under `transform`.
    fn new(transform: Matrix<f32>) -> Self {
        Self {
            path: TransformSink::new(SvgSink::new(), transform),
            bounds: TransformSink::new(ControlBoundsSink::new(), transform),
        }
    }

    /// The path data and its control bounds, or `None` if the path is empty.
    fn finish(self) -> Option<(String, BoundingBox<f32>)> {
        let bounds = self.bounds.into_inner().bounding_box()?;
        Some((self.path.into_inner().into(), bounds))
    }
}

impl PathSink for ColrSink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(x, y);
        self.bounds.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(x, y);
        self.bounds.line_to(x, y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.path.quad_to(cx0, cy0, x, y);
        self.bounds.quad_to(cx0, cy0, x, y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.path.curve_to(cx0, cy0, cx1, cy1, x, y);
        self.bounds.curve_to(cx0, cy0, cx1, cy1, x, y);
    }

    fn close(&mut self) {
        self.path.close();
        self.bounds.close();
    }
}

// NOTE: This is only a best-effort translation of COLR into SVG. It's not feature-complete
// and it's also not possible to make it feature-complete using just raw SVG features.
struct GlyphPainter<'a> {
    svg: &'a mut XmlWriter,
    /// The bounds of the glyph, in the root coordinate space.
    bounds: BoundingBox<f32>,
    gradient_index: usize,
    clip_path_index: usize,
    mask_index: usize,
}

impl GlyphPainter<'_> {
    fn interpret(&mut self, instructions: Vec<Instruction>) {
        for instruction in instructions {
            match instruction {
                Instruction::Layer(mode, instructions) => {
                    let mode = blend_mode(mode).unwrap_or("normal");
                    self.group(mode, |painter| painter.interpret(instructions));
                }
                Instruction::Composite { source, mode, backdrop } => {
                    self.interpret_composite(source, mode, backdrop);
                }
                Instruction::Filled(fill, mut clips) => {
                    // Apply all clips but the last one, which is filled.
                    let path = clips.pop().unwrap_or_else(|| {
                        let BoundingBox { x_min, y_min, x_max, y_max } = self.bounds;
                        format!(
                            "M {x_min} {y_min} L {x_max} {y_min} L {x_max} {y_max} L {x_min} {y_max} Z"
                        )
                    });
                    for clip in &clips {
                        self.push_clip(clip);
                    }
                    self.paint_brush(*fill, &path);
                    for _ in &clips {
                        self.svg.end_element();
                    }
                }
            }
        }
    }

    fn interpret_composite(
        &mut self,
        source: Vec<Instruction>,
        mode: CompositeMode,
        backdrop: Vec<Instruction>,
    ) {
        match mode {
            CompositeMode::Clear => {}
            CompositeMode::Src => {
                self.group("normal", |painter| painter.interpret(source));
            }
            CompositeMode::Dest => {
                self.group("normal", |painter| painter.interpret(backdrop));
            }
            CompositeMode::SrcOver => self.group("normal", |painter| {
                painter.interpret(backdrop);
                painter.interpret(source);
            }),
            CompositeMode::DestOver => self.group("normal", |painter| {
                painter.interpret(source);
                painter.interpret(backdrop);
            }),
            CompositeMode::SrcIn => self.masked(source, backdrop),
            CompositeMode::DestIn => self.masked(backdrop, source),
            _ => self.group("normal", |painter| {
                painter.interpret(backdrop);
                match blend_mode(mode) {
                    Some(mode) => {
                        painter.group(mode, |painter| painter.interpret(source));
                    }
                    None => painter.interpret(source),
                }
            }),
        }
    }

    /// Paints into an isolated group that is blended with `mode`.
    fn group(&mut self, mode: &str, f: impl FnOnce(&mut Self)) {
        self.svg.start_element("g");
        self.svg.write_attribute_fmt(
            "style",
            format_args!("mix-blend-mode: {mode}; isolation: isolate"),
        );
        f(self);
        self.svg.end_element();
    }

    /// Paints `visible` masked by the alpha of `mask`.
    fn masked(&mut self, visible: Vec<Instruction>, mask: Vec<Instruction>) {
        let mask_id = format!("m{}", self.mask_index);
        self.mask_index += 1;

        let BoundingBox { x_min, y_min, x_max, y_max } = self.bounds;
        self.svg.start_element("mask");
        self.svg.write_attribute("id", &mask_id);
        self.svg.write_attribute("mask-type", "alpha");
        self.svg.write_attribute("maskUnits", "userSpaceOnUse");
        self.svg.write_attribute("x", &x_min);
        self.svg.write_attribute("y", &y_min);
        self.svg.write_attribute("width", &(x_max - x_min));
        self.svg.write_attribute("height", &(y_max - y_min));
        self.interpret(mask);
        self.svg.end_element();

        self.svg.start_element("g");
        self.svg.write_attribute_fmt("mask", format_args!("url(#{mask_id})"));
        self.interpret(visible);
        self.svg.end_element();
    }

    fn push_clip(&mut self, path: &str) {
        let clip_id = format!("cp{}", self.clip_path_index);
        self.clip_path_index += 1;

        self.svg.start_element("clipPath");
        self.svg.write_attribute("id", &clip_id);
        self.svg.start_element("path");
        self.svg.write_attribute("d", path);
        self.svg.end_element();
        self.svg.end_element();

        self.svg.start_element("g");
        self.svg
            .write_attribute_fmt("clip-path", format_args!("url(#{clip_id})"));
    }

    /// Paints `path` with the given fill.
    fn paint_brush(&mut self, fill: Fill, path: &str) {
        match fill {
            Fill::Solid(color) => self.paint_solid(color, path),
            Fill::LinearGradient { p0, p1, stops, extend, transform } => {
                self.paint_linear_gradient(p0, p1, &stops, extend, transform, path);
            }
            Fill::RadialGradient { c0, r0, c1, r1, stops, extend, transform } => {
                self.paint_radial_gradient(
                    c0, r0, c1, r1, &stops, extend, transform, path,
                );
            }
            Fill::SweepGradient => {}
        }
    }

    fn paint_solid(&mut self, color: Color, path: &str) {
        self.svg.start_element("path");
        write_color_attribute(self.svg, "fill", color);
        let opacity = f32::from(color.alpha) / 255.0;
        self.svg.write_attribute("fill-opacity", &opacity);
        self.svg.write_attribute("d", path);
        self.svg.end_element();
    }

    fn paint_linear_gradient(
        &mut self,
        p0: read_fonts::types::Point<f32>,
        p1: read_fonts::types::Point<f32>,
        stops: &[(f32, Color)],
        extend: Extend,
        transform: Matrix<f32>,
        path: &str,
    ) {
        let gradient_id = format!("lg{}", self.gradient_index);
        self.gradient_index += 1;

        self.svg.start_element("linearGradient");
        self.svg.write_attribute("id", &gradient_id);
        self.svg.write_attribute("x1", &p0.x);
        self.svg.write_attribute("y1", &p0.y);
        self.svg.write_attribute("x2", &p1.x);
        self.svg.write_attribute("y2", &p1.y);
        self.svg.write_attribute("gradientUnits", &"userSpaceOnUse");
        write_spread_method_attribute(self.svg, extend);
        write_transform_attribute(self.svg, "gradientTransform", transform);
        self.write_gradient_stops(stops);
        self.svg.end_element();

        self.svg.start_element("path");
        self.svg
            .write_attribute_fmt("fill", format_args!("url(#{gradient_id})"));
        self.svg.write_attribute("d", path);
        self.svg.end_element();
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_radial_gradient(
        &mut self,
        c0: read_fonts::types::Point<f32>,
        r0: f32,
        c1: read_fonts::types::Point<f32>,
        r1: f32,
        stops: &[(f32, Color)],
        extend: Extend,
        transform: Matrix<f32>,
        path: &str,
    ) {
        let gradient_id = format!("rg{}", self.gradient_index);
        self.gradient_index += 1;

        // TODO: Normalizing the stops into the 0..1 range moves the circles onto the
        // first and last stop, which can make `r0` (and in theory `r1`) negative.
        // SVG cannot express that, so the color line should be cut where the radius
        // reaches zero, with an interpolated stop inserted at the cut and the
        // remaining stops reparameterized into the 0..1 range.
        self.svg.start_element("radialGradient");
        self.svg.write_attribute("id", &gradient_id);
        self.svg.write_attribute("cx", &c1.x);
        self.svg.write_attribute("cy", &c1.y);
        self.svg.write_attribute("r", &r1);
        self.svg.write_attribute("fr", &r0);
        self.svg.write_attribute("fx", &c0.x);
        self.svg.write_attribute("fy", &c0.y);
        self.svg.write_attribute("gradientUnits", &"userSpaceOnUse");
        write_spread_method_attribute(self.svg, extend);
        write_transform_attribute(self.svg, "gradientTransform", transform);
        self.write_gradient_stops(stops);
        self.svg.end_element();

        self.svg.start_element("path");
        self.svg
            .write_attribute_fmt("fill", format_args!("url(#{gradient_id})"));
        self.svg.write_attribute("d", path);
        self.svg.end_element();
    }

    fn write_gradient_stops(&mut self, stops: &[(f32, Color)]) {
        for &(offset, color) in stops {
            self.svg.start_element("stop");
            self.svg.write_attribute("offset", &offset);
            write_color_attribute(self.svg, "stop-color", color);
            let opacity = f32::from(color.alpha) / 255.0;
            self.svg.write_attribute("stop-opacity", &opacity);
            self.svg.end_element();
        }
    }
}

/// The SVG blend mode for a composite mode, if there is one.
fn blend_mode(mode: CompositeMode) -> Option<&'static str> {
    // TODO: Need to figure out how to represent the other blend modes
    // in SVG.
    Some(match mode {
        CompositeMode::SrcOver => "normal",
        CompositeMode::Screen => "screen",
        CompositeMode::Overlay => "overlay",
        CompositeMode::Darken => "darken",
        CompositeMode::Lighten => "lighten",
        CompositeMode::ColorDodge => "color-dodge",
        CompositeMode::ColorBurn => "color-burn",
        CompositeMode::HardLight => "hard-light",
        CompositeMode::SoftLight => "soft-light",
        CompositeMode::Difference => "difference",
        CompositeMode::Exclusion => "exclusion",
        CompositeMode::Multiply => "multiply",
        CompositeMode::HslHue => "hue",
        CompositeMode::HslSaturation => "saturation",
        CompositeMode::HslColor => "color",
        CompositeMode::HslLuminosity => "luminosity",
        _ => return None,
    })
}

/// A recorded instruction for drawing a COLR glyph.
enum Instruction {
    /// Instructions composited onto the layer below with a mode.
    Layer(CompositeMode, Vec<Instruction>),
    /// Two groups of instructions composited with a mode.
    Composite {
        source: Vec<Instruction>,
        mode: CompositeMode,
        backdrop: Vec<Instruction>,
    },
    /// Fills the intersection of the clip paths (in the root coordinate
    /// space), or the glyph bounds if there are none.
    Filled(Box<Fill>, Vec<String>),
}

/// A fill with resolved colors.
enum Fill {
    Solid(Color),
    LinearGradient {
        p0: read_fonts::types::Point<f32>,
        p1: read_fonts::types::Point<f32>,
        stops: Vec<(f32, Color)>,
        extend: Extend,
        transform: Matrix<f32>,
    },
    RadialGradient {
        c0: read_fonts::types::Point<f32>,
        r0: f32,
        c1: read_fonts::types::Point<f32>,
        r1: f32,
        stops: Vec<(f32, Color)>,
        extend: Extend,
        transform: Matrix<f32>,
    },
    SweepGradient,
}

/// Records a COLR glyph as [`Instruction`]s.
struct ColrBuilder<'a> {
    font: &'a read_fonts::model::Font,
    /// The colors of the first palette.
    palette: &'a [Color],
    foreground_color: Color,
    transform: Matrix<f32>,
    transforms_stack: Vec<Matrix<f32>>,
    /// The active clip paths, in the root coordinate space.
    clips: Vec<String>,
    /// The instructions of each open layer, and whether all of its fills are
    /// bounded.
    stack: Vec<(Vec<Instruction>, bool)>,
    /// The union of the bounds of all clips, in the root coordinate space.
    bounds: Option<BoundingBox<f32>>,
    error: bool,
}

impl ColrBuilder<'_> {
    /// Returns the instructions and the glyph bounds, or `None` if the glyph is
    /// invalid. A glyph must be bounded to be valid.
    fn finish(mut self) -> Option<(Vec<Instruction>, Option<BoundingBox<f32>>)> {
        if self.error {
            return None;
        }
        let (instructions, bounded) = self.stack.pop()?;
        bounded.then_some((instructions, self.bounds))
    }

    fn push_clip(&mut self, sink: ColrSink) {
        let Some((path, bounds)) = sink.finish() else {
            self.error = true;
            return;
        };
        self.bounds = Some(match self.bounds {
            Some(region) => union_bboxs(region, bounds),
            None => bounds,
        });
        self.clips.push(path);
    }

    fn palette_index_to_color(&self, palette_index: u16, alpha: f32) -> Color {
        let mut color = if palette_index == u16::MAX {
            self.foreground_color
        } else {
            self.palette
                .get(palette_index as usize)
                .copied()
                .unwrap_or(self.foreground_color)
        };

        // Multiply alpha
        color.alpha = ((color.alpha as f32) * alpha) as u8;

        color
    }

    fn stops(&self, stops: &[ColorStop]) -> Vec<(f32, Color)> {
        stops
            .iter()
            .map(|stop| {
                (stop.offset, self.palette_index_to_color(stop.palette_index, stop.alpha))
            })
            .collect()
    }
}

impl PaintSink for ColrBuilder<'_> {
    fn push_transform(&mut self, transform: Matrix<f32>) {
        self.transforms_stack.push(self.transform);
        self.transform *= transform;
    }

    fn pop_transform(&mut self) {
        if let Some(ts) = self.transforms_stack.pop() {
            self.transform = ts;
        }
    }

    fn push_clip_glyph(&mut self, glyph_id: GlyphId) {
        let mut sink = ColrSink::new(self.transform);
        let outlined = self.font.outline_glyphs().get(glyph_id).is_some_and(|outline| {
            outline
                .draw(&DrawOptions::new(), DrawMemory::Scratch, &mut sink)
                .is_ok()
        });
        if !outlined {
            self.error = true;
            return;
        }
        self.push_clip(sink);
    }

    fn push_clip_box(&mut self, clipbox: BoundingBox<f32>) {
        let mut sink = ColrSink::new(self.transform);
        sink.move_to(clipbox.x_min, clipbox.y_min);
        sink.line_to(clipbox.x_max, clipbox.y_min);
        sink.line_to(clipbox.x_max, clipbox.y_max);
        sink.line_to(clipbox.x_min, clipbox.y_max);
        sink.close();
        self.push_clip(sink);
    }

    fn pop_clip(&mut self) {
        if self.clips.pop().is_none() {
            self.error = true;
        }
    }

    fn fill(&mut self, brush: Brush<'_>) {
        let fill = match brush {
            Brush::Solid { palette_index, alpha } => {
                Fill::Solid(self.palette_index_to_color(palette_index, alpha))
            }
            Brush::LinearGradient { p0, p1, color_stops, extend } => {
                Fill::LinearGradient {
                    p0,
                    p1,
                    stops: self.stops(color_stops),
                    extend,
                    transform: self.transform,
                }
            }
            Brush::RadialGradient { c0, r0, c1, r1, color_stops, extend } => {
                Fill::RadialGradient {
                    c0,
                    r0,
                    c1,
                    r1,
                    stops: self.stops(color_stops),
                    extend,
                    transform: self.transform,
                }
            }
            Brush::SweepGradient { .. } => Fill::SweepGradient,
        };

        let Some((instructions, bounded)) = self.stack.last_mut() else {
            self.error = true;
            return;
        };
        *bounded &= !self.clips.is_empty();
        instructions.push(Instruction::Filled(Box::new(fill), self.clips.clone()));
    }

    fn push_layer(&mut self, _: CompositeMode) {
        self.stack.push((vec![], true));
    }

    fn pop_layer_with_mode(&mut self, mode: CompositeMode) {
        let Some((mut instructions, bounded)) = self.stack.pop() else {
            self.error = true;
            return;
        };
        let Some((parent, parent_bounded)) = self.stack.last_mut() else {
            self.error = true;
            return;
        };

        // A composite is painted as a `SrcOver` layer holding the backdrop and
        // a nested layer with the composite mode holding the source.
        *parent_bounded = match mode {
            CompositeMode::Clear => true,
            CompositeMode::Src | CompositeMode::SrcOut => bounded,
            CompositeMode::Dest | CompositeMode::DestOut => *parent_bounded,
            CompositeMode::SrcIn | CompositeMode::DestIn => bounded || *parent_bounded,
            _ => bounded && *parent_bounded,
        };
        if mode == CompositeMode::SrcOver
            && matches!(instructions.last(), Some(Instruction::Layer(..)))
        {
            let Some(Instruction::Layer(mode, source)) = instructions.pop() else {
                unreachable!();
            };
            parent.push(Instruction::Composite { source, mode, backdrop: instructions });
            return;
        }

        parent.push(Instruction::Layer(mode, instructions));
    }
}

fn write_transform_attribute(svg: &mut XmlWriter, name: &str, ts: Matrix<f32>) {
    if ts != Matrix::IDENTITY {
        svg.write_attribute_fmt(
            name,
            format_args!(
                "matrix({} {} {} {} {} {})",
                ts.xx, ts.yx, ts.xy, ts.yy, ts.dx, ts.dy
            ),
        );
    }
}

fn write_spread_method_attribute(svg: &mut XmlWriter, extend: Extend) {
    svg.write_attribute(
        "spreadMethod",
        match extend {
            Extend::Pad => &"pad",
            Extend::Repeat => &"repeat",
            Extend::Reflect => &"reflect",
            Extend::Unknown => return,
        },
    );
}

fn write_color_attribute(svg: &mut XmlWriter, name: &str, color: Color) {
    svg.write_attribute_fmt(
        name,
        format_args!("rgb({}, {}, {})", color.red, color.green, color.blue),
    );
}

/// Returns the union of two bboxs.
fn union_bboxs(a: BoundingBox<f32>, b: BoundingBox<f32>) -> BoundingBox<f32> {
    BoundingBox {
        x_min: a.x_min.min(b.x_min),
        y_min: a.y_min.min(b.y_min),
        x_max: a.x_max.max(b.x_max),
        y_max: a.y_max.max(b.y_max),
    }
}
