use std::fmt::{self, Debug, Formatter};
use std::ops::{Deref, DerefMut};

use ecow::EcoVec;
use typst_library::engine::Engine;
use typst_library::introspection::{SplitLocator, Tag, TagFlags};
use typst_library::layout::{
    Abs, Axes, Dir, Em, Fr, Frame, FrameItem, FrameKind, Point, Transform,
};
use typst_library::model::ParLineMarker;
use typst_library::text::{
    BottomEdge, BottomEdgeMetric, Decoration, FontInstance, Lang, TextElem, TopEdge,
    TopEdgeMetric, families, variant,
};
use typst_utils::Numeric;

use super::*;
use crate::inline::collect::EventData;
use crate::inline::linebreak::Trim;
use crate::inline::shaping::{Adjustability, ShapedGlyph};
use crate::modifiers::{
    FrameModifiers, FrameModify, FrameModifyText, inline_layout_and_modify,
};

const SHY: char = '\u{ad}';
const HYPHEN: char = '-';
const EN_DASH: char = '–';
const EM_DASH: char = '—';
const LINE_SEPARATOR: char = '\u{2028}'; // We use LS to distinguish justified breaks.

/// A layouted line, consisting of a sequence of layouted inline items that are
/// mostly borrowed from the preparation phase. This type enables you to measure
/// the size of a line in a range before committing to building the line's
/// frame.
///
/// At most two inline items must be created individually for this line: The
/// first and last one since they may be broken apart by the start or end of the
/// line, respectively. But even those can partially reuse previous results when
/// the break index is safe-to-break per rustybuzz.
pub struct Line<'a> {
    /// The items the line is made of.
    pub items: Items<'a>,
    /// The exact natural width of the line.
    pub width: Abs,
    /// Whether the line should be justified.
    pub justify: bool,
    /// Whether the line ends with a hyphen or dash, either naturally or through
    /// hyphenation.
    pub dash: Option<Dash>,
}

impl Line<'_> {
    /// Create an empty line.
    pub fn empty() -> Self {
        Self {
            items: Items::new(),
            width: Abs::zero(),
            justify: false,
            dash: None,
        }
    }

    /// How many glyphs are in the text where we can insert additional
    /// space when encountering underfull lines.
    pub fn justifiables(&self) -> usize {
        let mut count = 0;
        for shaped in self.items.iter().filter_map(Item::text) {
            count += shaped.justifiables();
        }

        // CJK character at line end should not be adjusted.
        if self
            .items
            .trailing_text()
            .map(|s| s.cjk_justifiable_at_last())
            .unwrap_or(false)
        {
            count -= 1;
        }

        count
    }

    /// How much the line can stretch.
    pub fn stretchability(&self) -> Abs {
        self.items
            .iter()
            .filter_map(Item::text)
            .map(|s| s.stretchability())
            .sum()
    }

    /// How much the line can shrink.
    pub fn shrinkability(&self) -> Abs {
        self.items
            .iter()
            .filter_map(Item::text)
            .map(|s| s.shrinkability())
            .sum()
    }

    /// Whether the line has items with negative width.
    pub fn has_negative_width_items(&self) -> bool {
        self.items.iter().any(|item| match item {
            Item::Absolute(amount, _) | Item::Indent(amount) => *amount < Abs::zero(),
            Item::Frame(frame) => frame.width() < Abs::zero(),
            _ => false,
        })
    }

    /// The sum of fractions in the line.
    pub fn fr(&self) -> Fr {
        self.items
            .iter()
            .filter_map(|item| match item {
                Item::Fractional(fr, _) => Some(*fr),
                _ => None,
            })
            .sum()
    }
}

/// A dash at the end of a line.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Dash {
    /// A soft hyphen added to break a word.
    Soft,
    /// A regular hyphen, present in a compound word, e.g. beija-flor.
    Hard,
    /// Another kind of dash. Only relevant for cost computation.
    Other,
}

/// Create a line which spans the given range.
pub fn line<'a>(
    engine: &Engine,
    p: &'a Preparation,
    range: Range,
    breakpoint: Breakpoint,
    pred: Option<&Line<'a>>,
) -> Line<'a> {
    // The line's full text.
    let full = &p.text[range.clone()];

    // Whether the line is justified.
    let justify = full.ends_with(LINE_SEPARATOR)
        || (p.config.justify && breakpoint != Breakpoint::Mandatory);

    // Process dashes.
    let dash = if breakpoint.is_hyphen() || full.ends_with(SHY) {
        Some(Dash::Soft)
    } else if full.ends_with(HYPHEN) {
        Some(Dash::Hard)
    } else if full.ends_with([EN_DASH, EM_DASH]) {
        Some(Dash::Other)
    } else {
        None
    };

    // Trim the line at the end, if necessary for this breakpoint.
    let trim = breakpoint.trim(range.start, full);

    // Collect the items for the line.
    let mut items = Items::new();

    collect_items(&mut items, engine, p, range, &trim);

    // Add a hyphen at the line start, if a previous dash should be repeated.
    if let Some(pred) = pred
        && pred.dash == Some(Dash::Hard)
        && let Some(pred_text) = pred.items.trailing_text()
        && should_repeat_hyphen(pred_text.lang, full)
        && let Some((base_idx, base)) = items.leading_text_indexed()
        && let Some(hyphen) =
            ShapedText::hyphen(engine, p.config.fallback, base, trim.shaping, false)
    {
        items.prepend(Item::Text(hyphen), base_idx.before());
    }

    // Add a hyphen at the line end, if we ended on a soft hyphen.
    if dash == Some(Dash::Soft)
        && let Some((base_idx, base)) = items.trailing_text_indexed()
        && let Some(hyphen) =
            ShapedText::hyphen(engine, p.config.fallback, base, trim.shaping, true)
    {
        items.push(Item::Text(hyphen), base_idx.after());
    }

    // Ensure that there is no weak spacing at the start and end of the line.
    trim_weak_spacing(&mut items);

    // Deal with glyph tracking at the end of the line.
    adjust_glyph_tracking_at_line_end(&mut items);

    // Deal with CJ characters at line boundaries.
    adjust_cj_at_line_start(p, &mut items);
    adjust_cj_at_line_end(p, &mut items);

    // Deal with stretchability of glyphs at the end of the line.
    adjust_glyph_stretch_at_line_end(p, &mut items);

    // Compute the line's width.
    let width = items.iter().map(Item::natural_width).sum();

    Line { items, width, justify, dash }
}

