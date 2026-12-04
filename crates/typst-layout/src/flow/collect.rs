use std::cell::{LazyCell, RefCell};
use std::fmt::{self, Debug, Formatter};
use std::hash::Hash;
use std::rc::Rc;

use bumpalo::Bump;
use bumpalo::boxed::Box as BumpBox;
use comemo::{Track, Tracked, TrackedMut};
use typst_library::diag::{SourceResult, bail, warning};
use typst_library::engine::{Engine, Route, Sink, Traced};
use typst_library::foundations::{Content, Packed, Resolve, Smart, StyleChain};
use typst_library::introspection::{
    Introspector, Location, Locator, LocatorLink, SplitLocator, Tag, TagElem,
};
use typst_library::layout::{
    Abs, AlignElem, Alignment, Axes, BlockElem, ColbreakElem, FixedAlignment, FlushElem,
    Fr, Fragment, Frame, FrameParent, Inherit, PageNextElem, PageThisElem, PagebreakElem,
    PlaceElem, PlacementScope, Ratio, Region, Regions, Rel, Size, Sizing, Spacing, VElem,
};
use typst_library::model::ParElem;
use typst_library::routines::Pair;
use typst_library::text::{Costs, TextElem};
use typst_library::{Library, World};
use typst_utils::{LazyHash, Protected, SliceExt};

use super::{FlowMode, layout_multi_block, layout_single_block};
use crate::inline::{LineEnd, Overhang, ParRequest, ParSituation};
use crate::modifiers::layout_and_modify;

/// Collects all elements of the flow into prepared children. These are much
/// simpler to handle than the raw elements.
#[typst_macros::time]
#[expect(clippy::too_many_arguments)]
pub fn collect<'a>(
    engine: &mut Engine,
    bump: &'a Bump,
    children: &[Pair<'a>],
    locator: Locator<'a>,
    base: Size,
    expand: bool,
    mode: FlowMode,
    reflow: bool,
) -> SourceResult<Vec<Child<'a>>> {
    Collector {
        engine,
        bump,
        locator: locator.split(),
        base,
        expand,
        mode,
        reflow,
        output: Vec::with_capacity(children.len()),
        par_situation: ParSituation::First,
    }
    .run(children)
}

/// State for collection.
struct Collector<'a, 'x, 'y> {
    engine: &'x mut Engine<'y>,
    bump: &'a Bump,
    base: Size,
    expand: bool,
    mode: FlowMode,
    /// Whether inline-level children are laid out lazily like paragraphs, so
    /// that their lines can differ in width between regions.
    reflow: bool,
    locator: SplitLocator<'a>,
    output: Vec<Child<'a>>,
    par_situation: ParSituation,
}

