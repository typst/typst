//! Rendering of Typst documents into SVG images.

mod format;
mod image;
mod paint;
mod path;
mod shape;
mod text;
mod write;

pub use self::format::{FORMAT, SvgFormat, SvgFormatOptions};
pub use self::image::{WebImage, convert_image_scaling};

use std::hash::Hash;

use comemo::Tracked;
use ecow::EcoString;
use indexmap::IndexMap;
use rustc_hash::FxBuildHasher;
use typst_layout::{Page, PagedDocument};
use typst_library::format::{Complete, Fields, Partial};
use typst_library::foundations::{Datetime, Smart};
use typst_library::layout::{
    Abs, Frame, FrameItem, FrameKind, GroupItem, Point, Ratio, Sides, Size, Transform,
};
use typst_library::model::{Destination, Document, DocumentInfo, LateLinkResolver};
use typst_library::text::Locale;
use typst_library::visualize::{Geometry, Gradient, Tiling};
use xmlwriter::XmlWriter;

use crate::paint::{GradientRef, SVGSubGradient, TilingRef};
use crate::text::RenderedGlyph;
use crate::write::{SvgDisplay, SvgElem, SvgTransform, SvgUrl, SvgWrite};

/// Export a frame into an SVG file.
#[typst_macros::time(name = "svg")]
pub fn svg(page: &Page, info: &DocumentInfo, opts: &SvgOptions<Complete>) -> String {
    let (size, ts) = page_bleed(page, opts);

    let mut renderer = SVGRenderer::new();
    let mut xml = XmlWriter::new(xml_options(opts.format.pretty.v));
    let mut svg = svg_header(&mut xml, size);
    write_metadata(&mut svg, info, opts.timestamp);

    let state = State::new(size);
    renderer.render_page(&mut svg, &state, ts, page);
    renderer.finalize(svg);
    xml.end_document()
}

/// Export a page into an SVG file as part of a bundle.
///
/// Takes additional `anchor` locations that will be serialized as linkable
/// points. This enables other documents in the bundle to link into the
/// resulting SVG. Also takes a `link_resolver` for resolving cross-document
/// links.
#[typst_macros::time(name = "svg in bundle")]
pub fn svg_in_bundle(
    page: &Page,
    info: &DocumentInfo,
    opts: &SvgOptions<Complete>,
    anchors: &[(Point, EcoString)],
    link_resolver: Tracked<LateLinkResolver>,
) -> String {
    let (size, ts) = page_bleed(page, opts);

    let mut renderer = SVGRenderer::with_options(Some(link_resolver));
    let mut xml = XmlWriter::new(xml_options(opts.format.pretty.v));
    let mut svg = svg_header(&mut xml, size);
    write_metadata(&mut svg, info, opts.timestamp);

    let state = State::new(size);
    renderer.render_page(&mut svg, &state, ts, page);

    for (pos, id) in anchors {
        renderer.render_anchor(&mut svg, *pos, id);
    }

    renderer.finalize(svg);
    xml.end_document()
}

/// Export a frame into an SVG suitable for embedding into HTML.
///
/// Takes additional `anchor` locations that will be serialized as linkable
/// points. This enables other documents in the bundle to link into the
/// resulting SVG. Also takes a `link_resolver` for resolving links between the
/// frame and remaining document.
#[typst_macros::time(name = "svg in html")]
pub fn svg_in_html(
    frame: &Frame,
    text_size: Abs,
    pretty: bool,
    id: Option<&str>,
    styles: &str,
    anchors: &[(Point, EcoString)],
    link_resolver: Tracked<LateLinkResolver>,
) -> String {
    let mut renderer = SVGRenderer::with_options(Some(link_resolver));
    let mut xml = XmlWriter::new(xml_options(pretty));
    let mut svg = svg_header_with_custom_attrs(&mut xml, frame.size(), |svg| {
        if let Some(id) = id {
            svg.attr("id", id);
        }
        svg.attr_with("style", |attr| {
            // TODO: Maybe make this a little more elegant?
            attr.push_str("overflow: visible; width: ");
            attr.push_num(frame.width() / text_size);
            attr.push_str("em; height: ");
            attr.push_num(frame.height() / text_size);
            attr.push_str("em;");
            if !styles.is_empty() {
                attr.push_str(" ");
                attr.push_str(styles);
            }
        });
    });

    let state = State::new(frame.size());
    renderer.render_frame(&mut svg, &state, frame);

    for (pos, id) in anchors {
        renderer.render_anchor(&mut svg, *pos, id);
    }

    renderer.finalize(svg);
    xml.end_document()
}