/// Collects / reshapes all items for the line with the given `range`.
///
/// The `trim` defines an end position to which text items are trimmed. For
/// example, the `range` may span "hello\n", but the `trim` specifies that the
/// linebreak is trimmed.
///
/// We do not factor the `trim` directly into the `range` because we still want
/// to keep non-text items after the trim (e.g. tags).
fn collect_items<'a>(
    items: &mut Items<'a>,
    engine: &Engine,
    p: &'a Preparation,
    range: Range,
    trim: &Trim,
) {
    let mut fallback = None;

    // Collect the items for each consecutively ordered run.
    reorder(p, range.clone(), |subrange, rtl| {
        let from = items.len();
        collect_range(engine, p, subrange, trim, items, &mut fallback);
        if rtl {
            items.reorder(from);
        }
    });

    // Add fallback text to expand the line height, if necessary.
    if !items.iter().any(|item| matches!(item, Item::Text(_)))
        && let Some((idx, fallback)) = fallback
    {
        items.push(fallback, idx);
    }
}

/// Trims weak spacing from the start and end of the line.
fn trim_weak_spacing(items: &mut Items) {
    // Trim weak spacing at the start of the line.
    let prefix = items
        .iter()
        .take_while(|item| matches!(item, Item::Absolute(_, true)))
        .count();
    if prefix > 0 {
        items.drain(..prefix);
    }

    // Trim weak spacing at the end of the line.
    while matches!(items.iter().next_back(), Some(Item::Absolute(_, true))) {
        items.pop();
    }
}

/// Calls `f` for the BiDi-reordered ranges of a line.
fn reorder<F>(p: &Preparation, range: Range, mut f: F)
where
    F: FnMut(Range, bool),
{
    // If there is nothing bidirectional going on, skip reordering.
    let Some(bidi) = &p.bidi else {
        f(range, p.config.dir == Dir::RTL);
        return;
    };

    // The bidi crate panics for empty lines.
    if range.is_empty() {
        f(range, p.config.dir == Dir::RTL);
        return;
    }

    // Find the paragraph that contains the line.
    let para = bidi
        .paragraphs
        .iter()
        .find(|para| para.range.contains(&range.start))
        .unwrap();

    // Compute the reordered ranges in visual order (left to right).
    let (levels, runs) = bidi.visual_runs(para, range.clone());

    // Call `f` for each run.
    for run in runs {
        let rtl = levels[run.start].is_rtl();
        f(run, rtl);
    }
}

/// Collects / reshapes all items for the given `subrange` with continuous
/// direction.
fn collect_range<'a>(
    engine: &Engine,
    p: &'a Preparation,
    range: Range,
    trim: &Trim,
    items: &mut Items<'a>,
    fallback: &mut Option<(LogicalIndex, ItemEntry<'a>)>,
) {
    for (i, (subrange, item)) in p.slice(range.clone()) {
        let idx = LogicalIndex::from_item_index(i);

        // All non-text items are just kept, they can't be split.
        let Item::Text(shaped) = item else {
            items.push(item, idx);
            continue;
        };

        // The intersection range of the item, the subrange, and the line's
        // trimming.
        let sliced = range.start.max(subrange.start)
            ..range.end.min(subrange.end).min(trim.shaping);

        // Whether the item is split by the line.
        let split = subrange.start < sliced.start || sliced.end < subrange.end;

        if sliced.is_empty() {
            // When there is no text, still keep this as a fallback item, which
            // we can use to force a non-zero line-height when the line doesn't
            // contain any other text.
            *fallback = Some((idx, ItemEntry::from(Item::Text(shaped.empty()))));
            continue;
        }

        let mut item: ItemEntry = if split {
            // When the item is split in half, reshape it.
            let reshaped = shaped.reshape(engine, sliced);
            Item::Text(reshaped).into()
        } else {
            // When the item is fully contained, just keep it.
            item.into()
        };

        // Trim end-of-line whitespace glyphs.
        if trim.layout < range.end {
            let shaped = item.text_mut().unwrap();
            // Make sure not to trim glyphs that have overlapping ranges, for
            // example due to zero width spaces included in the cluster.
            // Otherwise these glyphs would protrude into the margin.
            shaped.glyphs.trim(|glyph| glyph.range.start >= trim.layout);
        }

        items.push(item, idx);
    }
}

/// Remove stretchability from the last glyph in the line to avoid trailing
/// space after a glyph due to glyph-level justification.
fn adjust_glyph_stretch_at_line_end(p: &Preparation, items: &mut Items) {
    let glyph_limits = &p.config.justification_limits.tracking();
    if glyph_limits.min.is_zero() && glyph_limits.max.is_zero() {
        return;
    }

    // This is not perfect (ignores clusters and is not particularly fast), but
    // it is good enough for now. The adjustability handling in general needs a
    // cleanup.
    let Some(shaped) = items.trailing_text_mut() else { return };
    let Some(glyph) = shaped.glyphs.to_mut().last_mut() else { return };
    glyph.adjustability = Adjustability::default();
}