impl<'a> Collector<'a, '_, '_> {
    /// Perform the collection.
    fn run(mut self, children: &[Pair<'a>]) -> SourceResult<Vec<Child<'a>>> {
        // Extract leading and trailing tags.
        let (start, end) = children.split_prefix_suffix(|(c, _)| c.is::<TagElem>());
        let inner = &children[start..end];

        for (c, _) in &children[..start] {
            let elem = c.to_packed::<TagElem>().unwrap();
            self.output.push(Child::Tag(&elem.tag));
        }

        match self.mode {
            FlowMode::Root | FlowMode::Block => self.run_block(inner)?,
            FlowMode::Inline => self.run_inline(inner)?,
        }

        for (c, _) in &children[end..] {
            let elem = c.to_packed::<TagElem>().unwrap();
            self.output.push(Child::Tag(&elem.tag));
        }

        Ok(self.output)
    }

    /// Perform collection for block-level children.
    fn run_block(&mut self, children: &[Pair<'a>]) -> SourceResult<()> {
        for &(child, styles) in children {
            if let Some(elem) = child.to_packed::<TagElem>() {
                self.output.push(Child::Tag(&elem.tag));
            } else if let Some(elem) = child.to_packed::<VElem>() {
                self.v(elem, styles);
            } else if let Some(elem) = child.to_packed::<ParElem>() {
                self.par(elem, styles)?;
            } else if let Some(elem) = child.to_packed::<BlockElem>() {
                let alone = children.len() == 1;
                self.block(elem, styles, alone);
            } else if let Some(elem) = child.to_packed::<PlaceElem>() {
                self.place(elem, styles)?;
            } else if child.is::<FlushElem>() {
                self.output.push(Child::Flush);
            } else if child.is::<PageThisElem>() || child.is::<PageNextElem>() {
                self.page_adjustment(child)?;
            } else if let Some(elem) = child.to_packed::<ColbreakElem>() {
                self.output.push(Child::Break(elem.weak.get(styles)));
                self.par_situation = ParSituation::First;
            } else if child.is::<PagebreakElem>() {
                bail!(
                    child.span(), "pagebreaks are not allowed inside of containers";
                    hint: "try using a `#colbreak()` instead";
                );
            } else {
                self.engine.sink.warn(warning!(
                    child.span(),
                    "{} was ignored during paged export",
                    child.func().name(),
                ));
            }
        }
        Ok(())
    }

    /// Perform collection for inline-level children.
    fn run_inline(&mut self, children: &[Pair<'a>]) -> SourceResult<()> {
        // Compute the shared styles.
        let styles = StyleChain::trunk_from_pairs(children).unwrap_or_default();

        if self.reflow {
            let mut par = ParChild {
                source: ParSource::Inline(self.bump.alloc_slice_copy(children)),
                styles,
                locator: self.locator.next(&()),
                situation: ParSituation::First,
                base: self.base,
                expand: self.expand,
                leading: styles.resolve(ParElem::leading),
                align: styles.resolve(AlignElem::alignment),
                costs: styles.get(TextElem::costs),
                default: Rc::new(ParLayout::default()),
            };
            par.default = par.layout(self.engine, self.base.x, ParRequest::default())?;
            self.output.push(Child::Par(self.boxed(par)));
            return Ok(());
        }

        // Layout the lines.
        let lines = crate::inline::layout_inline(
            self.engine,
            children,
            &mut self.locator,
            styles,
            self.base,
            self.expand,
        )?
        .into_frames();

        let leading = styles.resolve(ParElem::leading);
        let align = styles.resolve(AlignElem::alignment);
        let costs = styles.get(TextElem::costs);
        for (i, line) in
            line_children(lines, leading, align, costs).into_iter().enumerate()
        {
            if i > 0 {
                self.output.push(Child::Rel(leading.into(), 5));
            }
            self.output.push(Child::Line(self.boxed(line)));
        }

        Ok(())
    }

    /// Collect vertical spacing into a relative or fractional child.
    fn v(&mut self, elem: &'a Packed<VElem>, styles: StyleChain<'a>) {
        self.output.push(match elem.amount {
            Spacing::Rel(rel) => {
                Child::Rel(rel.resolve(styles), elem.weak.get(styles) as u8)
            }
            Spacing::Fr(fr) => Child::Fr(fr, elem.weak.get(styles) as u8),
        });
    }

    /// Collect a paragraph into a [`ParChild`]. This already lays out its
    /// lines for the flow's base width. The distributor only lays them out
    /// anew if the space where the paragraph lands differs.
    fn par(
        &mut self,
        elem: &'a Packed<ParElem>,
        styles: StyleChain<'a>,
    ) -> SourceResult<()> {
        let spacing = elem.spacing.resolve(styles);
        let mut par = ParChild {
            source: ParSource::Par(elem),
            styles,
            locator: self.locator.next(&elem.span()),
            situation: self.par_situation,
            base: self.base,
            expand: self.expand,
            leading: elem.leading.resolve(styles),
            align: styles.resolve(AlignElem::alignment),
            costs: styles.get(TextElem::costs),
            default: Rc::new(ParLayout::default()),
        };
        par.default = par.layout(self.engine, self.base.x, ParRequest::default())?;

        self.output.push(Child::Rel(spacing.into(), 4));
        self.output.push(Child::Par(self.boxed(par)));
        self.output.push(Child::Rel(spacing.into(), 4));
        self.par_situation = ParSituation::Consecutive;

        Ok(())
    }

    /// Collect a block into a [`SingleChild`] or [`MultiChild`] depending on
    /// whether it is breakable.
    fn block(
        &mut self,
        elem: &'a Packed<BlockElem>,
        styles: StyleChain<'a>,
        alone: bool,
    ) {
        let locator = self.locator.next(&elem.span());
        let align = styles.resolve(AlignElem::alignment);
        let sticky = elem.sticky.get(styles);
        let breakable = elem.breakable.get(styles);
        let fr = match elem.height.get(styles) {
            Sizing::Fr(fr) => Some(fr),
            _ => None,
        };

        let fallback = LazyCell::new(|| styles.resolve(ParElem::spacing));
        let spacing = |amount| match amount {
            Smart::Auto => Child::Rel((*fallback).into(), 4),
            Smart::Custom(Spacing::Rel(rel)) => Child::Rel(rel.resolve(styles), 3),
            Smart::Custom(Spacing::Fr(fr)) => Child::Fr(fr, 2),
        };

        self.output.push(spacing(elem.above.get(styles)));

        if !breakable || fr.is_some() {
            self.output.push(Child::Single(self.boxed(SingleChild {
                align,
                sticky,
                alone,
                fr,
                elem,
                styles,
                locator,
                cell: CachedCell::new(),
            })));
        } else {
            self.output.push(Child::Multi(self.boxed(MultiChild {
                align,
                sticky,
                alone,
                elem,
                styles,
                locator,
                cell: CachedCell::new(),
            })));
        }

        self.output.push(spacing(elem.below.get(styles)));
        self.par_situation = ParSituation::Other;
    }

    /// Collects a `page.this` or `page.next` call. The page lays out the
    /// adjustment, the flow only needs to mark the position of the call.
    fn page_adjustment(&mut self, child: &Content) -> SourceResult<()> {
        if self.mode != FlowMode::Root {
            let name = if child.is::<PageThisElem>() { "page.this" } else { "page.next" };
            bail!(
                child.span(),
                "`{name}` is only available at the top level";
                hint: "try moving the `{name}` call out of its container";
            );
        }
        self.output.push(Child::Anchor);
        Ok(())
    }

    /// Collects a placed element into a [`PlacedChild`].
    fn place(
        &mut self,
        elem: &'a Packed<PlaceElem>,
        styles: StyleChain<'a>,
    ) -> SourceResult<()> {
        let alignment = elem.alignment.get(styles);
        let align_x = alignment.map_or(FixedAlignment::Center, |align| {
            align.x().unwrap_or_default().resolve(styles)
        });
        let align_y = alignment.map(|align| align.y().map(|y| y.resolve(styles)));
        let scope = elem.scope.get(styles);
        let float = elem.float.get(styles);
        let wrap = elem.wrap.get(styles);

        if wrap {
            if !float {
                bail!(
                    elem.span(),
                    "text can only wrap around floating placement";
                    hint: "you can enable floating placement with `place(float: true, ..)`";
                );
            }
            if scope != PlacementScope::Column {
                bail!(elem.span(), "wrapping placement must be column-scoped");
            }
            if align_x == FixedAlignment::Center {
                bail!(
                    elem.span(),
                    "wrapping placement must be aligned to the left or right";
                    hint: "text only flows around one side of the placed content";
                );
            }
        }

        match (float, align_y) {
            (true, Smart::Custom(None)) if wrap => {}
            (true, Smart::Custom(None | Some(FixedAlignment::Center))) => bail!(
                elem.span(),
                "vertical floating placement must be `auto`, `top`, or `bottom`"
            ),
            (false, Smart::Auto) => bail!(
                elem.span(),
                "automatic positioning is only available for floating placement";
                hint: "you can enable floating placement with `place(float: true, ..)`";
            ),
            _ => {}
        }

        match scope {
            PlacementScope::Parent if !float => bail!(
                elem.span(),
                "parent-scoped positioning is currently only available for floating placement";
                hint: "you can enable floating placement with `place(float: true, ..)`";
            ),
            PlacementScope::Page if float => bail!(
                elem.span(),
                "page-scoped placement cannot be floating";
                hint: "try using `scope: \"parent\"` instead";
            ),
            PlacementScope::Page if self.mode != FlowMode::Root => bail!(
                elem.span(),
                "page-scoped placement is only available at the top level";
                hint: "try moving the `place` call out of its container";
            ),
            // The page lays out page-scoped content after the flow. The flow
            // only needs to mark the position of the call.
            PlacementScope::Page => {
                self.output.push(Child::Anchor);
                return Ok(());
            }
            _ => {}
        }

        let locator = self.locator.next(&elem.span());
        let clearance = elem.clearance.resolve(styles);
        let delta = Axes::new(elem.dx.get(styles), elem.dy.get(styles)).resolve(styles);
        self.output.push(Child::Placed(self.boxed(PlacedChild {
            align_x,
            align_y,
            scope,
            float,
            wrap,
            clearance,
            delta,
            elem,
            styles,
            locator,
            alignment,
            cell: CachedCell::new(),
        })));

        Ok(())
    }

    /// Wraps a value in a bump-allocated box to reduce its footprint in the
    /// [`Child`] enum.
    fn boxed<T>(&self, value: T) -> BumpBox<'a, T> {
        BumpBox::new_in(value, self.bump)
    }
}

/// A prepared child in flow layout.
///
/// The larger variants are bump-boxed to keep the enum size down.
#[derive(Debug)]
pub enum Child<'a> {
    /// An introspection tag.
    Tag(&'a Tag),
    /// Relative spacing with a specific weakness level.
    Rel(Rel<Abs>, u8),
    /// Fractional spacing with a specific weakness level.
    Fr(Fr, u8),
    /// An already layouted line of inline content.
    Line(BumpBox<'a, LineChild>),
    /// A paragraph.
    Par(BumpBox<'a, ParChild<'a>>),
    /// An unbreakable block.
    Single(BumpBox<'a, SingleChild<'a>>),
    /// A breakable block.
    Multi(BumpBox<'a, MultiChild<'a>>),
    /// An absolutely or floatingly placed element.
    Placed(BumpBox<'a, PlacedChild<'a>>),
    /// A position that page layout reads back from the finished frame. Pending
    /// tags are attached here.
    Anchor,
    /// A place flush.
    Flush,
    /// An explicit column break.
    Break(bool),
}

/// A child that encapsulates a layouted line of a paragraph.
#[derive(Debug, Clone)]
pub struct LineChild {
    pub frame: Frame,
    pub align: Axes<FixedAlignment>,
    pub need: Abs,
}

/// Turns the laid-out lines of a paragraph into line children, which know how
/// much space they need to prevent widows and orphans.
fn line_children(
    lines: Vec<Frame>,
    leading: Abs,
    align: Axes<FixedAlignment>,
    costs: Costs,
) -> Vec<LineChild> {
    // Determine whether to prevent widow and orphans.
    let len = lines.len();
    let prevent_orphans =
        costs.orphan() > Ratio::zero() && len >= 2 && !lines[1].is_empty();
    let prevent_widows =
        costs.widow() > Ratio::zero() && len >= 2 && !lines[len - 2].is_empty();
    let prevent_all = len == 3 && prevent_orphans && prevent_widows;

    // Store the heights of lines at the edges because we'll potentially
    // need these later when `lines` is already moved.
    let height_at = |i| lines.get(i).map(Frame::height).unwrap_or_default();
    let front_1 = height_at(0);
    let front_2 = height_at(1);
    let back_2 = height_at(len.saturating_sub(2));
    let back_1 = height_at(len.saturating_sub(1));

    lines
        .into_iter()
        .enumerate()
        .map(|(i, frame)| {
            // To prevent widows and orphans, we require enough space for
            // - all lines if it's just three
            // - the first two lines if we're at the first line
            // - the last two lines if we're at the second to last line
            let need = if prevent_all && i == 0 {
                front_1 + leading + front_2 + leading + back_1
            } else if prevent_orphans && i == 0 {
                front_1 + leading + front_2
            } else if prevent_widows && i >= 2 && i + 2 == len {
                back_2 + leading + back_1
            } else {
                frame.height()
            };
            LineChild { frame, align, need }
        })
        .collect()
}

/// A child that encapsulates a paragraph.
///
/// The paragraph's lines are first laid out for the flow's base width. When
/// the paragraph lands where its lines must be narrower or wider, the
/// distributor lays them out anew.
#[derive(Debug)]
pub struct ParChild<'a> {
    source: ParSource<'a>,
    styles: StyleChain<'a>,
    locator: Locator<'a>,
    situation: ParSituation,
    base: Size,
    expand: bool,
    pub leading: Abs,
    align: Axes<FixedAlignment>,
    costs: Costs,
    /// The lines for the flow's base width.
    pub default: Rc<ParLayout>,
}

/// What a [`ParChild`] lays out.
#[derive(Debug)]
enum ParSource<'a> {
    /// A paragraph.
    Par(&'a Packed<ParElem>),
    /// Inline-level content that is not a paragraph.
    Inline(&'a [Pair<'a>]),
}

impl ParChild<'_> {
    /// Lays out the paragraph's lines into a region of the given width.
    pub fn layout(
        &self,
        engine: &mut Engine,
        width: Abs,
        request: ParRequest,
    ) -> SourceResult<Rc<ParLayout>> {
        let region = Size::new(width, self.base.y);
        let lines = match self.source {
            ParSource::Par(elem) => crate::inline::layout_par(
                elem,
                engine,
                self.locator.relayout(),
                self.styles,
                region,
                self.expand,
                self.situation,
                &request,
            )?,
            ParSource::Inline(children) => crate::inline::layout_inline_lines(
                engine,
                children,
                &mut self.locator.relayout().split(),
                self.styles,
                region,
                self.expand,
                &request,
            )?,
        };
        Ok(Rc::new(ParLayout {
            width,
            request,
            lines: line_children(lines.frames, self.leading, self.align, self.costs),
            ends: lines.ends,
            overhang: lines.overhang,
        }))
    }
}

/// The lines of a paragraph, laid out for a specific width and request.
#[derive(Debug, Default)]
pub struct ParLayout {
    /// The width of the region the lines were laid out for.
    pub width: Abs,
    /// What the lines were laid out for, in addition to the width.
    pub request: ParRequest,
    /// The lines.
    pub lines: Vec<LineChild>,
    /// Where each line ends in the paragraph's text.
    pub ends: Vec<LineEnd>,
    /// The area covered by the paragraph's drop cap, if any.
    pub overhang: Option<Overhang>,
}

/// The remaining lines of a paragraph that broke across regions.
#[derive(Debug, Clone)]
pub struct ParSpill<'a, 'b> {
    /// The paragraph.
    pub par: &'b ParChild<'a>,
    /// The lines as laid out so far.
    pub layout: Rc<ParLayout>,
    /// The index of the first line that was not yet distributed.
    pub next: usize,
}

/// A child that encapsulates a prepared unbreakable block.
#[derive(Debug)]
pub struct SingleChild<'a> {
    pub align: Axes<FixedAlignment>,
    pub sticky: bool,
    pub alone: bool,
    pub fr: Option<Fr>,
    elem: &'a Packed<BlockElem>,
    styles: StyleChain<'a>,
    locator: Locator<'a>,
    cell: CachedCell<SourceResult<Frame>>,
}

