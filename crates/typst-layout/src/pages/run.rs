use comemo::{Track, Tracked, TrackedMut};
use typst_library::diag::SourceResult;
use typst_library::engine::{Engine, Route, Sink, Traced};
use typst_library::foundations::{
    Content, NativeElement, Packed, Resolve, Smart, StyleChain, Styles,
};
use typst_library::introspection::{
    Counter, CounterDisplayElem, CounterKey, Introspector, Locator, LocatorLink,
    SplitLocator,
};
use typst_library::layout::{
    Abs, AlignElem, Alignment, Axes, Binding, ColumnsElem, Dir, Frame, FrameParent,
    HAlignment, Inherit, Length, OuterVAlignment, PageElem, Paper, PlaceElem,
    PlacementScope, Point, Region, Regions, Rel, Sides, Size, VAlignment,
};
use typst_library::model::{ArtifactKind, Numbering};
use typst_library::routines::Pair;
use typst_library::text::{LocalName, TextElem};
use typst_library::visualize::Paint;
use typst_library::{Library, World};
use typst_utils::{LazyHash, Numeric, Protected};

use super::notes::{MarginNote, layout_margin_notes};
use crate::find::find_in_frame;
use crate::flow::{ColumnOptions, FlowMode, layout_flow};
use crate::modifiers::layout_and_modify;

/// A mostly finished layout for one page. Needs only knowledge of its exact
/// page number to be finalized into a `Page`. (Because the margins can depend
/// on the page number.)
#[derive(Clone)]
pub struct LayoutedPage {
    pub inner: Frame,
    pub margin: Sides<Abs>,
    pub margin_two_sided: bool,
    pub bleed: Sides<Abs>,
    pub bleed_two_sided: bool,
    pub binding: Binding,
    pub header: Option<Frame>,
    pub footer: Option<Frame>,
    pub background: Option<Frame>,
    pub foreground: Option<Frame>,
    pub fill: Smart<Option<Paint>>,
    pub numbering: Option<Numbering>,
    pub supplement: Content,
    /// Page-scoped placed content, positioned relative to the page's top-left
    /// corner.
    pub placed: Vec<(Point, Frame)>,
    /// Margin notes whose anchors are on this page.
    pub notes: Vec<MarginNote>,
}

/// Layout a single page suitable  for parity adjustment.
pub fn layout_blank_page(
    engine: &mut Engine,
    locator: Locator,
    initial: StyleChain,
) -> SourceResult<LayoutedPage> {
    let layouted = layout_page_run(engine, &[], locator, initial)?;
    Ok(layouted.into_iter().next().unwrap())
}

/// Layout a page run with uniform properties.
#[typst_macros::time(name = "page run")]
pub fn layout_page_run(
    engine: &mut Engine,
    children: &[Pair],
    locator: Locator,
    initial: StyleChain,
) -> SourceResult<Vec<LayoutedPage>> {
    layout_page_run_impl(
        engine.world,
        engine.library,
        engine.introspector.into_raw(),
        engine.traced,
        TrackedMut::reborrow_mut(&mut engine.sink),
        engine.route.track(),
        children,
        locator.track(),
        initial,
    )
}