/// Export a document with potentially multiple pages into a single SVG file.
///
/// The gap will be added between the individual pages.
pub fn svg_merged(document: &PagedDocument, opts: &SvgOptions, gap: Abs) -> String {
    let opts = opts.resolve(document.options().get::<SvgFormat>());
    let num_gaps = document.pages().len().saturating_sub(1) as f64;
    let mut size = Size::new(Abs::zero(), num_gaps * gap);
    for page in document.pages() {
        let (page_size, _ts) = page_bleed(page, &opts);
        size.x.set_max(page_size.x);
        size.y += page_size.y;
    }

    let mut renderer = SVGRenderer::new();
    let mut xml = XmlWriter::new(xml_options(opts.format.pretty.v));
    let mut svg = svg_header(&mut xml, size);
    write_metadata(&mut svg, document.info(), opts.timestamp);

    let mut y = Abs::zero();
    for page in document.pages() {
        let (page_size, bleed_ts) = page_bleed(page, &opts);
        let state = State::new(page_size);
        renderer.render_page(
            &mut svg,
            &state,
            Transform::translate(Abs::zero(), y).pre_concat(bleed_ts),
            page,
        );
        y += page_size.y + gap;
    }

    renderer.finalize(svg);
    xml.end_document()
}

fn page_bleed(page: &Page, opts: &SvgOptions<Complete>) -> (Size, Transform) {
    let bleed = if opts.render_bleed { page.bleed } else { Sides::default() };
    let size = page.frame.size() + bleed.sum_by_axis();
    let ts = Transform::translate(bleed.left, bleed.top);
    (size, ts)
}

fn xml_options(pretty: bool) -> xmlwriter::Options {
    xmlwriter::Options {
        use_single_quote: false,
        indent: if pretty {
            xmlwriter::Indent::Spaces(2)
        } else {
            xmlwriter::Indent::None
        },
        attributes_indent: xmlwriter::Indent::None,
    }
}

/// Settings for SVG export.
#[derive(Debug, Default, Clone, Eq, PartialEq, Hash)]
pub struct SvgOptions<F: Fields = Partial> {
    /// By default, SVG documents are bounded to the page size. In some
    /// circumstances, such as when preparing documents for print, it may be
    /// desirable to include content beyond these bounds to account for bleed
    /// margins. This field allows expanding the document area to include such
    /// bleed.
    pub render_bleed: bool,
    /// Fallback UTC timestamp for SVG documents with an automatic date.
    pub timestamp: Option<Datetime>,
    /// Format options that override the defaults set by the document.
    pub format: SvgFormatOptions<F>,
}

impl SvgOptions<Partial> {
    /// Resolves the final options given those set by the document.
    pub fn resolve(&self, doc: &SvgFormatOptions) -> SvgOptions<Complete> {
        SvgOptions {
            render_bleed: self.render_bleed,
            timestamp: self.timestamp,
            format: self.format.resolve(doc),
        }
    }
}