impl SingleChild<'_> {
    /// Build the child's frame given the region's base size.
    pub fn layout(&self, engine: &mut Engine, region: Region) -> SourceResult<Frame> {
        self.cell.get_or_init(region, |mut region| {
            // Vertical expansion is only kept if this block is the only child.
            region.expand.y &= self.alone;
            layout_single_impl(
                engine.world,
                engine.library,
                engine.introspector.into_raw(),
                engine.traced,
                TrackedMut::reborrow_mut(&mut engine.sink),
                engine.route.track(),
                self.elem,
                self.locator.track(),
                self.styles,
                region,
            )
        })
    }
}

/// The cached, internal implementation of [`SingleChild::layout`].
#[comemo::memoize]
#[expect(clippy::too_many_arguments)]
fn layout_single_impl(
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    elem: &Packed<BlockElem>,
    locator: Tracked<Locator>,
    styles: StyleChain,
    region: Region,
) -> SourceResult<Frame> {
    let introspector = Protected::from_raw(introspector);
    let link = LocatorLink::new(locator);
    let locator = Locator::link(&link);
    let mut engine = Engine {
        library,
        world,
        introspector,
        traced,
        sink,
        route: Route::extend(route),
    };

    layout_and_modify(styles, |styles| {
        layout_single_block(elem, &mut engine, locator, styles, region)
    })
}