/// The internal implementation of `layout_page_run`.
#[comemo::memoize]
#[expect(clippy::too_many_arguments)]
fn layout_page_run_impl(
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    children: &[Pair],
    locator: Tracked<Locator>,
    initial: StyleChain,
) -> SourceResult<Vec<LayoutedPage>> {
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

    // Determine the page-wide styles.
    let styles = Styles::root(children, initial);
    let styles = StyleChain::new(&styles);

    // When one of the lengths is infinite the page fits its content along
    // that axis.
    let width = styles.resolve(PageElem::width).unwrap_or(Abs::inf());
    let height = styles.resolve(PageElem::height).unwrap_or(Abs::inf());
    let mut size = Size::new(width, height);
    if styles.get(PageElem::flipped) {
        std::mem::swap(&mut size.x, &mut size.y);
    }

    let mut min = width.min(height);
    if !min.is_finite() {
        min = Paper::A4.width();
    }

    // Determine the margins.
    let default = Rel::<Length>::from((2.5 / 21.0) * min);
    let margin = styles.get(PageElem::margin).unwrap_or_default();
    let margin_two_sided = margin.two_sided.unwrap_or(false);
    let margin = margin
        .sides
        .map(|side| side.and_then(Smart::custom).unwrap_or(default))
        .resolve(styles)
        .relative_to(size);

    let bleed = styles.get(PageElem::bleed);
    let bleed_two_sided = bleed.two_sided.unwrap_or(false);
    let bleed = bleed
        .sides
        .map(|side| side.unwrap_or(Rel::zero()))
        .resolve(styles)
        .relative_to(size);

    let fill = styles.get_cloned(PageElem::fill);
    let foreground = styles.get_ref(PageElem::foreground);
    let background = styles.get_ref(PageElem::background);
    let header_ascent = styles.resolve(PageElem::header_ascent).relative_to(margin.top);
    let footer_descent =
        styles.resolve(PageElem::footer_descent).relative_to(margin.bottom);
    let numbering = styles.get_ref(PageElem::numbering);
    let supplement = match styles.get_cloned(PageElem::supplement) {
        Smart::Auto => TextElem::packed(PageElem::local_name_in(styles)),
        Smart::Custom(content) => content.unwrap_or_default(),
    };
    let number_align = styles.get(PageElem::number_align);
    let binding = styles.get(PageElem::binding).unwrap_or_else(|| {
        match styles.resolve(TextElem::dir) {
            Dir::LTR => Binding::Left,
            _ => Binding::Right,
        }
    });

    // Construct the numbering (for header or footer).
    let numbering_marginal = numbering.as_ref().map(|numbering| {
        let both = match numbering {
            Numbering::Pattern(pattern) => pattern.pieces() >= 2,
            Numbering::Func(_) => true,
        };

        let mut counter = CounterDisplayElem::new(
            Counter::new(CounterKey::Page),
            Smart::Custom(numbering.clone()),
            both,
        )
        .pack();

        // We interpret the Y alignment as selecting header or footer
        // and then ignore it for aligning the actual number.
        if let Some(x) = number_align.x() {
            counter = counter.aligned(x.into());
        }

        counter
    });

    let header = styles.get_ref(PageElem::header);
    let footer = styles.get_ref(PageElem::footer);
    let (header, footer) = if matches!(number_align.y(), Some(OuterVAlignment::Top)) {
        (header.as_ref().unwrap_or(&numbering_marginal), footer.as_ref().unwrap_or(&None))
    } else {
        (header.as_ref().unwrap_or(&None), footer.as_ref().unwrap_or(&numbering_marginal))
    };

    // Layout the children.
    let area = size - margin.sum_by_axis();
    let fragment = layout_flow(
        &mut engine,
        children,
        &mut locator,
        styles,
        Regions::repeat(area, area.map(Abs::is_finite)),
        ColumnOptions {
            count: styles.get(PageElem::columns),
            balanced: styles.get(ColumnsElem::balanced),
            gutter: styles.get(ColumnsElem::gutter).resolve(styles),
            separator: styles.get_cloned(ColumnsElem::separator),
        },
        FlowMode::Root,
    )?;

    // Page-scoped placements and margin notes are laid out on the page where
    // the flow put their anchor.
    let page_placed: Vec<_> = children
        .iter()
        .filter_map(|&(child, styles)| {
            let elem = child.to_packed::<PlaceElem>()?;
            (elem.scope.get(styles) == PlacementScope::Page).then_some((elem, styles))
        })
        .collect();
    let placed = fragment
        .iter()
        .map(|inner| {
            let full = inner.size() + margin.sum_by_axis();
            let placed = layout_page_placed(
                &mut engine,
                &mut locator,
                &page_placed,
                inner,
                full,
                margin.top,
            )?;
            let notes = layout_margin_notes(
                &mut engine,
                inner,
                styles,
                margin,
                margin_two_sided,
            )?;
            Ok((placed, notes))
        })
        .collect::<SourceResult<Vec<_>>>()?;

    // Layouts a single marginal.
    let mut layout_marginal = |content: &Option<Content>, area, align| {
        let Some(content) = content else { return Ok(None) };
        let aligned = content.clone().set(AlignElem::alignment, align);
        crate::layout_frame(
            &mut engine,
            &aligned,
            locator.next(&content.span()),
            styles,
            Region::new(area, Axes::splat(true)),
        )
        .map(Some)
    };

    // Layout marginals.
    let mut layouted = Vec::with_capacity(fragment.len());

    let header = header.clone().map(|h| h.artifact(ArtifactKind::Header));
    let footer = footer.clone().map(|f| f.artifact(ArtifactKind::Footer));
    let background = background.clone().map(|b| b.artifact(ArtifactKind::Background));

    for (inner, (placed, notes)) in fragment.into_iter().zip(placed) {
        let header_size = Size::new(inner.width(), margin.top - header_ascent);
        let footer_size = Size::new(inner.width(), margin.bottom - footer_descent);
        let full_size = inner.size() + margin.sum_by_axis() + bleed.sum_by_axis();
        let mid = HAlignment::Center + VAlignment::Horizon;
        layouted.push(LayoutedPage {
            inner,
            fill: fill.clone(),
            numbering: numbering.clone(),
            supplement: supplement.clone(),
            header: layout_marginal(&header, header_size, Alignment::BOTTOM)?,
            footer: layout_marginal(&footer, footer_size, Alignment::TOP)?,
            background: layout_marginal(&background, full_size, mid)?,
            foreground: layout_marginal(foreground, full_size, mid)?,
            margin,
            margin_two_sided,
            bleed,
            bleed_two_sided,
            binding,
            placed,
            notes,
        });
    }

    Ok(layouted)
}

