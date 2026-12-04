use comemo::{Track, Tracked, TrackedMut};
use typst_library::diag::{SourceResult, warning};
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
    PlacementScope, Point, Region, Rel, Sides, Size, VAlignment,
};
use typst_library::model::{ArtifactKind, Numbering};
use typst_library::routines::Pair;
use typst_library::text::{LocalName, TextElem};
use typst_library::visualize::Paint;
use typst_library::{Library, World};
use typst_utils::{LazyHash, Numeric, Protected};

use super::adjust::{PageProps, Plan, collect_adjustments, locate};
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

/// How often the body of a page run is laid out at most to place its
/// `page.this` and `page.next` calls.
const MAX_ATTEMPTS: usize = 5;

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

    let header_ascent = styles.resolve(PageElem::header_ascent);
    let footer_descent = styles.resolve(PageElem::footer_descent);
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

    // Constructs the numbering (for header or footer).
    let numbering_marginal = |numbering: &Option<Numbering>| {
        numbering.as_ref().map(|numbering| {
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
        })
    };

    // Determines the header and footer of a page.
    let marginals = |props: &PageProps| {
        let header = props.header.clone();
        let footer = props.footer.clone();
        if matches!(number_align.y(), Some(OuterVAlignment::Top)) {
            (
                header.unwrap_or_else(|| numbering_marginal(&props.numbering)),
                footer.unwrap_or(None),
            )
        } else {
            (
                header.unwrap_or(None),
                footer.unwrap_or_else(|| numbering_marginal(&props.numbering)),
            )
        }
    };

    // Layout the children. `page.this` and `page.next` calls can change the
    // height of the pages they are on, which can in turn move the calls to
    // other pages. The body is thus laid out again until every call stays on
    // its page.
    let base = PageProps {
        header: styles.get_cloned(PageElem::header),
        footer: styles.get_cloned(PageElem::footer),
        numbering: styles.get_cloned(PageElem::numbering),
        fill: styles.get_cloned(PageElem::fill),
        background: styles.get_cloned(PageElem::background),
        foreground: styles.get_cloned(PageElem::foreground),
        margin,
        two_sided: margin_two_sided,
        columns: styles.get(PageElem::columns),
    };
    let adjustments = collect_adjustments(children, default, size);
    let area = size - margin.sum_by_axis();
    let columns = || ColumnOptions {
        count: styles.get(PageElem::columns),
        balanced: styles.get(ColumnsElem::balanced),
        gutter: styles.get(ColumnsElem::gutter).resolve(styles),
        separator: styles.get_cloned(ColumnsElem::separator),
    };

    // The index of the page on which each call was found in the previous
    // attempt.
    let mut found = vec![None; adjustments.len()];
    let mut attempt = 1;
    let mut last = adjustments.is_empty();
    let (plan, fragment, mut locator) = loop {
        let plan = Plan::new(&base, &adjustments, &found, size);
        let regions = plan.regions(area.map(Abs::is_finite));
        let mut locator = Locator::link(&link).split();
        if last {
            let fragment = layout_flow(
                &mut engine,
                children,
                &mut locator,
                styles,
                regions,
                columns(),
                FlowMode::Root,
                Some(plan.shapes()),
            )?;
            break (plan, fragment, locator);
        }

        // Diagnostics of attempts that are discarded must not show up.
        let mut sink = Sink::new();
        let fragment = layout_flow(
            &mut Engine {
                library: engine.library,
                world: engine.world,
                introspector: engine.introspector,
                traced: engine.traced,
                sink: sink.track_mut(),
                route: engine.route.clone(),
            },
            children,
            &mut locator,
            styles,
            regions,
            columns(),
            FlowMode::Root,
            Some(plan.shapes()),
        );

        let fragment = match fragment {
            Ok(fragment) => fragment,
            Err(errors) => {
                forward(&mut engine, sink);
                return Err(errors);
            }
        };

        let located = locate(&adjustments, fragment.as_slice());
        if located == found {
            forward(&mut engine, sink);
            break (plan, fragment, locator);
        }

        // Calls that keep moving between pages are dropped. The body is
        // then laid out one last time without them.
        if attempt == MAX_ATTEMPTS {
            for (i, adjustment) in adjustments.iter().enumerate() {
                if located[i] != found[i] {
                    found[i] = None;
                    engine.sink.warn(warning!(
                        adjustment.span,
                        "page adjustment has no effect";
                        hint: "it moves its own call to another page";
                        hint: "try moving the call";
                    ));
                }
            }
            last = true;
            continue;
        }

        found = located;
        attempt += 1;
    };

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
        .enumerate()
        .map(|(i, inner)| {
            let props = plan.page(i);
            let margin = props.margin;
            let full = inner.size() + margin.sum_by_axis();
            let placed = layout_page_placed(
                &mut engine,
                &mut locator,
                &page_placed,
                inner,
                full,
                margin.top,
            )?;
            let notes =
                layout_margin_notes(&mut engine, inner, styles, margin, props.two_sided)?;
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
    for (i, (inner, (placed, notes))) in fragment.into_iter().zip(placed).enumerate() {
        let props = plan.page(i);
        let margin = props.margin;
        let (header, footer) = marginals(props);
        let header = header.map(|h| h.artifact(ArtifactKind::Header));
        let footer = footer.map(|f| f.artifact(ArtifactKind::Footer));
        let background =
            props.background.clone().map(|b| b.artifact(ArtifactKind::Background));

        let header_ascent = header_ascent.relative_to(margin.top);
        let footer_descent = footer_descent.relative_to(margin.bottom);
        let header_size = Size::new(inner.width(), margin.top - header_ascent);
        let footer_size = Size::new(inner.width(), margin.bottom - footer_descent);
        let full_size = inner.size() + margin.sum_by_axis() + bleed.sum_by_axis();
        let mid = HAlignment::Center + VAlignment::Horizon;
        layouted.push(LayoutedPage {
            inner,
            fill: props.fill.clone(),
            numbering: props.numbering.clone(),
            supplement: supplement.clone(),
            header: layout_marginal(&header, header_size, Alignment::BOTTOM)?,
            footer: layout_marginal(&footer, footer_size, Alignment::TOP)?,
            background: layout_marginal(&background, full_size, mid)?,
            foreground: layout_marginal(&props.foreground, full_size, mid)?,
            margin,
            margin_two_sided: props.two_sided,
            bleed,
            bleed_two_sided,
            binding,
            placed,
            notes,
        });
    }

    Ok(layouted)
}

/// Moves the diagnostics, traced values, and introspections of a sink into the
/// engine.
fn forward(engine: &mut Engine, mut sink: Sink) {
    for introspection in sink.introspections() {
        engine.sink.introspection(introspection.clone());
    }
    engine.sink.delayed_errors(sink.delayed());
    for (value, styles) in sink.clone().values() {
        engine.sink.value(value, styles);
    }
    for warning in sink.warnings() {
        engine.sink.warn(warning);
    }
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