/// Renders one or multiple frames to an SVG file.
struct SVGRenderer<'a> {
    /// The document's introspector, if we're writing an HTML frame.
    link_resolver: Option<Tracked<'a, LateLinkResolver<'a>>>,
    /// Prepared glyphs.
    glyphs: Deduplicator<Option<RenderedGlyph>>,
    /// Clip paths are used to clip a group. A clip path is a path that defines
    /// the clipping region. The clip path is referenced by the `clip-path`
    /// attribute of the group. The clip path is in the format of `M x y L x y C
    /// x1 y1 x2 y2 x y Z`.
    clip_paths: Deduplicator<(EcoString, Transform)>,
    /// These are the actual gradients being written in the SVG file.
    /// These gradients are deduplicated because they do not contain the transform
    /// matrix, allowing them to be reused across multiple invocations.
    ///
    /// The `Ratio` is the aspect ratio of the gradient, this is used to correct
    /// the angle of the gradient.
    gradients: Deduplicator<(Gradient, Ratio)>,
    /// Deduplicated gradients with transform matrices. They use a reference
    /// (`href`) to a "source" gradient instead of being defined inline.
    /// This saves a lot of space since gradients are often reused but with
    /// different transforms. Therefore this allows us to reuse the same gradient
    /// multiple times.
    gradient_refs: Deduplicator<GradientRef>,
    /// These are the gradients that compose a conic gradient.
    conic_subgradients: Deduplicator<SVGSubGradient>,
    /// These are the actual tilings being written in the SVG file.
    /// These tilings are deduplicated because they do not contain the transform
    /// matrix, allowing them to be reused across multiple invocations.
    ///
    /// The `String` is the rendered tiling frame.
    tilings: Deduplicator<Tiling>,
    /// Deduplicated tilings with transform matrices. They use a reference
    /// (`href`) to a "source" tiling instead of being defined inline.
    /// This saves a lot of space since tilings are often reused but with
    /// different transforms. Therefore this allows us to reuse the same gradient
    /// multiple times.
    tiling_refs: Deduplicator<TilingRef>,
}

/// Contextual information for rendering.
#[derive(Copy, Clone)]
struct State {
    /// The transform of the current item.
    transform: Transform,
    /// The size of the first hard frame in the hierarchy.
    size: Size,
}

impl State {
    fn new(size: Size) -> Self {
        Self { size, transform: Transform::identity() }
    }

    /// Pre translate the current item's transform.
    fn pre_translate(self, pos: Point) -> Self {
        self.pre_concat(Transform::translate(pos.x, pos.y))
    }

    /// Pre concat the current item's transform.
    fn pre_concat(self, transform: Transform) -> Self {
        Self {
            transform: self.transform.pre_concat(transform),
            ..self
        }
    }

    /// Sets the size of the first hard frame in the hierarchy.
    fn with_size(self, size: Size) -> Self {
        Self { size, ..self }
    }

    /// Sets the current item's transform.
    fn with_transform(self, transform: Transform) -> Self {
        Self { transform, ..self }
    }
}

impl<'a> SVGRenderer<'a> {
    /// Create a new SVG renderer with empty glyph and clip path.
    fn new() -> Self {
        Self::with_options(None)
    }

    /// Create a new SVG renderer with the given configuration.
    fn with_options(link_resolver: Option<Tracked<'a, LateLinkResolver<'a>>>) -> Self {
        SVGRenderer {
            link_resolver,
            glyphs: Deduplicator::new('g'),
            clip_paths: Deduplicator::new('c'),
            gradients: Deduplicator::new('f'),
            gradient_refs: Deduplicator::new('r'),
            conic_subgradients: Deduplicator::new('s'),
            tilings: Deduplicator::new('t'),
            tiling_refs: Deduplicator::new('p'),
        }
    }

    /// Render a page with the given transform.
    fn render_page(
        &mut self,
        svg: &mut SvgElem,
        state: &State,
        ts: Transform,
        page: &Page,
    ) {
        let mut svg = svg.lazy_elem("g");
        if !ts.is_identity() {
            svg.init().attr("transform", SvgTransform(ts));
        }

        if let Some(fill) = page.fill_or_white() {
            let shape =
                Geometry::Rect(page.frame.size() + page.bleed.sum_by_axis()).filled(fill);
            let state =
                &state.pre_translate(Point { x: -page.bleed.left, y: -page.bleed.top });
            self.render_shape(svg.lazy(), state, &shape);
        }

        self.render_frame(svg.lazy(), state, &page.frame);
    }