/// A child that encapsulates a prepared breakable block.
#[derive(Debug)]
pub struct MultiChild<'a> {
    pub align: Axes<FixedAlignment>,
    pub sticky: bool,
    alone: bool,
    elem: &'a Packed<BlockElem>,
    styles: StyleChain<'a>,
    locator: Locator<'a>,
    cell: CachedCell<SourceResult<Fragment>>,
}

impl<'a> MultiChild<'a> {
    /// Build the child's frames given regions.
    pub fn layout<'b>(
        &'b self,
        engine: &mut Engine,
        regions: Regions,
    ) -> SourceResult<(Frame, Option<MultiSpill<'a, 'b>>)> {
        let fragment = self.layout_full(engine, regions)?;
        let exist_non_empty_frame = fragment.iter().any(|f| !f.is_empty());

        // Extract the first frame.
        let mut frames = fragment.into_iter();
        let frame = frames.next().unwrap();

        // If there's more, return a `spill`.
        let mut spill = None;
        if frames.next().is_some() {
            spill = Some(MultiSpill {
                exist_non_empty_frame,
                multi: self,
                width: regions.size.x,
                full: regions.full,
                first: regions.size.y,
                backlog: vec![],
                min_backlog_len: regions.backlog.len(),
            });
        }

        Ok((frame, spill))
    }

    /// The shared internal implementation of [`Self::layout`] and
    /// [`MultiSpill::layout`].
    fn layout_full(
        &self,
        engine: &mut Engine,
        regions: Regions,
    ) -> SourceResult<Fragment> {
        self.cell.get_or_init(regions, |mut regions| {
            // Vertical expansion is only kept if this block is the only child.
            regions.expand.y &= self.alone;
            layout_multi_impl(
                engine.world,
                engine.library,
                engine.introspector.into_raw(),
                engine.traced,
                TrackedMut::reborrow_mut(&mut engine.sink),
                engine.route.track(),
                self.elem,
                self.locator.track(),
                self.styles,
                regions,
            )
        })
    }
}