/// Add spacing around punctuation marks for CJ glyphs at the line start.
///
/// See Requirements for Chinese Text Layout, Section 3.1.6.3 Compression of
/// punctuation marks at line start or line end.
fn adjust_cj_at_line_start(p: &Preparation, items: &mut Items) {
    let Some(shaped) = items.leading_text_mut() else { return };
    let Some(glyph) = shaped.glyphs.first() else { return };

    if glyph.is_cjk_right_aligned_punctuation() {
        // If the first glyph is a CJK punctuation, we want to
        // shrink it.
        let glyph = shaped.glyphs.to_mut().first_mut().unwrap();
        let shrink = glyph.shrinkability().0;
        glyph.shrink_left(shrink);
    } else if p.config.cjk_latin_spacing
        && glyph.is_cj_script()
        && glyph.x_offset > Em::zero()
    {
        // If the first glyph is a CJK character adjusted by
        // [`add_cjk_latin_spacing`], restore the original width.
        let glyph = shaped.glyphs.to_mut().first_mut().unwrap();
        let shrink = glyph.x_offset;
        glyph.x_advance -= shrink;
        glyph.x_offset = Em::zero();
        glyph.adjustability.shrinkability.0 = Em::zero();
    }
}

/// Add spacing around punctuation marks for CJ glyphs at the line end.
///
/// See Requirements for Chinese Text Layout, Section 3.1.6.3 Compression of
/// punctuation marks at line start or line end.
fn adjust_cj_at_line_end(p: &Preparation, items: &mut Items) {
    let Some(shaped) = items.trailing_text_mut() else { return };
    let Some(glyph) = shaped.glyphs.last() else { return };

    // Deal with CJK punctuation at line ends.
    let style = cjk_punct_style(shaped.lang, shaped.region);

    if glyph.is_cjk_left_aligned_punctuation(style) {
        // If the last glyph is a CJK punctuation, we want to
        // shrink it.
        let shrink = glyph.shrinkability().1;
        let punct = shaped.glyphs.to_mut().last_mut().unwrap();
        punct.shrink_right(shrink);
    } else if p.config.cjk_latin_spacing
        && glyph.is_cj_script()
        && (glyph.x_advance - glyph.x_offset) > Em::one()
    {
        // If the last glyph is a CJK character adjusted by
        // [`add_cjk_latin_spacing`], restore the original width.
        let shrink = glyph.x_advance - glyph.x_offset - Em::one();
        let glyph = shaped.glyphs.to_mut().last_mut().unwrap();
        glyph.x_advance -= shrink;
        glyph.adjustability.shrinkability.1 = Em::zero();
    }
}

/// Remove tracking from the last glyph if it has been applied.
fn adjust_glyph_tracking_at_line_end(items: &mut Items) {
    let Some(shaped) = items.trailing_text_mut() else { return };
    let Some(glyph) = shaped.glyphs.last() else { return };

    if glyph.tracking_applied {
        let tracking = shaped.styles.get(TextElem::tracking);
        let glyph = shaped.glyphs.to_mut().last_mut().unwrap();
        glyph.x_advance -= Em::from_length(tracking, glyph.size);
        glyph.tracking_applied = false;
    }
}

/// Whether a hyphen should be repeated at the start of the line in the given
/// language, when the following text is the given one.
fn should_repeat_hyphen(lang: Lang, following_text: &str) -> bool {
    match lang {
        // - Lower Sorbian: see https://dolnoserbski.de/ortografija/psawidla/K3
        // - Czech: see https://prirucka.ujc.cas.cz/?id=164
        // - Croatian: see http://pravopis.hr/pravilo/spojnica/68/
        // - Polish: see https://www.ortograf.pl/zasady-pisowni/lacznik-zasady-pisowni
        // - Portuguese: see https://www2.senado.leg.br/bdsf/bitstream/handle/id/508145/000997415.pdf (Base XX)
        // - Slovak: see https://www.zones.sk/studentske-prace/gramatika/10620-pravopis-rozdelovanie-slov/
        Lang::LOWER_SORBIAN
        | Lang::CZECH
        | Lang::CROATIAN
        | Lang::POLISH
        | Lang::PORTUGUESE
        | Lang::SLOVAK => true,

        // In Spanish the hyphen is required only if the word next to hyphen is
        // not capitalized. Otherwise, the hyphen must not be repeated.
        //
        // See § 4.1.1.1.2.e on the "Ortografía de la lengua española"
        // https://www.rae.es/ortografía/como-signo-de-división-de-palabras-a-final-de-línea
        Lang::SPANISH => following_text.chars().next().is_some_and(|c| !c.is_uppercase()),

        _ => false,
    }
}

/// Apply the current baseline shift and italic compensation to a frame.
pub fn apply_shift<'a>(
    world: &Tracked<'a, dyn World + 'a>,
    frame: &mut Frame,
    styles: StyleChain,
) {
    let mut baseline = styles.resolve(TextElem::baseline);
    let mut compensation = Abs::zero();
    if let Some(scripts) = styles.get_ref(TextElem::shift_settings) {
        let (size, font_metrics) = retrieve_font(world, styles);
        let font_metrics = font_metrics.map_or(*scripts.kind.default_metrics(), |f| {
            *scripts.kind.read_metrics(f.metrics())
        });
        baseline -= scripts.shift.unwrap_or(font_metrics.vertical_offset).at(size);
        compensation += font_metrics.horizontal_offset.at(size);
    }
    frame.translate(Point::new(compensation, baseline));
}