/// Lays out the page-scoped placements whose anchors are in `inner`.
fn layout_page_placed(
    engine: &mut Engine,
    locator: &mut SplitLocator,
    placements: &[(&Packed<PlaceElem>, StyleChain)],
    inner: &Frame,
    size: Size,
    margin_top: Abs,
) -> SourceResult<Vec<(Point, Frame)>> {
    let mut output = vec![];
    if placements.is_empty() {
        return Ok(output);
    }

    for (anchor, marker) in find_in_frame::<PlaceElem>(inner) {
        let Some(&(elem, styles)) = placements
            .iter()
            .find(|(elem, _)| elem.location() == marker.location())
        else {
            continue;
        };

        // Collection rejects automatic alignment for non-floating placement.
        let align = elem.alignment.get(styles).unwrap_or(Alignment::CENTER);
        let aligned = AlignElem::alignment.set(align).wrap();
        let mut frame = layout_and_modify(styles.chain(&aligned), |styles| {
            crate::layout_frame(
                engine,
                &elem.body,
                locator.next(&elem.span()),
                styles,
                Region::new(size, Axes::splat(false)),
            )
        })?;
        frame.set_parent(FrameParent::new(elem.location().unwrap(), Inherit::Yes));

        let x = align.x().unwrap_or_default().resolve(styles);
        let y = match align.y() {
            Some(y) => y.resolve(styles).position(size.y - frame.height()),
            None => margin_top + anchor,
        };
        let delta = Axes::new(elem.dx.get(styles), elem.dy.get(styles))
            .resolve(styles)
            .zip_map(size, Rel::relative_to)
            .to_point();
        let pos = Point::new(x.position(size.x - frame.width()), y) + delta;
        output.push((pos, frame));
    }

    Ok(output)
}
