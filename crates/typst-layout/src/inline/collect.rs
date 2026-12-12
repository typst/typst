use smallvec::SmallVec;
use typst_library::diag::warning;
use typst_library::foundations::{Packed, Resolve};
use typst_library::introspection::{Location, SplitLocator, Tag, TagElem};
use typst_library::layout::{
    Abs, BoxElem, Dir, Fr, Frame, HElem, InlineElem, InlineItem, Sizing, Spacing,
};
use typst_library::model::{LinkElem, LinkMarker, Linkage};
use typst_library::routines::Pair;
use typst_library::text::{
    DecoMarker, Decoration, LinebreakElem, LocatedDeco, SmartQuoteElem, SmartQuoter,
    SmartQuotes, SpaceElem, TextElem, is_default_ignorable,
};
use typst_syntax::Span;
use typst_utils::Numeric;

use super::*;
use crate::modifiers::inline_layout_and_modify;

// The characters by which spacing, inline content and pins are replaced in the
// full text.
const SPACING_REPLACE: &str = " "; // Space
const OBJ_REPLACE: &str = "\u{FFFC}"; // Object Replacement Character

// Unicode BiDi control characters.
const LTR_EMBEDDING: &str = "\u{202A}";
const RTL_EMBEDDING: &str = "\u{202B}";
const POP_EMBEDDING: &str = "\u{202C}";
const LTR_ISOLATE: &str = "\u{2066}";
const POP_ISOLATE: &str = "\u{2069}";