/// Retrieve the font metrics in the given styles.
pub(super) fn retrieve_font(
    world: &Tracked<'_, dyn World + '_>,
    styles: StyleChain<'_>,
) -> (Abs, Option<FontInstance>) {
    let variant = variant(styles);
    let size = styles.resolve(TextElem::size);
    let variations = styles.get_cloned(TextElem::variations);
    let font_metrics = families(styles).find_map(|family| {
        world
            .book()
            .select(family.as_str(), variant)
            .and_then(|id| world.font(id))
            .map(|font| font.instantiate(variant, size, &variations))
    });

    (size, font_metrics)
}

/// Accumulates metrics of a link that may span multiple items.
#[derive(Debug, Default)]
struct LinkRenderInfo {
    left: Abs,
    right: Abs,
    top: Abs,
    bottom: Abs,
    text_leading: Option<Abs>,
}

/// Accumulates metrics of a decoration that may span multiple items.
#[derive(Debug, Default)]
struct LineDecoRenderInfo {
    left: Abs,
    right: Abs,
    intersections: Vec<Abs>,
}

/// Accumulates metrics of a highlight decoration.
#[derive(Debug, Default)]
struct HighlightRenderInfo {
    /// Distance of the left of the highlight from the beginning of the line.
    left: Abs,
    /// Distance of the right of the highlight from the beginning of the line.
    right: Abs,
    /// Distance of the top of the highlight upwards from the baseline.
    top: Abs,
    /// Distance of the bottom of the highlight downward from the baseline.
    bottom: Abs,
}

/// Temporary data stored while rendering an inline event's effect.
struct RenderInfo<'a> {
    /// The index of the latest frame spanned by the event among all frames.
    /// Used to check whether multiple spanned items are continuous.
    latest_index: usize,
    /// Event-specific data.
    event_info: EventRenderInfo<'a>,
}

/// Event-specific data needed to render an inline event's effect.
enum EventRenderInfo<'a> {
    Link(&'a Linkage, LinkRenderInfo),
    LineDeco(&'a Decoration, &'a deco::LineDecoData, LineDecoRenderInfo),
    Highlight(&'a Decoration, &'a deco::HighlightData, HighlightRenderInfo),
}

impl LinkRenderInfo {
    fn new(left: Abs) -> Self {
        Self { left, right: left, ..Default::default() }
    }
}

impl LineDecoRenderInfo {
    fn new(left: Abs) -> Self {
        Self { left, right: left, ..Default::default() }
    }
}

impl HighlightRenderInfo {
    fn new(left: Abs) -> Self {
        Self { left, right: left, ..Default::default() }
    }
}

/// Commit to a line and build its frame.
///
/// This will also collect start events, which are shared across lines in case
/// the event starts in a line and ends in a later one.
pub fn commit<'l>(
    engine: &mut Engine,
    p: &Preparation,
    line: &'l Line,
    width: Abs,
    full: Abs,
    locator: &mut SplitLocator<'_>,
    active_events: &mut Vec<&'l EventData>,
) -> SourceResult<Frame> {
    let mut remaining = width - line.width - p.config.hanging_indent;
    let mut offset = Abs::zero();

    // We always build the line from left to right. In an LTR paragraph, we must
    // thus add the hanging indent to the offset. In an RTL paragraph, the
    // hanging indent arises naturally due to the line width.
    if p.config.dir == Dir::LTR {
        offset += p.config.hanging_indent;
    }

    // Handle hanging punctuation to the left.
    if let Some(text) = line.items.leading_text()
        && let Some(glyph) = text.glyphs.first()
        && !text.dir.is_positive()
        && text.styles.get(TextElem::overhang)
        && (line.items.len() > 1 || text.glyphs.len() > 1)
    {
        let amount = overhang(glyph);
        offset -= amount;
        remaining += amount;
    }

    // Handle hanging punctuation to the right.
    if let Some(text) = line.items.trailing_text()
        && let Some(glyph) = text.glyphs.last()
        && text.dir.is_positive()
        && text.styles.get(TextElem::overhang)
        && (line.items.len() > 1 || text.glyphs.len() > 1)
    {
        let amount = overhang(glyph);
        remaining += amount;
    }

    // Determine how much additional space is needed. The justification_ratio is
    // for the first step justification, extra_justification is for the last
    // step. For more info on multi-step justification, see Procedures for
    // Inter- Character Space Expansion in W3C document Chinese Layout
    // Requirements.
    let fr = line.fr();
    let mut justification_ratio = 0.0;
    let mut extra_justification = Abs::zero();

    let shrinkability = line.shrinkability();
    let stretchability = line.stretchability();
    if remaining < Abs::zero() && shrinkability > Abs::zero() {
        // Attempt to reduce the length of the line, using shrinkability.
        justification_ratio = (remaining / shrinkability).max(-1.0);
        remaining = (remaining + shrinkability).min(Abs::zero());
    } else if line.justify && fr.is_zero() {
        // Attempt to increase the length of the line, using stretchability.
        if stretchability > Abs::zero() {
            justification_ratio = (remaining / stretchability).min(1.0);
            remaining = (remaining - stretchability).max(Abs::zero());
        }

        let justifiables = line.justifiables();
        if justifiables > 0 && remaining > Abs::zero() {
            // Underfull line, distribute the extra space.
            extra_justification = remaining / justifiables as f64;
            remaining = Abs::zero();
        }
    }

    let mut top = Abs::zero();
    let mut bottom = Abs::zero();

    // Build the frames and determine the height and baseline.
    let mut frames = vec![];
    let mut frame_index = 0;
    for &(idx, ref item) in line.items.iter_indexed() {
        let mut push = |offset: &mut Abs, frame: Frame, idx: LogicalIndex| {
            let width = frame.width();
            top.set_max(frame.baseline());
            bottom.set_max(frame.size().y - frame.baseline());
            frames.push((*offset, Some(frame), idx, Some(frame_index), item));
            frame_index += 1;
            *offset += width;
        };

        match &**item {
            Item::Absolute(v, _) | Item::Indent(v) => {
                offset += *v;
            }
            Item::Fractional(v, elem) => {
                let amount = v.share(fr, remaining);
                if let Some((elem, loc, styles)) = elem {
                    let region = Size::new(amount, full);
                    let mut frame = inline_layout_and_modify(*styles, |styles| {
                        layout_box(elem, engine, loc.relayout(), styles, region)
                    })?;
                    apply_shift(&engine.world, &mut frame, *styles);
                    push(&mut offset, frame, idx);
                } else {
                    offset += amount;
                }
            }
            Item::Text(shaped) => {
                let frame = shaped.build(
                    engine,
                    &p.spans,
                    justification_ratio,
                    extra_justification,
                );
                push(&mut offset, frame, idx);
            }
            Item::Frame(frame) => {
                push(&mut offset, frame.clone(), idx);
            }
            Item::Tag(tag) => {
                let mut frame = Frame::soft(Size::zero());
                frame.push(Point::zero(), FrameItem::Tag((*tag).clone()));
                frames.push((offset, Some(frame), idx, Some(frame_index), item));
                frame_index += 1;
            }
            Item::Skip(_) => {}
            Item::Event(_) => {
                // Process events later, in logical rather than visual order.
                // In addition, events don't affect visual frame indices.
                frames.push((offset, None, idx, None, item));
            }
        }
    }

    // Remaining space is distributed now.
    if !fr.is_zero() {
        remaining = Abs::zero();
    }

    let size = Size::new(width, top + bottom);
    let mut output = Frame::soft(size);
    output.set_baseline(top);

    if let Some(marker) = &p.config.numbering_marker {
        add_par_line_marker(&mut output, marker, engine, locator, top);
    }

    // Ensure that the final frame's items are in logical order rather than in
    // visual order. This is important because it affects the order of elements
    // during introspection and thus things like counters.
    frames.sort_unstable_by_key(|(_, _, idx, _, _)| *idx);

    build_output(p, active_events, remaining, top, size, frames, &mut output);

    Ok(output)
}

