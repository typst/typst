//! Rendering of Typst documents into raster images.

mod format;
mod image;
mod paint;
mod shape;
mod text;

pub use self::format::{FORMAT, PngFormat, PngFormatOptions};

use time::format_description::well_known::Rfc3339;
use tiny_skia as sk;
use typst_layout::{Page, PagedDocument};
use typst_library::format::{Complete, Fields, Partial};
use typst_library::foundations::{Datetime, Smart};
use typst_library::layout::{
    Abs, Axes, Frame, FrameItem, FrameKind, GroupItem, Point, Sides, Size, Transform,
};
use typst_library::model::{Document, DocumentInfo};
use typst_library::text::Locale;
use typst_library::visualize::{Color, Geometry, Paint};

/// Export a page into a raster image.
///
/// This renders the page at the given number of pixels per inch and returns
/// the resulting `tiny-skia` pixel buffer.
#[typst_macros::time(name = "render")]
pub fn render(page: &Page, opts: &RenderOptions<Complete>) -> sk::Pixmap {
    let bleed = if opts.render_bleed { page.bleed } else { Sides::default() };

    let size = page.frame.size() + bleed.sum_by_axis();
    let pixel_per_pt = opts.format.ppi.v.get() as f32 / 72.0;
    let pxw = (pixel_per_pt * size.x.to_pt_f32()).round().max(1.0) as u32;
    let pxh = (pixel_per_pt * size.y.to_pt_f32()).round().max(1.0) as u32;

    let ts = sk::Transform::from_scale(pixel_per_pt, pixel_per_pt);
    let state = State::new(size, ts, pixel_per_pt);

    let mut canvas = sk::Pixmap::new(pxw, pxh).unwrap();

    if let Some(fill) = page.fill_or_white() {
        if let Paint::Solid(color) = fill {
            canvas.fill(paint::to_sk_color(color.to_process()));
        } else {
            let rect = Geometry::Rect(size).filled(fill);
            shape::render_shape(&mut canvas, state, &rect);
        }
    }

    let state = state.pre_translate(Point { x: bleed.left, y: bleed.top });

    render_frame(&mut canvas, state, &page.frame);

    canvas
}

/// Export a document with potentially multiple pages into a single raster image.
pub fn render_merged(
    document: &PagedDocument,
    opts: &RenderOptions,
    gap: Abs,
    fill: Option<Color>,
) -> sk::Pixmap {
    let opts = opts.resolve(document.options().get::<PngFormat>());
    let pixmaps: Vec<_> =
        document.pages().iter().map(|page| render(page, &opts)).collect();

    let pixel_per_pt = opts.format.ppi.v.get() as f32 / 72.0;
    let gap = (pixel_per_pt * gap.to_pt_f32()).round() as u32;
    let pxw = pixmaps.iter().map(sk::Pixmap::width).max().unwrap_or_default();
    let pxh = pixmaps.iter().map(|pixmap| pixmap.height()).sum::<u32>()
        + gap * pixmaps.len().saturating_sub(1) as u32;

    let mut canvas = sk::Pixmap::new(pxw, pxh).unwrap();
    if let Some(fill) = fill {
        canvas.fill(paint::to_sk_color(fill.to_process()));
    }

    let mut y = 0;
    for pixmap in pixmaps {
        canvas.draw_pixmap(
            0,
            y as i32,
            pixmap.as_ref(),
            &sk::PixmapPaint::default(),
            sk::Transform::identity(),
            None,
        );

        y += pixmap.height() + gap;
    }

    canvas
}

