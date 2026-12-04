#[path = "box.rs"]
mod box_;
mod collect;
mod deco;
mod drop_cap;
mod finalize;
mod line;
mod linebreak;
mod prepare;
mod ruby;
mod shape;
mod shaping;

use std::sync::Arc;

use crate::inline::collect::CollectedData;

pub use self::box_::layout_box;
pub use self::linebreak::LineEnd;
pub use self::prepare::{Tofu, warn_tofus};
pub use self::ruby::layout_ruby;
pub use self::shaping::{SharedShapingContext, create_shape_plan, get_font_and_covers};

use comemo::{Track, Tracked, TrackedMut};
use typst_library::diag::SourceResult;
use typst_library::engine::{Engine, Route, Sink, Traced};
use typst_library::foundations::{Packed, Smart, StyleChain};
use typst_library::introspection::{
    Introspector, Locator, LocatorLink, SplitLocator, TagElem,
};
use typst_library::layout::{
    Abs, AlignElem, Dir, FixedAlignment, Fragment, Frame, HideElem, Size,
};
use typst_library::model::{
    EnumElem, FirstLineIndent, JustificationLimits, Linebreaks, LinkElem, Linkage,
    ListElem, ParElem, ParLine, ParLineMarker, TermsElem,
};
use typst_library::routines::{Arenas, Pair, RealizationKind};
use typst_library::text::{Costs, DropCapElem, Lang, TextElem};
use typst_library::{Library, World};
use typst_utils::{LazyHash, Numeric, Protected, SliceExt};

use self::collect::{Event, Item, Segment, SpanMapper, collect};
use self::deco::decorate;
use self::drop_cap::DropCap;
use self::finalize::finalize;
use self::line::{Line, apply_shift, commit, line};
use self::linebreak::{Breakpoint, is_mandatory_break, linebreak};
use self::prepare::{Preparation, prepare};
use self::shape::{LineInsets, ParShape};
use self::shaping::{ShapedGlyph, ShapedText, cjk_punct_style, shape_range};

/// Range of a substring of text.
type Range = std::ops::Range<usize>;

/// How the flow wants a paragraph's lines laid out, in addition to the
/// paragraph's own shape.
#[derive(Debug, Default, Clone, PartialEq, Hash)]
pub struct ParRequest {
    /// How far each line must keep clear of the region's left and right edges,
    /// by line index. Lines past the end of the list keep clear of nothing.
    pub insets: Vec<Gap>,
    /// Where the first lines end. These lines keep their breaks and only the
    /// text after them is broken into lines anew.
    pub frozen: Vec<LineEnd>,
}

/// Space that a line must keep clear of at the left and right edges of its
/// region.
#[derive(Debug, Default, Copy, Clone, PartialEq, Hash)]
pub struct Gap {
    /// The space at the left edge.
    pub left: Abs,
    /// The space at the right edge.
    pub right: Abs,
}

impl Gap {
    /// Whether no space must be kept clear.
    pub fn is_zero(self) -> bool {
        self.left.is_zero() && self.right.is_zero()
    }
}

/// A paragraph laid out into lines.
#[derive(Debug, Clone)]
pub struct ParLines {
    /// The frame of each line.
    pub frames: Vec<Frame>,
    /// Where each line ends.
    pub ends: Vec<LineEnd>,
    /// The area that the paragraph's drop cap covers, if it has one.
    pub overhang: Option<Overhang>,
}

/// The area that a drop cap covers, measured from the top of the paragraph's
/// first line.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Overhang {
    /// How far the drop cap reaches down from the top of the first line.
    pub bottom: Abs,
    /// The space below the drop cap that content below it keeps clear of, as
    /// far as the top of a line below the drop cap's last line.
    pub clearance: Abs,
    /// The space the drop cap and its gap take at the edges of the region.
    pub gap: Gap,
}