/// Assembles the collected frames into an output frame and applies links
/// spanning multiple items.
#[allow(clippy::type_complexity)]
fn build_output<'a>(
    p: &Preparation<'_>,
    active_events: &mut Vec<&'a EventData>,
    remaining: Abs,
    top: Abs,
    size: Axes<Abs>,
    frames: Vec<(Abs, Option<Frame>, LogicalIndex, Option<usize>, &'a ItemEntry<'_>)>,
    output: &mut Frame,
) {
    // Keep track of items spanned by each event. For links, this includes the
    // destination, whether a text was spanned, the height, the horizontal
    // offset where it starts, and the offset where it would end (after its last
    // spanned item).
    let mut event_stack: Vec<(&EventData, Option<RenderInfo>)> =
        active_events.iter().map(|&l| (l, None)).collect();

    // Highlights must go before all other items.
    let mut highlight_output = Frame::soft(size);
    highlight_output.set_baseline(top);

    // Decorations go either below or above all items.
    let mut line_deco_bg_output = Frame::soft(size);
    let mut line_deco_fg_output = Frame::soft(size);
    line_deco_bg_output.set_baseline(top);
    line_deco_fg_output.set_baseline(top);

    // Construct the line's frame.
    let align_offset = p.config.align.position(remaining);
    for (offset, frame, _, frame_index, item) in frames {
        let mut frame_width = Abs::zero();
        let mut frame_top = Abs::zero();
        let mut frame_bottom = Abs::zero();
        let x = offset + align_offset;
        let mut y = top;

        if let Some(frame) = &frame {
            // Make this information available without matching later.
            frame_width = frame.width();
            frame_top = frame.baseline();
            frame_bottom = frame.height() - frame.baseline();
            y = top - frame.baseline();
        }

        // Only process links if this frame has a visual index (in particular,
        // it's not an event).
        if let Some(frame_index) = frame_index {
            for (event_data, info) in &mut event_stack {
                let info = info.get_or_insert_with(|| {
                    let event_info = match event_data {
                        EventData::Link(link) => {
                            EventRenderInfo::Link(link, LinkRenderInfo::new(offset))
                        }

                        EventData::Deco(_, deco, deco::DecoData::Line(data)) => {
                            EventRenderInfo::LineDeco(
                                deco,
                                data,
                                LineDecoRenderInfo::new(offset),
                            )
                        }

                        EventData::Deco(_, deco, deco::DecoData::Highlight(data)) => {
                            EventRenderInfo::Highlight(
                                deco,
                                data,
                                HighlightRenderInfo::new(offset),
                            )
                        }
                    };

                    RenderInfo { latest_index: frame_index, event_info }
                });

                // Check if link items are discontinuous, i.e. if despite the
                // two being adjacent in the source code (consecutive logical
                // indices), they are not adjacent in the resulting line
                // (non-consecutive frame indices) due to RTL reordering.
                if frame_index != info.latest_index + 1
                    // Above, LTR discontinuous; and below, RTL discontinuous.
                    && frame_index + 1 != info.latest_index
                {
                    match &mut info.event_info {
                        EventRenderInfo::Link(link, info) => {
                            push_link_frame(output, link, info, p.config, remaining, top);
                            *info = LinkRenderInfo::new(offset);
                        }

                        EventRenderInfo::LineDeco(deco, data, info) => {
                            let info =
                                std::mem::replace(info, LineDecoRenderInfo::new(offset));

                            render_line_deco(
                                top,
                                &mut line_deco_bg_output,
                                &mut line_deco_fg_output,
                                align_offset,
                                deco,
                                data,
                                info,
                            );
                        }

                        EventRenderInfo::Highlight(deco, data, info) => {
                            let info =
                                std::mem::replace(info, HighlightRenderInfo::new(offset));

                            render_highlight_deco(
                                &mut highlight_output,
                                align_offset,
                                deco,
                                data,
                                info,
                                top,
                            );
                        }
                    }
                }

                info.latest_index = frame_index;
                match &mut info.event_info {
                    EventRenderInfo::Link(_, info) => {
                        // Ensure link spans at least this frame as well.
                        info.left.set_min(offset);
                        info.right.set_max(offset + frame_width);
                        info.top.set_max(frame_top);
                        info.bottom.set_max(frame_bottom);

                        if let Item::Text(text) = &**item {
                            let leading = info.text_leading.get_or_insert_default();
                            leading.set_max(text.styles.resolve(ParElem::leading));
                        }
                    }
                    EventRenderInfo::LineDeco(_, data, info) => {
                        info.left.set_min(offset);
                        info.right.set_max(offset + frame_width);

                        if let Some(frame) = &frame
                            && data.evade
                        {
                            let frame_pos = Point::with_x(x);
                            let line_y = frame.baseline() + data.offset;
                            let line = kurbo::Line::new(
                                kurbo::Point::new(
                                    (info.left + align_offset).to_raw(),
                                    line_y.to_raw(),
                                ),
                                kurbo::Point::new(
                                    (info.right + align_offset).to_raw(),
                                    line_y.to_raw(),
                                ),
                            );
                            deco::deco_intersect_frames(
                                frame,
                                line,
                                &mut info.intersections,
                                Transform::translate_point(frame_pos),
                            );
                        }
                    }
                    EventRenderInfo::Highlight(_, data, info) => {
                        info.left.set_min(offset);
                        info.right.set_max(offset + frame_width);

                        let mut top = Abs::zero();
                        let mut bottom = Abs::zero();
                        if let Item::Text(_) = &**item
                            && let Some(frame) = &frame
                            && !frame.is_empty()
                        {
                            let needs_top_bounds =
                                if let Some(calculated_top) = data.top_edge {
                                    top = calculated_top;
                                    false
                                } else {
                                    true
                                };

                            let needs_bottom_bounds =
                                if let Some(calculated_bottom) = data.bottom_edge {
                                    bottom = calculated_bottom;
                                    false
                                } else {
                                    true
                                };

                            // Bounds are not equal to frame height for text
                            // items. They are determined based on the visual
                            // height of each text glyph.
                            if needs_top_bounds || needs_bottom_bounds {
                                let (text_top, text_bottom) =
                                    deco::determine_text_frame_edges(
                                        frame,
                                        TopEdge::Metric(TopEdgeMetric::Bounds),
                                        BottomEdge::Metric(BottomEdgeMetric::Bounds),
                                    );

                                if needs_top_bounds {
                                    top = text_top;
                                }

                                if needs_bottom_bounds {
                                    bottom = text_bottom;
                                }
                            }
                        } else {
                            top = match data.top_edge {
                                Some(top) => top,
                                None => frame_top,
                            };

                            bottom = match data.bottom_edge {
                                Some(bottom) => bottom,
                                None => frame_bottom,
                            };
                        }

                        info.top.set_max(top);
                        info.bottom.set_max(bottom);
                    }
                }
            }
        }

        if let Some(frame) = frame {
            output.push_frame(Point::new(x, y), frame);
        }

        match &**item {
            Item::Event(Event::Start(event)) => {
                active_events.push(event);
                event_stack.push((event, None));
            }
            Item::Event(Event::End(event)) => {
                debug_assert_eq!(active_events.last(), Some(event));
                debug_assert_eq!(event_stack.last().map(|(l, _)| l), Some(event));

                let (_, info) = event_stack.pop().unwrap();
                // Any external events should have been handled before.
                active_events.pop().unwrap();

                match info.map(|i| i.event_info) {
                    Some(EventRenderInfo::Link(dest, link_info)) => {
                        // Place a link all the way to the end of the rightmost one.
                        // Ignore the offset of the end event itself as it might
                        // (visually) be at the start rather than the end of the
                        // link due to RTL reversal.
                        push_link_frame(
                            output, dest, &link_info, p.config, remaining, top,
                        );
                    }

                    Some(EventRenderInfo::LineDeco(deco, data, info)) => {
                        render_line_deco(
                            top,
                            &mut line_deco_bg_output,
                            &mut line_deco_fg_output,
                            align_offset,
                            deco,
                            data,
                            info,
                        );
                    }

                    Some(EventRenderInfo::Highlight(deco, data, info)) => {
                        render_highlight_deco(
                            &mut highlight_output,
                            align_offset,
                            deco,
                            data,
                            info,
                            top,
                        );
                    }

                    // Only render an event if there was at least one item within it.
                    None => {}
                }
            }
            _ => {}
        }
    }

    // Construct unfinished event-related frames (up to the latest spanned item).
    for (_, info) in event_stack {
        // Only render an event if there was at least one item within it.
        let Some(info) = info else {
            continue;
        };

        match info.event_info {
            EventRenderInfo::Link(dest, link_info) => {
                push_link_frame(output, dest, &link_info, p.config, remaining, top);
            }
            EventRenderInfo::LineDeco(deco, data, info) => {
                render_line_deco(
                    top,
                    &mut line_deco_bg_output,
                    &mut line_deco_fg_output,
                    align_offset,
                    deco,
                    data,
                    info,
                );
            }
            EventRenderInfo::Highlight(deco, data, info) => {
                render_highlight_deco(
                    &mut highlight_output,
                    align_offset,
                    deco,
                    data,
                    info,
                    top,
                );
            }
        }
    }

    // Apply background and foreground items, such as highlights and line decos.
    let mut bg_output = highlight_output;
    bg_output.push_frame(Point::zero(), line_deco_bg_output);
    output.prepend_frame(Point::zero(), bg_output);
    output.push_frame(Point::zero(), line_deco_fg_output);
}