    /// Render a frame with the given transform.
    fn render_frame(&mut self, svg: &mut SvgElem, state: &State, frame: &Frame) {
        for (pos, item) in frame.items() {
            let state = state.pre_translate(*pos);
            match item {
                FrameItem::Group(group) => self.render_group(svg, &state, group),
                FrameItem::Text(text) => self.render_text(svg, &state, text),
                FrameItem::Shape(shape, _) => self.render_shape(svg, &state, shape),
                FrameItem::Image(image, size, _) => {
                    self.render_image(svg, &state, image, size);
                }
                FrameItem::Link(link, size) => {
                    self.render_link(svg, &state, &link.dest, *size);
                }
                FrameItem::Tag(_) => {}
            }
        }
    }

    /// Render a group. If the group has `clips` set to true, a clip path will
    /// be created.
    fn render_group(&mut self, svg: &mut SvgElem, state: &State, group: &GroupItem) {
        let mut svg = svg.lazy_elem("g");

        let state = match group.frame.kind() {
            FrameKind::Soft => state.pre_concat(group.transform),
            FrameKind::Hard => {
                // Always generate a group for hard frames.
                svg.init();

                let transform = state.transform.pre_concat(group.transform);
                if !transform.is_identity() {
                    svg.init().attr("transform", SvgTransform(transform));
                }
                state
                    .with_transform(Transform::identity())
                    .with_size(group.frame.size())
            }
        };

        if let Some(label) = group.label {
            svg.init().attr("data-typst-label", label.resolve());
        }

        if let Some(clip_curve) = &group.clip {
            let id = self.clip_paths.insert_with((clip_curve, state.transform), || {
                (shape::convert_curve(clip_curve), state.transform)
            });
            svg.init().attr("clip-path", SvgUrl(id));
        }

        self.render_frame(svg.lazy(), &state, &group.frame);
    }

    /// Render a link element.
    fn render_link(
        &mut self,
        svg: &mut SvgElem,
        state: &State,
        dest: &Destination,
        size: Size,
    ) {
        let mut a = svg.elem("a");
        if !state.transform.is_identity() {
            a.attr("transform", SvgTransform(state.transform));
        }

        match dest {
            Destination::Url(url) => {
                a.attr("href", url.as_str());
                a.attr("xlink:href", url.as_str());
            }
            Destination::Position(_) => {
                // TODO: Links on the same page could be supported.
            }
            Destination::Location(loc) => {
                // TODO: Location links on the same page could also be supported
                // outside of HTML.
                if let Some(resolver) = self.link_resolver
                    && let Some(link) = resolver.resolve(*loc)
                    && let Ok(uri) = link.into_relative_uri()
                {
                    a.attr("href", &uri);
                    a.attr("xlink:href", &uri);
                }
            }
        }

        a.elem("rect")
            .attr("width", size.x.to_pt())
            .attr("height", size.y.to_pt())
            .attr("fill", "transparent")
            .attr("stroke", "none");
    }

    /// Renders a linkable point that can be used to link into an HTML frame.
    fn render_anchor(&mut self, svg: &mut SvgElem, pos: Point, id: &str) {
        svg.elem("g")
            .attr("id", id)
            .attr("transform", SvgTransform(Transform::translate(pos.x, pos.y)));
    }

    /// Finalize the SVG file. This must be called after all rendering is done.
    fn finalize(mut self, mut svg: SvgElem) {
        self.write_clip_path_defs(&mut svg);
        self.write_gradients(&mut svg);
        self.write_gradient_refs(&mut svg);
        self.write_subgradients(&mut svg);
        self.write_tilings(&mut svg);
        self.write_tiling_refs(&mut svg);
        self.write_glyph_defs(&mut svg);
    }