/// The cached, internal implementation of [`MultiChild::layout_full`].
#[comemo::memoize]
#[expect(clippy::too_many_arguments)]
fn layout_multi_impl(
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    elem: &Packed<BlockElem>,
    locator: Tracked<Locator>,
    styles: StyleChain,
    regions: Regions,
) -> SourceResult<Fragment> {
    let introspector = Protected::from_raw(introspector);
    let link = LocatorLink::new(locator);
    let locator = Locator::link(&link);
    let mut engine = Engine {
        library,
        world,
        introspector,
        traced,
        sink,
        route: Route::extend(route),
    };

    layout_and_modify(styles, |styles| {
        layout_multi_block(elem, &mut engine, locator, styles, regions)
    })
}

/// The spilled remains of a `MultiChild` that broke across two regions.
#[derive(Debug, Clone)]
pub struct MultiSpill<'a, 'b> {
    pub(super) exist_non_empty_frame: bool,
    multi: &'b MultiChild<'a>,
    /// The width of the region the block started in. The block keeps it in
    /// later regions, even if they are wider or narrower.
    width: Abs,
    first: Abs,
    full: Abs,
    backlog: Vec<Abs>,
    min_backlog_len: usize,
}

impl MultiSpill<'_, '_> {
    /// Build the spill's frames given regions.
    pub fn layout(
        mut self,
        engine: &mut Engine,
        regions: Regions,
    ) -> SourceResult<(Frame, Option<Self>)> {
        // The first region becomes unchangeable and committed to our backlog.
        self.backlog.push(regions.size.y);

        // The remaining regions are ephemeral and may be replaced.
        let mut backlog: Vec<_> =
            self.backlog.iter().chain(regions.backlog).copied().collect();

        // Remove unnecessary backlog items to prevent it from growing
        // unnecessarily, changing the region's hash.
        while backlog.len() > self.min_backlog_len
            && backlog.last().copied() == regions.last
        {
            backlog.pop();
        }

        // Build the pod with the merged regions.
        let pod = Regions {
            size: Size::new(self.width, self.first),
            expand: regions.expand,
            full: self.full,
            backlog: &backlog,
            last: regions.last,
        };

        // Extract the not-yet-processed frames.
        let mut frames = self
            .multi
            .layout_full(engine, pod)?
            .into_iter()
            .skip(self.backlog.len());

        // Ensure that the backlog never shrinks, so that unwrapping below is at
        // least fairly safe. Note that the whole region juggling here is
        // fundamentally not ideal: It is a compatibility layer between the old
        // (all regions provided upfront) & new (each region provided on-demand,
        // like an iterator) layout model. This approach is not 100% correct, as
        // in the old model later regions could have an effect on earlier
        // frames, but it's the best we can do for now, until the multi
        // layouters are refactored to the new model.
        self.min_backlog_len = self.min_backlog_len.max(backlog.len());

        // Save the first frame.
        let frame = frames.next().unwrap();

        // If there's more, return a `spill`.
        let mut spill = None;
        if frames.next().is_some() {
            spill = Some(self);
        }

        Ok((frame, spill))
    }