fn render_highlight_deco(
    bg_output: &mut Frame,
    align_offset: Abs,
    deco: &Decoration,
    data: &deco::HighlightData,
    info: HighlightRenderInfo,
    top: Abs,
) {
    deco::highlight_draw(
        bg_output,
        deco,
        data,
        Point::new(info.left + align_offset, top - info.top),
        Size::new(info.right - info.left, info.top + info.bottom),
    );
}

fn render_line_deco(
    top: Abs,
    bg_output: &mut Frame,
    fg_output: &mut Frame,
    align_offset: Abs,
    deco: &Decoration,
    data: &deco::LineDecoData,
    info: LineDecoRenderInfo,
) {
    let output = if data.background { bg_output } else { fg_output };
    deco::line_deco_draw(
        Point::with_x(info.left + align_offset),
        info.right - info.left,
        output,
        top,
        deco,
        data,
        info.intersections,
    );
}

/// Adds a paragraph line marker to a paragraph line's output frame if
/// line numbering is not `None` at this point. Ensures other style properties,
/// namely number margin, number align and number clearance, are stored in the
/// marker as well.
///
/// The `top` parameter is used to ensure the marker, and thus the line's
/// number in the margin, is aligned to the line's baseline.
fn add_par_line_marker(
    output: &mut Frame,
    marker: &Packed<ParLineMarker>,
    engine: &mut Engine,
    locator: &mut SplitLocator,
    top: Abs,
) {
    // Elements in tags must have a location for introspection to work. We do
    // the work here instead of going through all of the realization process
    // just for this, given we don't need to actually place the marker as we
    // manually search for it in the frame later (when building a root flow,
    // where line numbers can be displayed), so we just need it to be in a tag
    // and to be valid (to have a location).
    let mut marker = marker.clone();
    let key = typst_utils::hash128(&marker);
    let loc = locator.next_location(engine, key, marker.span());
    marker.set_location(loc);

    // Create start and end tags through which we can search for this line's
    // marker later. The 'x' coordinate is not important, just the 'y'
    // coordinate, as that's what is used for line numbers. We will place the
    // tags among other subframes in the line such that it is aligned with the
    // line's general baseline. However, the line number will still need to
    // manually adjust its own 'y' position based on its own baseline.
    let pos = Point::with_y(top);
    let flags = TagFlags { introspectable: false, tagged: false };
    output.push(pos, FrameItem::Tag(Tag::Start(marker.pack(), flags)));
    output.push(pos, FrameItem::Tag(Tag::End(loc, key, flags)));
}