    /// Build the clip path definitions.
    fn write_clip_path_defs(&self, svg: &mut SvgElem) {
        if self.clip_paths.is_empty() {
            return;
        }

        let mut defs = svg.elem("defs");
        for (id, (path, transform)) in self.clip_paths.iter() {
            defs.elem("clipPath").attr("id", id).with(|svg| {
                if !transform.is_identity() {
                    svg.attr("transform", SvgTransform(*transform));
                }
                svg.elem("path").attr("d", path);
            });
        }
    }
}

/// Write SVG title and description elements, plus Dublin Core statements in
/// RDF/XML. The empty RDF subject IRI resolves to the SVG document's base IRI.
///
/// See [SVG metadata](https://www.w3.org/TR/SVG2/struct.html#MetadataElement),
/// [RDF/XML](https://www.w3.org/TR/rdf-syntax-grammar/), and
/// [DCMI Metadata Terms](https://www.dublincore.org/specifications/dublin-core/dcmi-terms/).
fn write_metadata(svg: &mut SvgElem, info: &DocumentInfo, timestamp: Option<Datetime>) {
    if let Some(title) = &info.title {
        svg.text_elem("title", title);
    }

    if let Some(description) = &info.description {
        svg.text_elem("desc", description);
    }

    let date: Option<EcoString> = metadata_date(info.date, timestamp);
    let language = info.locale.custom().map(Locale::rfc_3066);

    if info.title.is_none()
        && info.description.is_none()
        && info.author.is_empty()
        && info.keywords.is_empty()
        && date.is_none()
        && language.is_none()
    {
        return;
    }

    svg.elem("metadata").with(|metadata| {
        metadata
            .elem("rdf:RDF")
            .attr("xmlns:rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#")
            .attr("xmlns:dc", "http://purl.org/dc/elements/1.1/")
            .with(|rdf| {
                rdf.elem("rdf:Description").attr("rdf:about", "").with(|description| {
                    if let Some(title) = &info.title {
                        description.text_elem("dc:title", title);
                    }
                    if let Some(desc) = &info.description {
                        description.text_elem("dc:description", desc);
                    }
                    if !info.author.is_empty() {
                        let mut creator = description.elem("dc:creator");
                        let mut authors = creator.elem("rdf:Seq");
                        for author in &info.author {
                            authors.text_elem("rdf:li", author);
                        }
                    }
                    if !info.keywords.is_empty() {
                        let mut subject = description.elem("dc:subject");
                        let mut keywords = subject.elem("rdf:Bag");
                        for keyword in &info.keywords {
                            keywords.text_elem("rdf:li", keyword);
                        }
                    }
                    if let Some(date) = &date {
                        description.text_elem("dc:date", date);
                    }
                    if let Some(language) = &language {
                        description.text_elem("dc:language", language);
                    }
                });
            });
    });
}

/// Format the calendar date in ISO 8601, preserving the available precision.
fn metadata_date(
    date: Smart<Option<Datetime>>,
    timestamp: Option<Datetime>,
) -> Option<EcoString> {
    let (date, utc) = match date {
        Smart::Custom(date) => (date?, false),
        Smart::Auto => (timestamp?, true),
    };

    let year = date.year().filter(|year| (0..=9999).contains(year))?;
    let month = date.month()?;
    let day = date.day()?;
    if let (Some(hour), Some(minute), Some(second)) =
        (date.hour(), date.minute(), date.second())
    {
        let zone = if utc { "Z" } else { "" };
        Some(ecow::eco_format!(
            "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{zone}"
        ))
    } else {
        Some(ecow::eco_format!("{year:04}-{month:02}-{day:02}"))
    }
}

/// Write the default SVG header, including a `typst-doc` class, the
/// `viewBox` and `width` and `height` attributes.
fn svg_header(xml: &mut XmlWriter, size: Size) -> SvgElem<'_> {
    svg_header_with_custom_attrs(xml, size, |_| {})
}