/// A prepared item in a inline layout.
#[derive(Debug)]
pub enum Item<'a> {
    /// A shaped text run with consistent style and direction.
    Text(ShapedText<'a>),
    /// Absolute spacing between other items, and whether it is weak.
    Absolute(Abs, bool),
    /// Spacing produced by paragraph geometry, such as a first-line or
    /// hanging indent.
    Indent(Abs),
    /// Fractional spacing between other items.
    Fractional(Fr, Option<(&'a Packed<BoxElem>, Locator<'a>, StyleChain<'a>)>),
    /// Layouted inline-level content.
    Frame(Frame),
    /// A tag.
    Tag(&'a Tag),
    /// An item that is invisible and needs to be skipped, e.g. a Unicode
    /// isolate.
    Skip(&'static str),
    /// An event for a secondary effect on the paragraph, such as a link start
    /// or end.
    Event(Event<'a>),
}

impl<'a> Item<'a> {
    /// If this a text item, return it.
    pub fn text(&self) -> Option<&ShapedText<'a>> {
        match self {
            Self::Text(shaped) => Some(shaped),
            _ => None,
        }
    }

    /// If this a text item, return it mutably.
    pub fn text_mut(&mut self) -> Option<&mut ShapedText<'a>> {
        match self {
            Self::Text(shaped) => Some(shaped),
            _ => None,
        }
    }

    /// Whether this item can be skipped for the purposes of finding a leading
    /// or trailing item.
    pub fn is_skippable(&self) -> bool {
        match self {
            Self::Text(text) => text.glyphs.is_empty(),
            Self::Indent(_) => true,
            Self::Tag(_) | Self::Event(_) => true,
            Self::Skip(_) => true,
            _ => false,
        }
    }

    /// Return the textual representation of this item: Either just itself (for
    /// a text item) or a replacement string (for any other item).
    pub fn textual(&self) -> &str {
        match self {
            Self::Text(shaped) => shaped.text,
            Self::Absolute(_, _) | Self::Indent(_) | Self::Fractional(_, _) => {
                SPACING_REPLACE
            }
            Self::Frame(_) => OBJ_REPLACE,
            Self::Tag(_) | Self::Event(_) => "",
            Self::Skip(s) => s,
        }
    }

    /// The text length of the item.
    pub fn textual_len(&self) -> usize {
        self.textual().len()
    }

    /// The natural layouted width of the item.
    pub fn natural_width(&self) -> Abs {
        match self {
            Self::Text(shaped) => shaped.width(),
            Self::Absolute(v, _) | Self::Indent(v) => *v,
            Self::Frame(frame) => frame.width(),
            Self::Fractional(_, _) | Self::Tag(_) | Self::Event(_) => Abs::zero(),
            Self::Skip(_) => Abs::zero(),
        }
    }
}

/// A delimiter of an inline effect applied by some element in a paragraph. It
/// is triggered by a change in the stylechain, that either creates or ends the
/// effect. Links are the most typical example: text spanned by a link should be
/// made clickable, so changes in the style chain that add and remove a link to
/// the current text are detected and represented as start / end link events so
/// that inline layout can apply the link.
#[derive(Debug)]
pub enum Event<'a> {
    /// The start of the event, indicates the following items are affected by
    /// it.
    Start(&'a EventData),
    /// The end of the event, indicates the following items are no longer
    /// affected by it.
    End(&'a EventData),
}

// TODO(decos): Clippy complains about this being too big. We can either silence
// it, or use Arcs like with Linkage.
/// The inline event's data, including what is necessary to render it based on
/// text styles.
#[derive(Debug, PartialEq)]
pub enum EventData {
    /// An event indicating the following text should be (start)/should not be
    /// (end) clickable with a given link.
    Link(Arc<Linkage>),
    /// An event adding or removing a decoration to a segment of text, such as
    /// an underline.
    Deco(Location, Decoration, deco::DecoData),
}

impl EventData {
    fn location(&self) -> Location {
        match self {
            Self::Link(link) => link.origin,
            Self::Deco(loc, ..) => *loc,
        }
    }
}

/// An item or not-yet shaped text. We can't shape text until we have collected
/// all items because only then we can compute BiDi, and we need to split shape
/// runs at level boundaries.
#[derive(Debug)]
pub enum Segment<'a> {
    /// One or multiple collapsed text children. Stores how long the segment is
    /// (in bytes of the full text string).
    Text(usize, StyleChain<'a>),
    /// An already prepared item.
    Item(Item<'a>),
}

impl Segment<'_> {
    /// The text length of the item.
    pub fn textual_len(&self) -> usize {
        match self {
            Self::Text(len, _) => *len,
            Self::Item(item) => item.textual_len(),
        }
    }
}

/// Data resulting from the collection phase of inline layout.
pub struct CollectedData<'a> {
    pub text: String,
    pub initial_events: Vec<&'a EventData>,
    pub segments: Vec<Segment<'a>>,
    pub spans: SpanMapper,
}

/// Collects all text into one string and a collection of segments that
/// correspond to pieces of that string. This also performs string-level
/// preprocessing like case transformations.
///
/// Additionally, returns a list of events (such as links) that started before
/// the current paragraph.
#[typst_macros::time]
pub fn collect<'e, 'a: 'e>(
    children: &[Pair<'a>],
    event_arena: &'e typed_arena::Arena<EventData>,
    engine: &mut Engine<'_>,
    locator: &mut SplitLocator<'a>,
    config: &Config,
    region: Size,
) -> SourceResult<CollectedData<'e>> {
    let mut collector = Collector::new(2 + children.len());
    let mut quoter = SmartQuoter::new();

    if !config.first_line_indent.is_zero() {
        collector.push_item(Item::Indent(config.first_line_indent));
        collector.spans.push(1, Span::detached());
    }

    if !config.hanging_indent.is_zero() {
        collector.push_item(Item::Indent(-config.hanging_indent));
        collector.spans.push(1, Span::detached());
    }

    let mut events = EventCollectionState {
        shared_link: config.link.clone(),
        shared_decos: config.decos.clone().unwrap_or_default(),
        ..EventCollectionState::default()
    };

    for &(child, styles) in children {
        let prev_len = collector.full.len();

        if child.is::<SpaceElem>() {
            collector.push_text(" ", styles);
        } else if let Some(elem) = child.to_packed::<TextElem>() {
            collector.build_text(styles, |full| {
                let dir = styles.resolve(TextElem::dir);
                if dir != config.dir {
                    // Insert "Explicit Directional Embedding".
                    match dir {
                        Dir::LTR => full.push_str(LTR_EMBEDDING),
                        Dir::RTL => full.push_str(RTL_EMBEDDING),
                        _ => {}
                    }
                }

                if let Some(case) = styles.get(TextElem::case) {
                    full.push_str(&case.apply(&elem.text));
                } else {
                    full.push_str(&elem.text);
                }

                if dir != config.dir {
                    // Insert "Pop Directional Formatting".
                    full.push_str(POP_EMBEDDING);
                }
            });
        } else if let Some(elem) = child.to_packed::<HElem>() {
            if elem.amount.is_zero() {
                continue;
            }

            collector.push_item(match elem.amount {
                Spacing::Fr(fr) => Item::Fractional(fr, None),
                Spacing::Rel(rel) => Item::Absolute(
                    rel.resolve(styles).relative_to(region.x),
                    elem.weak.get(styles),
                ),
            });
        } else if let Some(elem) = child.to_packed::<LinebreakElem>() {
            collector.push_text(
                if elem.justify.get(styles) { "\u{2028}" } else { "\n" },
                styles,
            );
        } else if let Some(elem) = child.to_packed::<SmartQuoteElem>() {
            let double = elem.double.get(styles);
            if elem.enabled.get(styles) {
                let quotes = SmartQuotes::get(
                    elem.quotes.get_ref(styles),
                    styles.get(TextElem::lang),
                    styles.get(TextElem::region),
                    elem.alternative.get(styles),
                );
                let before =
                    collector.full.chars().rev().find(|&c| !is_default_ignorable(c));
                let quote = quoter.quote(before, &quotes, double);
                collector.push_text(quote, styles);
            } else {
                collector.push_text(SmartQuotes::fallback(double), styles);
            }
        } else if let Some(elem) = child.to_packed::<InlineElem>() {
            collector.push_item(Item::Skip(LTR_ISOLATE));

            let loc = locator.next(&elem.span());
            let items = inline_layout_and_modify(styles, |styles| {
                elem.layout(engine, loc, styles, region)
            })?;

            for item in items {
                match item {
                    InlineItem::Space(space, weak) => {
                        collector.push_item(Item::Absolute(space, weak));
                    }
                    InlineItem::Frame(mut frame) => {
                        apply_shift(&engine.world, &mut frame, styles);
                        collector.push_item(Item::Frame(frame));
                    }
                }
            }

            collector.push_item(Item::Skip(POP_ISOLATE));
        } else if let Some(elem) = child.to_packed::<BoxElem>() {
            let loc = locator.next(&elem.span());
            if let Sizing::Fr(v) = elem.width.get(styles) {
                collector.push_item(Item::Fractional(v, Some((elem, loc, styles))));
            } else {
                let mut frame = inline_layout_and_modify(styles, |styles| {
                    layout_box(elem, engine, loc, styles, region)
                })?;

                apply_shift(&engine.world, &mut frame, styles);
                collector.push_item(Item::Frame(frame));
            }
        } else if let Some(elem) = child.to_packed::<TagElem>() {
            // Push tag before a corresponding start event, and after an end
            // event, so that PDF tags can be generated with correct nesting.
            match &elem.tag {
                Tag::Start(content, _) => {
                    // Push the start tag BEFORE the start event, so the event
                    // pair is nested within the tag pair.
                    collector.push_item(Item::Tag(&elem.tag));

                    if let Some(link_marker) = content.to_packed::<LinkMarker>()
                        && !styles.get(HideElem::hidden)
                    {
                        let location = elem.tag.location();
                        let dest = link_marker.dest.clone();
                        let link = Arc::new(Linkage::new(location, dest));
                        let link = event_arena.alloc(EventData::Link(link));
                        collector.push_event(Event::Start(link));
                        events.active.push(link);

                        // If a link spanning the entire paragraph starts within
                        // it, don't apply it twice.
                        events.shared_link.take_if(|l| l.origin == location);
                    } else if let Some(deco_marker) = content.to_packed::<DecoMarker>()
                        && !styles.get(HideElem::hidden)
                    {
                        let location = elem.tag.location();
                        let font = retrieve_font(&engine.world, styles).1.unwrap();
                        let size = styles.resolve(TextElem::size);
                        let fill = styles.get_cloned(TextElem::fill);
                        let shift = styles.resolve(TextElem::baseline);
                        let data = deco::init_decos(
                            &deco_marker.deco,
                            &font,
                            shift,
                            size,
                            &fill,
                        );

                        let deco = event_arena.alloc(EventData::Deco(
                            location,
                            // TODO(decos): consider using arc to not clone?
                            deco_marker.deco.clone(),
                            data,
                        ));

                        collector.push_event(Event::Start(deco));
                        events.active.push(deco);

                        // Structure of 'shared_decos':
                        // `[
                        //      outer par 1, outer par 2,
                        //      | this par 1, this par 2
                        // ]`
                        // We basically search for position "|".
                        if let Some(shared_pos) =
                            events.shared_decos.iter().position(|d| d.origin == location)
                        {
                            // Deco starts inside the paragraph, so don't apply
                            // it separately unnecessarily, as we already pushed
                            // an event for it.
                            //
                            // Use `swap_remove` for efficiency as, logically,
                            // all decoration markers from this point onwards
                            // should be in this paragraph, so they will all be
                            // removed, and therefore ordering doesn't matter
                            // from this index onwards.
                            events.shared_decos.swap_remove(shared_pos);
                        }
                    }
                }
                Tag::End(location, _, _) => {
                    if let Some(event) =
                        events.active.pop_if(|l| l.location() == *location)
                    {
                        collector.push_event(Event::End(event));

                    // An end tag doesn't contain a link's destination - in
                    // fact, we can't even know if this is ending a link or some
                    // other element.
                    //
                    // So, instead, check for changes in the style chain before
                    // and after this end tag.
                    //
                    // The link style is already reverted at the end tag, so we
                    // compare with the previous link style. If it changed,
                    // it means this tag was ending a link marker element.
                    } else if let Some(prev_styles) = events.prev_styles {
                        if let Some(link) = prev_styles.get_ref(LinkElem::current)
                            && link.origin == *location
                            && !styles.get(HideElem::hidden)
                        {
                            let link = event_arena.alloc(EventData::Link(link.clone()));
                            events.initial.push(link);
                            collector.push_event(Event::End(link));
                        } else if let Some(prev_styles) = events.prev_styles
                            // TODO(decos): maybe use some arcs to avoid
                            // cloning...
                            && let Some([.., deco]) = prev_styles.get_cloned(TextElem::deco).as_deref()
                            && deco.origin == *location
                            && !styles.get(HideElem::hidden)
                        {
                            let data = deco::init_decos(
                                &deco.deco,
                                &config.font,
                                config.shift,
                                config.font_size,
                                &config.fill,
                            );

                            let deco = event_arena.alloc(EventData::Deco(
                                deco.origin,
                                deco.deco.clone(),
                                data,
                            ));
                            events.initial.push(deco);
                            collector.push_event(Event::End(deco));
                        }
                    }

                    // Push the end tag AFTER the end event, so the event pair
                    // is nested within the tag pair.
                    collector.push_item(Item::Tag(&elem.tag));
                }
            }
        } else {
            // Non-paragraph inline layout should never trigger this since it
            // only won't be triggered if we see any non-inline content.
            engine.sink.warn(warning!(
                child.span(),
                "{} may not occur inside of a paragraph and was ignored",
                child.func().name(),
            ));
        }

        events.prev_styles = Some(styles);

        let len = collector.full.len() - prev_len;
        collector.spans.push(len, child.span());
    }

    // End events that started in the current paragraph before ending events
    // that started in the previous paragraph to maintain the correct order in
    // the stack. Reverse as they are in the order of the start events.
    for event in events.active.iter().rev() {
        collector.push_event(Event::End(event));
    }

    if !config.hidden {
        // Render flow-level link, if the paragraph was not hidden.
        if let Some(link) = events.shared_link
            && !config.hidden
        {
            let link = event_arena.alloc(EventData::Link(link.clone()));
            events.initial.push(link);
            collector.push_event(Event::End(link));
        }

        // Render decos from previous paragraphs, if the paragraph was not
        // hidden. Reverse the order so that the generated end events are pushed
        // in reverse compared to the (initial) start events. (The initial
        // events will be in the incorrect order, but that is more easily fixed
        // later.)
        for deco in events.shared_decos.into_iter().rev() {
            // TODO(decos): this uses deco information from the beginning of the
            // paragraph...
            let data = deco::init_decos(
                &deco.deco,
                &config.font,
                config.shift,
                config.font_size,
                &config.fill,
            );
            let deco =
                event_arena.alloc(EventData::Deco(deco.origin, deco.deco.clone(), data));
            events.initial.push(deco);
            collector.push_event(Event::End(deco));
        }
    }

    // Initial start events are pushed as unmatched end tags are found, so they
    // must be reversed to be correct.
    events.initial.reverse();

    // Note that we return the `initial` events vector directly instead of
    // prepending it to segments as that is a potentially much more costly
    // operation, whereas we can just have lines treat those events as events
    // that started in a previous line (even though they didn't, the effect is
    // the same: they didn't start in the current line).
    Ok(CollectedData {
        text: collector.full,
        initial_events: events.initial,
        segments: collector.segments,
        spans: collector.spans,
    })
}

/// Collects segments.
struct Collector<'a> {
    full: String,
    segments: Vec<Segment<'a>>,
    spans: SpanMapper,
}

impl<'a> Collector<'a> {
    fn new(capacity: usize) -> Self {
        Self {
            full: String::new(),
            segments: Vec::with_capacity(capacity),
            spans: SpanMapper::new(),
        }
    }

    fn push_text(&mut self, text: &str, styles: StyleChain<'a>) {
        self.build_text(styles, |full| full.push_str(text));
    }

    fn build_text<F>(&mut self, styles: StyleChain<'a>, f: F)
    where
        F: FnOnce(&mut String),
    {
        let prev = self.full.len();
        f(&mut self.full);
        let segment_len = self.full.len() - prev;

        // Merge adjacent text segments with the same styles.
        if let Some(Segment::Text(last_len, last_styles)) = self.segments.last_mut()
            && *last_styles == styles
        {
            *last_len += segment_len;
            return;
        }

        self.segments.push(Segment::Text(segment_len, styles));
    }

    fn push_item(&mut self, item: Item<'a>) {
        match (self.segments.last_mut(), &item) {
            // Merge adjacent weak spacing by taking the maximum.
            (
                Some(Segment::Item(Item::Absolute(prev_amount, true))),
                Item::Absolute(amount, true),
            ) => {
                *prev_amount = (*prev_amount).max(*amount);
            }

            _ => {
                self.full.push_str(item.textual());
                self.segments.push(Segment::Item(item));
            }
        }
    }

    fn push_event(&mut self, event: Event<'a>) {
        self.segments.push(Segment::Item(Item::Event(event)));
    }
}

/// State for turning link start/end tags into matched events.
#[derive(Default)]
struct EventCollectionState<'c> {
    /// Link events with no matching start tag, carried over from previous
    /// paragraphs.
    initial: Vec<&'c EventData>,
    /// Paragraph-wide link, according to the flow layouter. Normally, this link
    /// is applied at the very end of the paragraph (this is then set to
    /// `None`), unless the whole paragraph is a `#link[...]`, in which case we
    /// must not apply it again.
    shared_link: Option<Arc<Linkage>>,
    /// Decorations from previous paragraphs. Any decorations that end inside
    /// this paragraph are removed from this array, similarly to links.
    shared_decos: SmallVec<[LocatedDeco; 1]>,
    /// The styles active in the previously collected item. Used to detect
    /// changes in styles to generate events, such as links.
    prev_styles: Option<StyleChain<'c>>,
    /// Events with currently unclosed marker tags.
    active: Vec<&'c EventData>,
}

/// Maps byte offsets back to spans.
#[derive(Default)]
pub struct SpanMapper(Vec<(usize, Span)>);

impl SpanMapper {
    /// Create a new span mapper.
    pub fn new() -> Self {
        Self::default()
    }

    /// Push a span for a segment with the given length.
    pub fn push(&mut self, len: usize, span: Span) {
        self.0.push((len, span));
    }

    /// Determine the span at the given byte offset.
    ///
    /// May return a detached span.
    pub fn span_at(&self, offset: usize) -> (Span, u16) {
        let mut cursor = 0;
        for &(len, span) in &self.0 {
            if (cursor..cursor + len).contains(&offset) {
                return (span, u16::try_from(offset - cursor).unwrap_or(0));
            }
            cursor += len;
        }
        (Span::detached(), 0)
    }
}