/// Layouts the paragraph.
#[expect(clippy::too_many_arguments)]
pub fn layout_par(
    elem: &Packed<ParElem>,
    engine: &mut Engine,
    locator: Locator,
    styles: StyleChain,
    region: Size,
    expand: bool,
    situation: ParSituation,
    request: &ParRequest,
) -> SourceResult<ParLines> {
    layout_par_impl(
        elem,
        engine.world,
        engine.library,
        engine.introspector.into_raw(),
        engine.traced,
        TrackedMut::reborrow_mut(&mut engine.sink),
        engine.route.track(),
        locator.track(),
        styles,
        region,
        (expand, situation),
        request,
    )
}

/// The internal, memoized implementation of `layout_par`.
#[comemo::memoize]
#[expect(clippy::too_many_arguments)]
fn layout_par_impl(
    elem: &Packed<ParElem>,
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    locator: Tracked<Locator>,
    styles: StyleChain,
    region: Size,
    options: (bool, ParSituation),
    request: &ParRequest,
) -> SourceResult<ParLines> {
    let (expand, situation) = options;
    let introspector = Protected::from_raw(introspector);
    let link = LocatorLink::new(locator);
    let mut locator = Locator::link(&link).split();
    let mut engine = Engine {
        library,
        world,
        introspector,
        traced,
        sink,
        route: Route::extend(route),
    };

    let arenas = Arenas::default();
    let children = (engine.library.routines.realize)(
        RealizationKind::Par,
        &mut engine,
        &mut locator,
        &arenas,
        &elem.body,
        styles,
    )?;

    layout_inline_impl(
        &mut engine,
        &children,
        &mut locator,
        styles,
        region,
        expand,
        Some(situation),
        &ConfigBase {
            justify: elem.justify.get(styles),
            linebreaks: elem.linebreaks.get(styles),
            first_line_indent: elem.first_line_indent.get(styles),
            hanging_indent: elem.hanging_indent.resolve(styles),
        },
        request,
    )
}

/// Lays out realized content with inline layout.
pub fn layout_inline<'a>(
    engine: &mut Engine,
    children: &[Pair<'a>],
    locator: &mut SplitLocator<'a>,
    shared: StyleChain<'a>,
    region: Size,
    expand: bool,
) -> SourceResult<Fragment> {
    layout_inline_lines(
        engine,
        children,
        locator,
        shared,
        region,
        expand,
        &ParRequest::default(),
    )
    .map(|lines| Fragment::frames(lines.frames))
}

/// Lays out realized content with inline layout, for the given request.
pub fn layout_inline_lines<'a>(
    engine: &mut Engine,
    children: &[Pair<'a>],
    locator: &mut SplitLocator<'a>,
    shared: StyleChain<'a>,
    region: Size,
    expand: bool,
    request: &ParRequest,
) -> SourceResult<ParLines> {
    layout_inline_impl(
        engine,
        children,
        locator,
        shared,
        region,
        expand,
        None,
        &ConfigBase {
            justify: shared.get(ParElem::justify),
            linebreaks: shared.get(ParElem::linebreaks),
            first_line_indent: shared.get(ParElem::first_line_indent),
            hanging_indent: shared.resolve(ParElem::hanging_indent),
        },
        request,
    )
}