/// Prepare and push a link's frame, calculating its optimal position as well as
/// padding.
fn push_link_frame(
    output: &mut Frame,
    link: &Linkage,
    info: &LinkRenderInfo,
    config: &Config,
    remaining: Abs,
    top: Abs,
) {
    let x = info.left + config.align.position(remaining);
    let y = top - info.top;
    let width = info.right - info.left;
    let height = info.top + info.bottom;

    if width.is_zero() || height.is_zero() {
        // Only skippable items were spanned.
        return;
    }

    // Start/end grow as bounds, so this must not fail in any case.
    debug_assert!(width >= Abs::zero());

    let mut frame = Frame::new(Size::new(width, height), FrameKind::Soft);
    let modifiers = FrameModifiers::with_link(link.clone());
    if let Some(max_leading) = info.text_leading {
        frame.modify_text(&modifiers, max_leading);
    } else {
        // Don't add padding; restrict the link to the box.
        frame.modify(&modifiers);
    }

    output.push_frame(Point::new(x, y), frame);
}

/// How much a glyph should hang into the end margin.
fn overhang(glyph: &ShapedGlyph) -> Abs {
    // Note: Binary search is not currently worth it, but can be used if this
    // grows larger.
    font_overhang_table(&glyph.font)
        .iter()
        .find(|(id, _)| *id == glyph.glyph_id)
        .map_or(Abs::zero(), |&(_, factor)| factor * glyph.x_advance.at(glyph.size))
}

/// Generates a sorted table with overhang ratios indexed by glyph ID for a
/// particular font.
#[comemo::memoize]
fn font_overhang_table(font: &FontInstance) -> EcoVec<(u16, f64)> {
    let mut table = EcoVec::with_capacity(DEFAULT_OVERHANG_TABLE.len());
    for &(c, factor) in DEFAULT_OVERHANG_TABLE {
        if let Some(id) = font.ttf().glyph_index(c) {
            table.push((id.0, factor));
        }
    }
    table.make_mut().sort_unstable_by_key(|(id, _)| *id);
    table
}

/// How much a character should hang into the end margin.
///
/// For more discussion, see:
/// <https://recoveringphysicist.com/21/>
const DEFAULT_OVERHANG_TABLE: &[(char, f64)] = &[
    // Dashes.
    ('–', 0.2),
    ('—', 0.2),
    ('-', 0.55),
    ('\u{ad}', 0.55),
    // Punctuation.
    ('.', 0.8),
    (',', 0.8),
    (';', 0.3),
    (':', 0.3),
    // Arabic
    ('\u{60C}', 0.4),
    ('\u{6D4}', 0.4),
];

/// A collection of owned or borrowed inline items.
pub struct Items<'a>(Vec<(LogicalIndex, ItemEntry<'a>)>);

impl<'a> Items<'a> {
    /// Create empty items.
    pub fn new() -> Self {
        Self(vec![])
    }

    /// Push a new item.
    pub fn push(&mut self, entry: impl Into<ItemEntry<'a>>, idx: LogicalIndex) {
        self.0.push((idx, entry.into()));
    }