/// Encode a pixmap as a PNG, embedding document metadata as PNG-3 `iTXt` chunks.
///
/// An explicit document date is interpreted as UTC, with midnight used for
/// date-only values. A fallback UTC timestamp is used only for `date: auto`.
pub fn encode_png(
    pixmap: sk::Pixmap,
    info: &DocumentInfo,
    options: &RenderOptions<Complete>,
) -> Result<Vec<u8>, png::EncodingError> {
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, pixmap.width(), pixmap.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);

        let mut writer = encoder.write_header()?;
        for chunk in png_text_chunks(info, options.timestamp) {
            writer.write_text_chunk(&chunk)?;
        }
        writer.write_image_data(&pixmap.take_demultiplied())?;
        writer.finish()?;
    }
    Ok(buf)
}

/// Build PNG `iTXt` chunks from document metadata.
///
/// See <https://www.w3.org/TR/png-3/#11textinfo>.
fn png_text_chunks(
    info: &DocumentInfo,
    timestamp: Option<Datetime>,
) -> Vec<png::text_metadata::ITXtChunk> {
    let date = match info.date {
        Smart::Custom(date) => date,
        Smart::Auto => timestamp,
    };

    let language = info.locale.custom().map(Locale::rfc_3066);
    let chunk = |keyword: &str, text: &str| {
        let text = if text.contains('\0') {
            text.replace('\0', "\u{fffd}")
        } else {
            text.to_owned()
        };
        let mut chunk = png::text_metadata::ITXtChunk::new(keyword, text);
        if let Some(language) = &language {
            chunk.language_tag = language.to_string();
        }
        chunk
    };

    let mut chunks = Vec::new();
    if let Some(title) = &info.title {
        chunks.push(chunk("Title", title));
    }
    for author in &info.author {
        chunks.push(chunk("Author", author));
    }
    if let Some(description) = &info.description {
        chunks.push(chunk("Description", description));
    }
    let timestamp = match date {
        Some(Datetime::Date(date)) => Some(date.midnight().assume_utc()),
        Some(Datetime::Datetime(date)) => Some(date.assume_utc()),
        _ => None,
    };

    if let Some(timestamp) = timestamp.and_then(|date| date.format(&Rfc3339).ok()) {
        chunks.push(chunk("Creation Time", &timestamp));
    }
    if !chunks.is_empty() {
        chunks
            .push(chunk("Software", &format!("Typst {}", typst_utils::version().raw())));
    }
    chunks
}

/// Settings for raster image export.
#[derive(Debug, Default, Clone, Eq, PartialEq, Hash)]
pub struct RenderOptions<F: Fields = Partial> {
    /// By default, rendered pages are bounded to the page size. In some
    /// circumstances, such as when preparing documents for print, it may be
    /// desirable to include content beyond these bounds to account for bleed
    /// margins. This field allows expanding the rendered area to include such
    /// bleed.
    pub render_bleed: bool,
    /// Fallback UTC timestamp for PNG documents with an automatic date.
    pub timestamp: Option<Datetime>,
    /// Format options that override the defaults set by the document.
    pub format: PngFormatOptions<F>,
}

impl RenderOptions {
    /// Resolves the final options given those set by the document.
    pub fn resolve(&self, doc: &PngFormatOptions) -> RenderOptions<Complete> {
        RenderOptions {
            render_bleed: self.render_bleed,
            timestamp: self.timestamp,
            format: self.format.resolve(doc),
        }
    }
}

/// Additional metadata carried through the rendering process.
#[derive(Default, Copy, Clone)]
struct State<'a> {
    /// The transform of the current item.
    transform: sk::Transform,
    /// The transform of the first hard frame in the hierarchy.
    container_transform: sk::Transform,
    /// The mask of the current item.
    mask: Option<&'a sk::Mask>,
    /// The pixel per point ratio.
    pixel_per_pt: f32,
    /// The size of the first hard frame in the hierarchy.
    size: Size,
}

impl<'a> State<'a> {
    fn new(size: Size, transform: sk::Transform, pixel_per_pt: f32) -> Self {
        Self {
            size,
            transform,
            container_transform: transform,
            pixel_per_pt,
            ..Default::default()
        }
    }