/// The internal implementation of [`layout_inline`].
#[expect(clippy::too_many_arguments)]
fn layout_inline_impl<'a>(
    engine: &mut Engine,
    children: &[Pair<'a>],
    locator: &mut SplitLocator<'a>,
    shared: StyleChain<'a>,
    region: Size,
    expand: bool,
    par: Option<ParSituation>,
    base: &ConfigBase,
    request: &ParRequest,
) -> SourceResult<ParLines> {
    // Prepare configuration that is shared across the whole inline layout.
    let drop_cap_elem = drop_cap(children, par);
    let config = configuration(base, children, shared, par, drop_cap_elem.is_some());

    // Lay out the drop cap first since it determines the paragraph's shape.
    let drop_cap = match drop_cap_elem {
        Some((elem, styles)) => {
            let locator = locator.next(&elem.span());
            Some(DropCap::layout(engine, elem, locator, styles, shared, region)?)
        }
        None => None,
    };

    // Collect all text into one string for BiDi analysis.
    let CollectedData { text, initial_events, segments, spans } =
        collect(children, engine, locator, &config, region)?;

    // Perform BiDi analysis and performs some preparation steps before we
    // proceed to line breaking.
    let p = prepare(engine, &config, &text, initial_events, segments, spans)?;

    // Determine how far each line is inset.
    let shape = shape(&config, drop_cap.as_ref(), &request.insets);

    // Break the text into lines.
    let lines = linebreak(engine, &p, &shape, region.x, &request.frozen);

    // Turn the selected lines into frames.
    finalize(engine, &p, &lines, &shape, drop_cap, region, expand, locator)
}

/// The drop cap that starts a paragraph, if any.
fn drop_cap<'a>(
    children: &[Pair<'a>],
    par: Option<ParSituation>,
) -> Option<(&'a Packed<DropCapElem>, StyleChain<'a>)> {
    par?;
    let &(child, styles) = children.iter().find(|(child, _)| !child.is::<TagElem>())?;
    Some((child.to_packed::<DropCapElem>()?, styles))
}

/// Determine the paragraph's shape: its own, plus the space its lines must
/// keep clear at the region's edges.
fn shape(config: &Config, drop_cap: Option<&DropCap>, gaps: &[Gap]) -> ParShape {
    let mut shape = ParShape::default();
    if !config.hanging_indent.is_zero() {
        shape.leading.push(LineInsets::default());
        shape.rest.start = config.hanging_indent;
    }
    if let Some(cap) = drop_cap {
        let insets = LineInsets { start: cap.inset, end: Abs::zero() };
        shape.leading = vec![insets; cap.lines];
    }
    if gaps.is_empty() {
        return shape;
    }

    let count = shape.leading.len().max(gaps.len());
    let leading = (0..count)
        .map(|i| {
            let own = shape.line(i);
            let gap = gaps.get(i).copied().unwrap_or_default();
            let (start, end) = match config.dir {
                Dir::RTL => (gap.right, gap.left),
                _ => (gap.left, gap.right),
            };
            LineInsets { start: own.start + start, end: own.end + end }
        })
        .collect();
    ParShape { leading, rest: shape.rest }
}

/// Determine the inline layout's configuration.
fn configuration(
    base: &ConfigBase,
    children: &[Pair],
    shared: StyleChain,
    situation: Option<ParSituation>,
    drop_cap: bool,
) -> Config {
    let justify = base.justify;
    let font_size = shared.resolve(TextElem::size);
    let dir = shared.resolve(TextElem::dir);
    let link = shared.get_cloned(LinkElem::current);
    let hidden = shared.get(HideElem::hidden);

    Config {
        justify,
        justification_limits: shared.get(ParElem::justification_limits),
        linebreaks: base.linebreaks.unwrap_or_else(|| {
            if justify { Linebreaks::Optimized } else { Linebreaks::Simple }
        }),
        first_line_indent: {
            let amount = base.first_line_indent.amount();
            let all = base.first_line_indent.all();
            if !amount.is_zero()
                && !drop_cap
                && match situation {
                    // First-line indent for the first paragraph after a list
                    // bullet just looks bad.
                    Some(ParSituation::First) => all && !in_list(shared),
                    Some(ParSituation::Consecutive) => true,
                    Some(ParSituation::Other) => all,
                    None => false,
                }
                && shared.resolve(AlignElem::alignment).x == dir.start().into()
            {
                amount.at(font_size)
            } else {
                Abs::zero()
            }
        },
        drop_cap,
        hanging_indent: if situation.is_some() {
            base.hanging_indent
        } else {
            Abs::zero()
        },
        numbering_marker: shared.get_cloned(ParLine::numbering).map(|numbering| {
            Packed::new(ParLineMarker::new(
                numbering,
                shared.get(ParLine::number_align),
                shared.get(ParLine::number_margin),
                // Delay resolving the number clearance until line numbers are
                // laid out to avoid inconsistent spacing depending on varying
                // font size.
                shared.get(ParLine::number_clearance),
            ))
        }),
        align: shared.get(AlignElem::alignment).fix(dir).x,
        font_size,
        dir,
        hyphenate: shared_get(children, shared, |s| s.get(TextElem::hyphenate))
            .map(|uniform| uniform.unwrap_or(justify)),
        lang: shared_get(children, shared, |s| s.get(TextElem::lang)),
        fallback: shared.get(TextElem::fallback),
        cjk_latin_spacing: shared.get(TextElem::cjk_latin_spacing).is_auto(),
        costs: shared.get(TextElem::costs),
        link,
        hidden,
    }
}