/// Write the SVG header with additional attributes and standard attributes.
fn svg_header_with_custom_attrs(
    xml: &mut XmlWriter,
    size: Size,
    write_custom_attrs: impl FnOnce(&mut SvgElem),
) -> SvgElem<'_> {
    // Clamp the size of SVGs to at least one pt. resvg and probably also
    // other SVG parsers don't handle SVGs with 0 sized dimensions.
    let size = size.max(Size::splat(Abs::pt(1.0)));

    let mut svg = SvgElem::new(xml, "svg");

    write_custom_attrs(&mut svg);

    svg.attr_with("viewBox", |attr| {
        attr.push_nums([0.0, 0.0, size.x.to_pt(), size.y.to_pt()]);
    });
    svg.attr_with("width", |attr| {
        attr.push_num(size.x.to_pt());
        attr.push_str("pt");
    });
    svg.attr_with("height", |attr| {
        attr.push_num(size.y.to_pt());
        attr.push_str("pt");
    });
    svg.attr("xmlns", "http://www.w3.org/2000/svg");
    svg.attr("xmlns:xlink", "http://www.w3.org/1999/xlink");
    svg.attr("xmlns:h5", "http://www.w3.org/1999/xhtml");

    svg
}

/// Deduplicates its elements. It is used to deduplicate glyphs and clip paths.
/// The `H` is the hash type, and `T` is the value type. The `PREFIX` is the
/// prefix of the index. This is used to distinguish between glyphs and clip
/// paths.
#[derive(Debug, Default, Clone)]
struct Deduplicator<T> {
    kind: char,
    map: IndexMap<u128, T, FxBuildHasher>,
}

impl<T> Deduplicator<T> {
    fn new(kind: char) -> Self {
        Self { kind, map: IndexMap::default() }
    }

    /// Inserts a value into the vector. If the hash is already present, returns
    /// the index of the existing value and `f` will not be called. Otherwise,
    /// inserts the value and returns the id of the inserted value.
    #[must_use = "returns the id of the inserted value"]
    fn insert_with<K, F>(&mut self, key: K, f: F) -> DedupId
    where
        K: Hash,
        F: FnOnce() -> T,
    {
        self.insert_with_val(key, f).0
    }

    /// Same as [`Self::insert_with`], but it also returns a reference to the
    /// cached or inserted value.
    #[must_use]
    fn insert_with_val<K, F>(&mut self, key: K, f: F) -> (DedupId, &mut T)
    where
        K: Hash,
        F: FnOnce() -> T,
    {
        let hash = typst_utils::hash128(&key);
        let val = self.map.entry(hash).or_insert_with(f);
        (DedupId(self.kind, hash), val)
    }

    /// Iterate over the elements alongside their ids.
    fn iter(&self) -> impl Iterator<Item = (DedupId, &T)> {
        self.map.iter().map(|(hash, v)| (DedupId(self.kind, *hash), v))
    }

    /// Returns true if the deduplicator is empty.
    fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// Identifies a `<def>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
struct DedupId(char, u128);

impl SvgDisplay for DedupId {
    fn fmt(&self, f: &mut impl SvgWrite) {
        let Self(kind, hash) = *self;
        f.push_char(kind);

        let mut digits = [0; 32];
        for (i, byte) in hash.to_be_bytes().into_iter().enumerate() {
            digits[2 * i] = to_hex_digit((byte >> 4) & 0x0F);
            digits[2 * i + 1] = to_hex_digit(byte & 0x0F);
        }

        // The digits are all valid ASCII hex characters.
        let str = str::from_utf8(&digits).unwrap();
        f.push_str(str.trim_start_matches('0'));

        fn to_hex_digit(nibble: u8) -> u8 {
            match nibble {
                0..10 => b'0' + nibble,
                _ => b'A' + (nibble - 10),
            }
        }
    }
}