    /// Pre translate the current item's transform.
    fn pre_translate(self, pos: Point) -> Self {
        Self {
            transform: self.transform.pre_translate(pos.x.to_pt_f32(), pos.y.to_pt_f32()),
            ..self
        }
    }

    fn pre_scale(self, scale: Axes<Abs>) -> Self {
        Self {
            transform: self.transform.pre_scale(scale.x.to_pt_f32(), scale.y.to_pt_f32()),
            ..self
        }
    }

    /// Pre concat the current item's transform.
    fn pre_concat(self, transform: sk::Transform) -> Self {
        Self {
            transform: self.transform.pre_concat(transform),
            ..self
        }
    }

    /// Sets the current mask.
    ///
    /// If no mask is provided, the parent mask is used.
    fn with_mask(self, mask: Option<&'a sk::Mask>) -> State<'a> {
        State { mask: mask.or(self.mask), ..self }
    }

    /// Sets the size of the first hard frame in the hierarchy.
    fn with_size(self, size: Size) -> Self {
        Self { size, ..self }
    }

    /// Pre concat the container's transform.
    fn pre_concat_container(self, transform: sk::Transform) -> Self {
        Self {
            container_transform: self.container_transform.pre_concat(transform),
            ..self
        }
    }
}

/// Render a frame into the canvas.
fn render_frame(canvas: &mut sk::Pixmap, state: State, frame: &Frame) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                render_group(canvas, state, *pos, group);
            }
            FrameItem::Text(text) => {
                text::render_text(canvas, state.pre_translate(*pos), text);
            }
            FrameItem::Shape(shape, _) => {
                shape::render_shape(canvas, state.pre_translate(*pos), shape);
            }
            FrameItem::Image(image, size, _) => {
                image::render_image(canvas, state.pre_translate(*pos), image, *size);
            }
            FrameItem::Link(_, _) => {}
            FrameItem::Tag(_) => {}
        }
    }
}

/// Render a group frame with optional transform and clipping into the canvas.
fn render_group(canvas: &mut sk::Pixmap, state: State, pos: Point, group: &GroupItem) {
    let sk_transform = to_sk_transform(&group.transform);
    let state = match group.frame.kind() {
        FrameKind::Soft => state.pre_translate(pos).pre_concat(sk_transform),
        FrameKind::Hard => state
            .pre_translate(pos)
            .pre_concat(sk_transform)
            .pre_concat_container(
                state
                    .transform
                    .post_concat(state.container_transform.invert().unwrap()),
            )
            .pre_concat_container(to_sk_transform(&Transform::translate(pos.x, pos.y)))
            .pre_concat_container(sk_transform)
            .with_size(group.frame.size()),
    };

    let mut mask = state.mask;
    let storage;
    if let Some(clip_curve) = group.clip.as_ref()
        && let Some(path) = shape::convert_curve(clip_curve)
            .and_then(|path| path.transform(state.transform))
    {
        if let Some(mask) = mask {
            let mut mask = mask.clone();
            mask.intersect_path(
                &path,
                sk::FillRule::default(),
                true,
                sk::Transform::default(),
            );
            storage = mask;
        } else {
            let pxw = canvas.width();
            let pxh = canvas.height();
            let Some(mut mask) = sk::Mask::new(pxw, pxh) else {
                // Fails if clipping rect is empty. In that case we just
                // clip everything by returning.
                return;
            };

            mask.fill_path(
                &path,
                sk::FillRule::default(),
                true,
                sk::Transform::default(),
            );
            storage = mask;
        }

        mask = Some(&storage);
    }

    render_frame(canvas, state.with_mask(mask), &group.frame);
}

fn to_sk_transform(transform: &Transform) -> sk::Transform {
    let Transform { sx, ky, kx, sy, tx, ty } = *transform;
    sk::Transform::from_row(
        sx.get_f32(),
        ky.get_f32(),
        kx.get_f32(),
        sy.get_f32(),
        tx.to_pt_f32(),
        ty.to_pt_f32(),
    )
}