    /// The alignment of the breakable block.
    pub fn align(&self) -> Axes<FixedAlignment> {
        self.multi.align
    }
}

/// A child that encapsulates a prepared placed element.
#[derive(Debug)]
pub struct PlacedChild<'a> {
    pub align_x: FixedAlignment,
    pub align_y: Smart<Option<FixedAlignment>>,
    pub scope: PlacementScope,
    pub float: bool,
    pub wrap: bool,
    pub clearance: Abs,
    pub delta: Axes<Rel<Abs>>,
    elem: &'a Packed<PlaceElem>,
    styles: StyleChain<'a>,
    locator: Locator<'a>,
    alignment: Smart<Alignment>,
    cell: CachedCell<SourceResult<Frame>>,
}

impl PlacedChild<'_> {
    /// Build the child's frame given the region's base size.
    pub fn layout(&self, engine: &mut Engine, base: Size) -> SourceResult<Frame> {
        self.cell.get_or_init(base, |base| {
            let align = self.alignment.unwrap_or_else(|| Alignment::CENTER);
            let aligned = AlignElem::alignment.set(align).wrap();
            let styles = self.styles.chain(&aligned);

            let mut frame = layout_and_modify(styles, |styles| {
                crate::layout_frame(
                    engine,
                    &self.elem.body,
                    self.locator.relayout(),
                    styles,
                    Region::new(base, Axes::splat(false)),
                )
            })?;

            if self.float {
                frame.set_parent(FrameParent::new(
                    self.elem.location().unwrap(),
                    Inherit::Yes,
                ));
            }

            Ok(frame)
        })
    }

    /// The element's location.
    pub fn location(&self) -> Location {
        self.elem.location().unwrap()
    }
}

/// Wraps a parameterized computation and caches its latest output.
///
/// - When the computation is performed multiple times consecutively with the
///   same argument, reuses the cache.
/// - When the argument changes, the new output is cached.
#[derive(Clone)]
struct CachedCell<T>(RefCell<Option<(u128, T)>>);

impl<T> CachedCell<T> {
    /// Create an empty cached cell.
    fn new() -> Self {
        Self(RefCell::new(None))
    }

    /// Perform the computation `f` with caching.
    fn get_or_init<F, I>(&self, input: I, f: F) -> T
    where
        I: Hash,
        T: Clone,
        F: FnOnce(I) -> T,
    {
        let input_hash = typst_utils::hash128(&input);

        let mut slot = self.0.borrow_mut();
        if let Some((hash, output)) = &*slot
            && *hash == input_hash
        {
            return output.clone();
        }

        let output = f(input);
        *slot = Some((input_hash, output.clone()));
        output
    }
}

impl<T> Default for CachedCell<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Debug for CachedCell<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.pad("CachedCell(..)")
    }
}