/// Distinguishes between a few different kinds of paragraphs.
///
/// In the form `Option<ParSituation>`, `None` implies that we are creating an
/// inline layout that isn't a semantic paragraph.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ParSituation {
    /// The paragraph is the first child in the flow (i.e. in the container or
    /// page run) or right after a column break. For such paragraphs, we may
    /// want to avoid applying first line indent (depending on configuration).
    First,
    /// The paragraph follows another paragraph.
    Consecutive,
    /// Any other kind of paragraph.
    Other,
}

/// Raw values from a `ParElem` or style chain. Used to initialize a [`Config`].
struct ConfigBase {
    justify: bool,
    linebreaks: Smart<Linebreaks>,
    first_line_indent: FirstLineIndent,
    hanging_indent: Abs,
}

/// Shared configuration for the whole inline layout.
struct Config {
    /// Whether to justify text.
    justify: bool,
    /// Settings for justification.
    justification_limits: JustificationLimits,
    /// How to determine line breaks.
    linebreaks: Linebreaks,
    /// The indent the first line of a paragraph should have.
    first_line_indent: Abs,
    /// Whether the paragraph starts with a drop cap.
    drop_cap: bool,
    /// The indent that all but the first line of a paragraph should have.
    hanging_indent: Abs,
    /// Configuration for line numbering.
    numbering_marker: Option<Packed<ParLineMarker>>,
    /// The resolved horizontal alignment.
    align: FixedAlignment,
    /// The text size.
    font_size: Abs,
    /// The dominant direction.
    dir: Dir,
    /// A uniform hyphenation setting (only `Some(_)` if it's the same for all
    /// children, otherwise `None`).
    hyphenate: Option<bool>,
    /// The text language (only `Some(_)` if it's the same for all
    /// children, otherwise `None`).
    lang: Option<Lang>,
    /// Whether font fallback is enabled.
    fallback: bool,
    /// Whether to add spacing between CJK and Latin characters.
    cjk_latin_spacing: bool,
    /// Costs for various layout decisions.
    costs: Costs,
    /// A link that is active throughout the whole paragraph, if any.
    link: Option<Arc<Linkage>>,
    /// Whether `#hide` is active for the whole paragraph.
    ///
    /// This is needed to decide whether links should be rendered, regardless of
    /// the paragraph's visual contents.
    hidden: bool,
}

/// Get a style property, but only if it is the same for all of the children.
fn shared_get<T: PartialEq>(
    children: &[Pair],
    styles: StyleChain<'_>,
    getter: fn(StyleChain) -> T,
) -> Option<T> {
    let value = getter(styles);
    children
        .group_by_key(|&(_, s)| s)
        .all(|(s, _)| getter(s) == value)
        .then_some(value)
}

/// Whether we have a list ancestor.
///
/// When we support some kind of more general ancestry mechanism, this can
/// become more elegant.
fn in_list(styles: StyleChain) -> bool {
    styles.get(ListElem::depth).0 > 0
        || !styles.get_cloned(EnumElem::parents).is_empty()
        || styles.get(TermsElem::within)
}