    /// Insert a new item at the start of the line.
    pub fn prepend(&mut self, entry: impl Into<ItemEntry<'a>>, idx: LogicalIndex) {
        self.0.insert(0, (idx, entry.into()));
    }

    /// Iterate over the items.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Item<'a>> {
        self.0.iter().map(|(_, item)| &**item)
    }

    /// Iterate over the items with the indices that define their logical order.
    /// See the docs above `logical_item_idx` for more details.
    ///
    /// Note that this is different from `.iter().enumerate()` which would
    /// provide the indices in visual order!
    pub fn iter_indexed(
        &self,
    ) -> impl DoubleEndedIterator<Item = &(LogicalIndex, ItemEntry<'a>)> {
        self.0.iter()
    }

    /// Access the first unskippable item, if it is text.
    pub fn leading_text(&self) -> Option<&ShapedText<'a>> {
        self.iter().find(|item| !item.is_skippable())?.text()
    }

    /// Access the first unskippable item alongside its index, if it is text.
    pub fn leading_text_indexed(&self) -> Option<(LogicalIndex, &ShapedText<'a>)> {
        let (idx, item) = self.0.iter().find(|(_, item)| !item.is_skippable())?;
        let text = item.text()?;
        Some((*idx, text))
    }

    /// Access the first unskippable item mutably, if it is text.
    pub fn leading_text_mut(&mut self) -> Option<&mut ShapedText<'a>> {
        let (_, item) = self.0.iter_mut().find(|(_, item)| !item.is_skippable())?;
        item.text_mut()
    }

    /// Access the last unskippable item, if it is text.
    pub fn trailing_text(&self) -> Option<&ShapedText<'a>> {
        self.iter().rev().find(|item| !item.is_skippable())?.text()
    }

    /// Access the last unskippable item alongside its index, if it is text.
    pub fn trailing_text_indexed(&self) -> Option<(LogicalIndex, &ShapedText<'a>)> {
        let (idx, item) = self.0.iter().rev().find(|(_, item)| !item.is_skippable())?;
        let text = item.text()?;
        Some((*idx, text))
    }

    /// Access the last unskippable item mutably, if it is text.
    pub fn trailing_text_mut(&mut self) -> Option<&mut ShapedText<'a>> {
        let (_, item) = self.0.iter_mut().rev().find(|(_, item)| !item.is_skippable())?;
        item.text_mut()
    }

    /// Reorder the items starting at the given index to RTL.
    pub fn reorder(&mut self, from: usize) {
        self.0[from..].reverse();
    }
}

impl<'a> Deref for Items<'a> {
    type Target = Vec<(LogicalIndex, ItemEntry<'a>)>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Items<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Debug for Items<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(&self.0).finish()
    }
}

/// We use indices to remember the logical (as opposed to visual) order of
/// items. During line building, the items are stored in visual (BiDi-reordered)
/// order. When committing to a line and building its frame, we sort by logical
/// index.
///
/// - Special layout-generated items have custom indices that ensure correct
///   ordering w.r.t. to each other and normal elements, listed below.
/// - Normal items have their position in `p.items` plus the number of special
///   reserved prefix indices.
///
/// Logical indices must be unique within a line because we use an unstable
/// sort.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct LogicalIndex(usize);

impl LogicalIndex {
    /// Create a logical index from the index of an item in the [`p.items`](Preparation::items).
    const fn from_item_index(i: usize) -> Self {
        // This won't overflow because the `idx` comes from a vector which is
        // limited to `isize::MAX` elements.
        // Create indices in a way that there is always a space before the
        // first, between two and (most likely) after the last one. This allows
        // generating logical indices for soft hyphens. One space is enough
        // because there is at most a single leading and trailing item
        // before/after the first/last text item in the line.
        Self(2 * i + 1)
    }

    /// Create a new logical index directly before this one.
    ///
    /// Should only be called on a "real" logical index, not one that was
    /// created using [`Self::before`] or [`Self::after`], because there is only
    /// room for a single additional logical index between two items.
    const fn before(self) -> Self {
        Self(
            self.0
                .checked_sub(1)
                .expect("can't create logical index before this one"),
        )
    }

    /// Create a new logical index directly after this one.
    ///
    /// Should only be called on a "real" logical index, not one that was
    /// created using [`Self::before`] or [`Self::after`], because there is only
    /// room for a single additional logical index between two items.
    const fn after(self) -> Self {
        Self(
            self.0
                .checked_add(1)
                .expect("can't create logical index after this one"),
        )
    }
}

/// A reference to or a boxed item.
///
/// This is conceptually similar to a [`Cow<'a, Item<'a>>`][std::borrow::Cow],
/// but we box owned items since an [`Item`] is much bigger than
/// a box.
pub enum ItemEntry<'a> {
    Ref(&'a Item<'a>),
    Box(Box<Item<'a>>),
}

impl<'a> ItemEntry<'a> {
    fn text_mut(&mut self) -> Option<&mut ShapedText<'a>> {
        match self {
            Self::Ref(item) => {
                let text = item.text()?;
                *self = Self::Box(Box::new(Item::Text(text.clone())));
                match self {
                    Self::Box(item) => item.text_mut(),
                    Self::Ref(_) => unreachable!(),
                }
            }
            Self::Box(item) => item.text_mut(),
        }
    }
}

impl<'a> Deref for ItemEntry<'a> {
    type Target = Item<'a>;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Ref(item) => item,
            Self::Box(item) => item,
        }
    }
}

impl Debug for ItemEntry<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

impl<'a> From<&'a Item<'a>> for ItemEntry<'a> {
    fn from(item: &'a Item<'a>) -> Self {
        Self::Ref(item)
    }
}

impl<'a> From<Item<'a>> for ItemEntry<'a> {
    fn from(item: Item<'a>) -> Self {
        Self::Box(Box::new(item))
    }
}
