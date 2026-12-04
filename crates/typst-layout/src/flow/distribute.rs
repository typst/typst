use std::rc::Rc;

use ecow::EcoVec;
use typst_library::diag::{SourceDiagnostic, SourceResult};
use typst_library::foundations::Smart;
use typst_library::introspection::Tag;
use typst_library::layout::{
    Abs, Axes, FixedAlignment, Fr, Frame, FrameItem, PlacementScope, Point, Region,
    Regions, Rel, Size,
};
use typst_utils::Numeric;

use super::compose::{Composer, InsertionStop, Migration, RelayoutStop, wrap_gap};
use super::{
    Child, LineChild, MultiChild, MultiSpill, ParChild, ParLayout, ParSpill, PlacedChild,
    SingleChild, Work,
};
use crate::inline::{Gap, ParRequest};

/// How often the lines of a paragraph are laid out anew at most to fit them
/// around the zones they land next to.
const MAX_PAR_FITS: usize = 3;

/// A control flow event during distribution.
enum Stop {
    /// Indicates that the current subregion should be finished.
    Finish(Finish),
    /// Indicates that the given scope should be relayouted.
    Relayout(PlacementScope),
    /// A fatal error.
    Error(EcoVec<SourceDiagnostic>),
}

/// The reason why the current region should finish.
enum Finish {
    /// A lack of space.
    Soft,
    /// An explicit break.
    Forced,
}

impl<R> From<InsertionStop<R, ()>> for Stop
where
    R: Into<PlacementScope>,
{
    fn from(stop: InsertionStop<R, ()>) -> Self {
        match stop {
            InsertionStop::Relayout(r) => Self::Relayout(r.into()),
            InsertionStop::MigrateOrigin(()) => Self::Finish(Finish::Soft),
            InsertionStop::Error(error) => Self::Error(error),
        }
    }
}

impl From<EcoVec<SourceDiagnostic>> for Stop {
    fn from(error: EcoVec<SourceDiagnostic>) -> Self {
        Self::Error(error)
    }
}

/// An area at the left or right edge of the region being distributed into that
/// in-flow content keeps clear of.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Zone {
    /// The top of the zone, relative to the region's top.
    pub top: Abs,
    /// The bottom of the zone, relative to the region's top.
    pub bottom: Abs,
    /// The space the zone takes at the edges of the region.
    pub gap: Gap,
}

impl Zone {
    /// Whether the zone overlaps the vertical range from `top` to `bottom`.
    fn overlaps(&self, top: Abs, bottom: Abs) -> bool {
        self.top < bottom && self.bottom > top
    }

    /// Whether the zone reaches from `y` or above to below `y`.
    fn covers(&self, y: Abs) -> bool {
        self.top <= y && self.bottom > y
    }
}

/// A baseline grid, seen from the top of the region being distributed into.
#[derive(Debug, Copy, Clone)]
pub struct Grid {
    /// The distance between two grid lines.
    pub step: Abs,
    /// The distance from the grid's origin down to the top of the region.
    pub offset: Abs,
}

impl Grid {
    /// How far a baseline at `y` (relative to the region's top) must move down
    /// to land on the next grid line.
    fn shift(self, y: Abs) -> Abs {
        let pos = self.offset + y;
        let below = self.step * (pos / self.step).floor();
        let shift = below + self.step - pos;
        if shift.approx_eq(self.step) { Abs::zero() } else { shift }
    }

    /// Rounds a length down to a whole number of grid steps, so that moving
    /// content by it keeps the content on the grid.
    pub fn floor(self, amount: Abs) -> Abs {
        if !amount.is_finite() || amount <= Abs::zero() {
            return amount;
        }
        let floored = self.step * (amount / self.step).floor();
        let next = floored + self.step;
        if next.approx_eq(amount) { next } else { floored }
    }

    /// Rounds a length up to a whole number of grid steps.
    pub fn ceil(self, amount: Abs) -> Abs {
        if !amount.is_finite() || amount <= Abs::zero() {
            return amount;
        }
        let ceiled = self.step * (amount / self.step).ceil();
        let prev = ceiled - self.step;
        if prev.approx_eq(amount) { prev } else { ceiled }
    }
}

/// Distributes as many children as fit from `composer.work` into the first
/// region and returns the resulting frame and the height actually used
/// by the inner contents (for column balancing).
///
/// With a baseline `grid`, the baselines of in-flow frames are moved down onto
/// the grid.
pub fn distribute(
    composer: &mut Composer,
    regions: Regions,
    balancing_target: Option<Abs>,
    grid: Option<Grid>,
    zones: Vec<Zone>,
) -> Result<(Frame, Abs), RelayoutStop> {
    let mut distributor = Distributor {
        composer,
        regions,
        items: vec![],
        used: Size::zero(),
        target: balancing_target,
        grid,
        zones,
        beside_bottom: -Abs::inf(),
        sticky: None,
        stickable: None,
    };
    let init = distributor.snapshot();
    let forced = match distributor.run() {
        Ok(()) => distributor.composer.work.done(),
        Err(Stop::Finish(finish)) => matches!(finish, Finish::Forced),
        Err(Stop::Relayout(scope)) => return Err(RelayoutStop::Relayout(scope)),
        Err(Stop::Error(error)) => return Err(RelayoutStop::Error(error)),
    };
    let region = Region::new(regions.size, regions.expand);
    distributor
        .finalize(region, init, forced)
        .map_err(RelayoutStop::Error)
}

/// State for distribution.
///
/// See [Composer] regarding lifetimes.
struct Distributor<'a, 'b, 'x, 'y, 'z> {
    /// The composer that is used to handle insertions.
    composer: &'z mut Composer<'a, 'b, 'x, 'y>,
    /// Regions which are continuously shrunk as new items are added.
    regions: Regions<'z>,
    /// Already laid out items, not yet aligned.
    items: Vec<Item<'a, 'b>>,
    /// Size used by laid out items.
    used: Size,
    /// The target height for column balancing.
    target: Option<Abs>,
    /// The baseline grid that in-flow frames snap to.
    grid: Option<Grid>,
    /// Areas at the edges of the region that in-flow content keeps clear of.
    zones: Vec<Zone>,
    /// The bottom of the lowest content that in-flow content was kept clear of,
    /// like a float that text wraps around or a drop cap, so that the region's
    /// frame encloses it.
    beside_bottom: Abs,
    /// A snapshot which can be restored to migrate a suffix of sticky blocks to
    /// the next region.
    sticky: Option<DistributionSnapshot<'a, 'b>>,
    /// Whether the current group of consecutive sticky blocks are still sticky
    /// and may migrate with the attached frame. This is `None` while we aren't
    /// processing sticky blocks. On the first sticky block, this will become
    /// `Some(true)` if migrating sticky blocks as usual would make a
    /// difference - this is given by `regions.may_progress()`. Otherwise, it
    /// is set to `Some(false)`, which is usually the case when the first
    /// sticky block in the group is at the very top of the page (then,
    /// migrating it would just lead us back to the top of the page, leading
    /// to an infinite loop). In that case, all sticky blocks of the group are
    /// also disabled, until this is reset to `None` on the first non-sticky
    /// frame we find.
    ///
    /// While this behavior of disabling stickiness of sticky blocks at the
    /// very top of the page may seem non-ideal, it is only problematic (that
    /// is, may lead to orphaned sticky blocks / headings) if the combination
    /// of 'sticky blocks + attached frame' doesn't fit in one page, in which
    /// case there is nothing Typst can do to improve the situation, as sticky
    /// blocks are supposed to always be in the same page as the subsequent
    /// frame, but that is impossible in that case, which is thus pathological.
    stickable: Option<bool>,
}

/// A snapshot of the distribution state.
struct DistributionSnapshot<'a, 'b> {
    work: Work<'a, 'b>,
    items: usize,
    used: Size,
    zones: usize,
    beside_bottom: Abs,
}

/// A laid out item in a distribution.
enum Item<'a, 'b> {
    /// An introspection tag.
    Tag(&'a Tag),
    /// Absolute spacing and its weakness level.
    Abs(Abs, u8),
    /// Fractional spacing or a fractional block.
    Fr(Fr, u8, Option<&'b SingleChild<'a>>),
    /// A frame for a laid out line or block and the space it keeps clear of
    /// at the region's edges.
    Frame(Frame, Axes<FixedAlignment>, Gap),
    /// A frame for an absolutely (not floatingly) placed child.
    Placed(Frame, &'b PlacedChild<'a>),
}

impl Item<'_, '_> {
    /// Whether this item should be migrated to the next region if the region
    /// consists solely of such items.
    fn migratable(&self) -> bool {
        match self {
            Self::Tag(_) => true,
            Self::Frame(frame, _, _) => {
                frame.size().is_zero()
                    && frame.items().all(|(_, item)| {
                        matches!(item, FrameItem::Link(_, _) | FrameItem::Tag(_))
                    })
            }
            Self::Placed(_, placed) => !placed.float,
            _ => false,
        }
    }
}

impl<'a, 'b> Distributor<'a, 'b, '_, '_, '_> {
    /// Distributes content into the region.
    fn run(&mut self) -> Result<(), Stop> {
        // First, handle spill of a breakable block or paragraph.
        if let Some(spill) = self.composer.work.spill.take() {
            self.multi_spill(spill)?;
        }
        if let Some(spill) = self.composer.work.par.take() {
            self.par_lines(spill, false)?;
        }

        // If spill are taken care of, process children until no space is left
        // or no children are left.
        while let Some(child) = self.composer.work.head() {
            self.child(child)?;
            self.composer.work.advance();
        }

        Ok(())
    }

    /// Processes a single child.
    ///
    /// - Returns `Ok(())` if the child was successfully processed.
    /// - Returns `Err(Stop::Finish(_))` if a region break should be triggered.
    /// - Returns `Err(Stop::Relayout(_))` if the region needs to be relayouted
    ///   due to an insertion (float/footnote).
    /// - Returns `Err(Stop::Error(_))` if there was a fatal error.
    fn child(&mut self, child: &'b Child<'a>) -> Result<(), Stop> {
        match child {
            Child::Tag(tag) => self.tag(tag),
            Child::Rel(amount, weakness) => self.rel(*amount, *weakness),
            Child::Fr(fr, weakness) => self.fr(*fr, *weakness),
            Child::Line(line) => {
                self.clear(line.frame.height())?;
                self.line(line)?;
            }
            Child::Par(par) => self.par(par)?,
            Child::Single(single) => self.single(single)?,
            Child::Multi(multi) => self.multi(multi)?,
            Child::Placed(placed) => self.placed(placed)?,
            Child::Anchor => self.flush_tags(),
            Child::Flush => self.flush()?,
            Child::Break(weak) => self.break_(*weak)?,
        }
        Ok(())
    }

    /// Processes a tag.
    fn tag(&mut self, tag: &'a Tag) {
        self.composer.work.tags.push(tag);
    }

    /// Generate items for pending tags.
    fn flush_tags(&mut self) {
        if !self.composer.work.tags.is_empty() {
            let tags = &mut self.composer.work.tags;
            self.items.extend(tags.iter().copied().map(Item::Tag));
            tags.clear();
        }
    }

    /// Mark the amount of height used and reduce the region height accordingly.
    fn use_height(&mut self, amount: Abs) {
        self.regions.size.y -= amount;
        self.used.y += amount;
    }

    /// Processes relative spacing.
    fn rel(&mut self, amount: Rel<Abs>, weakness: u8) {
        let amount = amount.relative_to(self.regions.base().y);
        if weakness > 0 && !self.keep_weak_rel_spacing(amount, weakness) {
            return;
        }

        self.use_height(amount);
        self.items.push(Item::Abs(amount, weakness));
    }

    /// Processes fractional spacing.
    fn fr(&mut self, fr: Fr, weakness: u8) {
        if weakness > 0 && !self.keep_weak_fr_spacing(fr, weakness) {
            return;
        }

        // If we decided to keep the fr spacing, it's safe to trim previous
        // spacing as no stronger fr spacing can exist.
        self.trim_spacing();

        self.items.push(Item::Fr(fr, weakness, None));
    }

    /// Decides whether to keep weak spacing based on previous items. If there
    /// is a preceding weak spacing, it might be patched in place.
    fn keep_weak_rel_spacing(&mut self, amount: Abs, weakness: u8) -> bool {
        for item in self.items.iter_mut().rev() {
            match *item {
                // When previous weak relative spacing exists that's at most as
                // weak, we reuse the old item, set it to the maximum of both,
                // and discard the new item.
                Item::Abs(prev_amount, prev_weakness @ 1..) => {
                    if weakness <= prev_weakness
                        && (weakness < prev_weakness || amount > prev_amount)
                    {
                        *item = Item::Abs(amount, weakness);
                        self.use_height(amount - prev_amount);
                    }
                    return false;
                }
                // These are "peeked beyond" for spacing collapsing purposes.
                Item::Tag(_) | Item::Abs(_, 0) | Item::Placed(..) => {}
                // Any kind of fractional spacing destructs weak relative
                // spacing.
                Item::Fr(.., None) => return false,
                // These naturally support the spacing.
                Item::Frame(..) | Item::Fr(.., Some(_)) => return true,
            }
        }
        false
    }

    /// Decides whether to keep weak fractional spacing based on previous items.
    /// If there is a preceding weak spacing, it might be patched in place.
    fn keep_weak_fr_spacing(&mut self, fr: Fr, weakness: u8) -> bool {
        for item in self.items.iter_mut().rev() {
            match *item {
                // When previous weak fr spacing exists that's at most as weak,
                // we reuse the old item, set it to the maximum of both, and
                // discard the new item.
                Item::Fr(prev_fr, prev_weakness @ 1.., None) => {
                    if weakness <= prev_weakness
                        && (weakness < prev_weakness || fr > prev_fr)
                    {
                        *item = Item::Fr(fr, weakness, None);
                    }
                    return false;
                }
                // These are "peeked beyond" for spacing collapsing purposes.
                // Weak absolute spacing, in particular, will be trimmed once
                // we push the fractional spacing.
                Item::Tag(_) | Item::Abs(..) | Item::Placed(..) => {}
                // For weak + strong fr spacing, we keep both, same as for
                // weak + strong rel spacing.
                Item::Fr(.., None) => return true,
                // These naturally support the spacing.
                Item::Frame(..) | Item::Fr(.., Some(_)) => return true,
            }
        }
        false
    }

    /// Trims trailing weak spacing from the items.
    fn trim_spacing(&mut self) {
        for (i, item) in self.items.iter().enumerate().rev() {
            match *item {
                Item::Abs(amount, 1..) => {
                    self.use_height(-amount);
                    self.items.remove(i);
                    break;
                }
                Item::Fr(_, 1.., None) => {
                    self.items.remove(i);
                    break;
                }
                Item::Tag(_) | Item::Abs(..) | Item::Placed(..) => {}
                Item::Frame(..) | Item::Fr(..) => break,
            }
        }
    }

    /// The amount of trailing weak spacing.
    fn weak_spacing(&mut self) -> Abs {
        for item in self.items.iter().rev() {
            match *item {
                Item::Abs(amount, 1..) => return amount,
                Item::Tag(_) | Item::Abs(..) | Item::Placed(..) => {}
                Item::Frame(..) | Item::Fr(..) => break,
            }
        }
        Abs::zero()
    }

    /// Whether the amount fits into the remaining region, taking into account
    /// column balancing limits.
    pub fn fits(&self, amount: Abs) -> bool {
        self.regions.size.y.fits(amount)
            && self
                .target
                // Add elements as long as the balancing target is not reached. By not including
                // the amount itself here, we avoid protruding items to cumulate in the last column.
                .is_none_or(|target| target.fits(self.used.y))
    }

    /// The space needed above a frame so that its first baseline lands on the
    /// baseline grid.
    fn grid_shift(&self, frame: &Frame) -> Abs {
        self.grid
            .zip(first_baseline(frame))
            .map_or(Abs::zero(), |(grid, baseline)| grid.shift(self.used.y + baseline))
    }

    /// Processes a paragraph.
    fn par(&mut self, par: &'b ParChild<'a>) -> Result<(), Stop> {
        let spill = ParSpill { par, layout: par.default.clone(), next: 0 };
        self.par_lines(spill, true)
    }

    /// Distributes the lines of a paragraph, starting at `spill.next`.
    ///
    /// With `fresh`, the paragraph is the current child, else it is the
    /// spill of a paragraph that broke across regions.
    fn par_lines(
        &mut self,
        mut spill: ParSpill<'a, 'b>,
        fresh: bool,
    ) -> Result<(), Stop> {
        spill.layout = self.fit_par(spill.par, spill.layout, spill.next)?;
        let layout = spill.layout.clone();
        let first = spill.next;

        for (i, line) in layout.lines.iter().enumerate().skip(first) {
            if i > first {
                self.rel(spill.par.leading.into(), 5);
            }

            if let Err(stop) = self.line(line) {
                // If no line fit, the paragraph starts in the next region.
                if fresh && i == 0 {
                    return Err(stop);
                }
                spill.next = i;
                self.composer.work.par = Some(spill);
                if fresh {
                    self.composer.work.advance();
                }
                return Err(stop);
            }

            // The paragraph's drop cap may reach below its last line. Content
            // after the paragraph keeps clear of it.
            if i == 0
                && let Some(overhang) = layout.overhang
            {
                let top = self.used.y - line.frame.height();
                self.zones.push(Zone {
                    top,
                    bottom: top + overhang.bottom + overhang.clearance,
                    gap: overhang.gap,
                });
                self.beside_bottom.set_max(top + overhang.bottom);
            }
        }

        Ok(())
    }

    /// Lays out the lines of a paragraph anew if the lines from `from` on would
    /// land next to zones they don't keep clear of or if the region's width
    /// differs from the one the lines were laid out for.
    ///
    /// Where the lines land depends on their heights, which depend on how
    /// the text is broken into lines. The lines are thus laid out anew until
    /// they fit or a few attempts were made.
    fn fit_par(
        &mut self,
        par: &ParChild<'a>,
        mut layout: Rc<ParLayout>,
        from: usize,
    ) -> Result<Rc<ParLayout>, Stop> {
        let width = self.regions.size.x;
        for _ in 0..MAX_PAR_FITS {
            let gaps = self.line_gaps(&layout.lines, from, par.leading);
            let fits = (from..gaps.len().max(layout.request.insets.len())).all(|i| {
                gaps.get(i).copied().unwrap_or_default()
                    == layout.request.insets.get(i).copied().unwrap_or_default()
            });
            if fits && layout.width == width {
                break;
            }

            let mut insets: Vec<Gap> = (0..gaps.len().max(from))
                .map(|i| {
                    if i < from {
                        layout.request.insets.get(i).copied().unwrap_or_default()
                    } else {
                        gaps[i]
                    }
                })
                .collect();
            while insets.last().is_some_and(|gap| gap.is_zero()) {
                insets.pop();
            }

            let frozen = layout.ends[..from.min(layout.ends.len())].to_vec();
            let request = ParRequest { insets, frozen };
            layout = par.layout(self.composer.engine, width, request)?;
        }
        Ok(layout)
    }

    /// The space that each of the given lines of a paragraph must keep clear
    /// of when the lines from `from` on are distributed from the current
    /// position.
    fn line_gaps(&self, lines: &[LineChild], from: usize, leading: Abs) -> Vec<Gap> {
        let mut gaps = vec![Gap::default(); lines.len()];
        if self.zones.is_empty() {
            return gaps;
        }

        let bottom = self.used.y + self.regions.size.y;
        let mut y = self.used.y;
        for (i, line) in lines.iter().enumerate().skip(from) {
            if i > from {
                y += leading;
            }
            let shift = self
                .grid
                .zip(first_baseline(&line.frame))
                .map_or(Abs::zero(), |(grid, baseline)| grid.shift(y + baseline));
            let top = y + shift;
            if top >= bottom {
                break;
            }
            y = top + line.frame.height();
            gaps[i] = self.gap_at(top, y);
        }
        gaps
    }

    /// The space that content which spans the vertical range from `top` to
    /// `bottom` must keep clear of.
    fn gap_at(&self, top: Abs, bottom: Abs) -> Gap {
        let mut gap = Gap::default();
        for zone in self.zones.iter().filter(|zone| zone.overlaps(top, bottom)) {
            gap.left.set_max(zone.gap.left);
            gap.right.set_max(zone.gap.right);
        }
        gap
    }

    /// Processes a line of a paragraph.
    fn line(&mut self, line: &LineChild) -> Result<(), Stop> {
        let shift = self.grid_shift(&line.frame);

        // If the line doesn't fit and a followup region may improve things,
        // finish the region.
        if !self.fits(shift + line.frame.height()) && self.regions.may_progress() {
            return Err(Stop::Finish(Finish::Soft));
        }

        // If the line's need, which includes its own height and that of
        // following lines grouped by widow/orphan prevention, does not fit into
        // the current region, but does fit into the next region, finish the
        // region.
        if !self.fits(shift + line.need)
            && self
                .regions
                .iter()
                .nth(1)
                .is_some_and(|region| region.y.fits(line.need))
        {
            return Err(Stop::Finish(Finish::Soft));
        }

        self.frame(line.frame.clone(), line.align, Gap::default(), false, false)
    }

    /// Processes an unbreakable block.
    fn single(&mut self, single: &'b SingleChild<'a>) -> Result<(), Stop> {
        // Lay out the block.
        let mut frame = single.layout(
            self.composer.engine,
            Region::new(self.regions.base(), self.regions.expand),
        )?;

        // Next to zones, the block becomes narrower. As its height depends on
        // its width, it may then reach next to other zones, so it is laid out
        // anew until it fits or a few attempts were made.
        let mut gap = Gap::default();
        if single.fr.is_none() && !self.zones.is_empty() {
            for _ in 0..MAX_PAR_FITS {
                let top = self.used.y + self.grid_shift(&frame);
                let needed = self.gap_at(top, top + frame.height());
                if needed == gap {
                    break;
                }
                gap = needed;
                let mut base = self.regions.base();
                base.x = (base.x - gap.left - gap.right).max(Abs::zero());
                frame = single.layout(
                    self.composer.engine,
                    Region::new(base, self.regions.expand),
                )?;
            }
        }

        // Handle fractionally sized blocks.
        if let Some(fr) = single.fr {
            self.composer.footnotes(
                &self.regions,
                &frame,
                Abs::zero(),
                false,
                Migration::ALLOW,
            )?;
            self.flush_tags();
            self.items.push(Item::Fr(fr, 0, Some(single)));
            return Ok(());
        }

        // If the block doesn't fit and a followup region may improve things,
        // finish the region.
        let shift = self.grid_shift(&frame);
        if !self.fits(shift + frame.height()) && self.regions.may_progress() {
            return Err(Stop::Finish(Finish::Soft));
        }

        self.frame(frame, single.align, gap, single.sticky, false)
    }

    /// Processes a breakable block.
    fn multi(&mut self, multi: &'b MultiChild<'a>) -> Result<(), Stop> {
        // A breakable block becomes narrower next to zones if it fits beside
        // them in full. Otherwise, it keeps clear of zones by moving below
        // them and breaking before the next one.
        if !self.zones.is_empty() && self.multi_beside(multi)? {
            return Ok(());
        }
        self.clear(Abs::zero())?;
        let mut pod = self.regions;
        pod.size.y.set_min(self.next_zone());

        // For column balancing, reduce the region size for layout.
        if let Some(lim) = self.target {
            let remaining = lim - self.used.y;
            pod.size.y.set_min(remaining);
        }

        // Skip directly if the region is already (over)full. `line` and
        // `single` implicitly do this through their `fits` checks.
        if pod.is_full() {
            return Err(Stop::Finish(Finish::Soft));
        }

        // Lay out the block. If its first baseline must move down onto the
        // grid, lay it out again with the space that remains below the shift.
        let (mut frame, mut spill) = multi.layout(self.composer.engine, pod)?;
        let shift = self.grid_shift(&frame);
        if !shift.is_zero() {
            if !self.fits(shift) && self.regions.may_progress() {
                return Err(Stop::Finish(Finish::Soft));
            }
            pod.size.y = (pod.size.y - shift).max(Abs::zero());
            (frame, spill) = multi.layout(self.composer.engine, pod)?;
        }

        if frame.is_empty()
            && spill.as_ref().is_some_and(|s| s.exist_non_empty_frame)
            && self.regions.may_progress()
        {
            // If the first frame is empty, but there are non-empty frames in
            // the spill, the whole child should be put in the next region to
            // avoid any invisible orphans at the end of this region.
            return Err(Stop::Finish(Finish::Soft));
        }

        self.frame(frame, multi.align, Gap::default(), multi.sticky, true)?;

        // If the block didn't fully fit into the current region, save it into
        // the `spill` and finish the region.
        if let Some(spill) = spill {
            self.composer.work.spill = Some(spill);
            self.composer.work.advance();
            return Err(Stop::Finish(Finish::Soft));
        }

        Ok(())
    }

    /// Distributes a breakable block narrower next to the zones it lands next
    /// to, if it ends beside them without breaking. Returns whether it did.
    fn multi_beside(&mut self, multi: &'b MultiChild<'a>) -> Result<bool, Stop> {
        let mut pod = self.regions;
        if let Some(lim) = self.target {
            pod.size.y.set_min(lim - self.used.y);
        }
        if pod.is_full() {
            return Ok(false);
        }

        let mut gap = Gap::default();
        let (mut frame, mut spill) = multi.layout(self.composer.engine, pod)?;
        for _ in 0..MAX_PAR_FITS {
            let top = self.used.y + self.grid_shift(&frame);
            let needed = self.gap_at(top, top + frame.height());
            if needed == gap {
                break;
            }
            gap = needed;
            pod.size.x = (self.regions.size.x - gap.left - gap.right).max(Abs::zero());
            (frame, spill) = multi.layout(self.composer.engine, pod)?;
        }

        let shift = self.grid_shift(&frame);
        let top = self.used.y + shift;
        let bottom = top + frame.height();
        let beside = self
            .zones
            .iter()
            .filter(|zone| zone.overlaps(top, bottom))
            .any(|zone| zone.bottom >= bottom);
        if gap.is_zero()
            || spill.is_some()
            || !beside
            || self.gap_at(top, bottom) != gap
            || !self.fits(shift + frame.height())
        {
            return Ok(false);
        }

        self.frame(frame, multi.align, gap, multi.sticky, true)?;
        Ok(true)
    }

    /// Processes spillover from a breakable block.
    fn multi_spill(&mut self, spill: MultiSpill<'a, 'b>) -> Result<(), Stop> {
        if let Err(stop) = self.clear(Abs::zero()) {
            self.composer.work.spill = Some(spill);
            return Err(stop);
        }
        let mut pod = self.regions;
        pod.size.y.set_min(self.next_zone());

        // For column balancing, reduce the region size for layout.
        if let Some(lim) = self.target {
            let remaining = lim - self.used.y;
            pod.size.y.set_min(remaining);
        }

        // Skip directly if the region is already (over)full.
        if pod.is_full() {
            self.composer.work.spill = Some(spill);
            return Err(Stop::Finish(Finish::Soft));
        }

        // Lay out the spilled remains. If their first baseline must move down
        // onto the grid, lay them out again with the space that remains below
        // the shift.
        let align = spill.align();
        let (mut frame, mut rest) = spill.clone().layout(self.composer.engine, pod)?;
        let shift = self.grid_shift(&frame);
        if !shift.is_zero() {
            if !self.fits(shift) && self.regions.may_progress() {
                self.composer.work.spill = Some(spill);
                return Err(Stop::Finish(Finish::Soft));
            }
            pod.size.y = (pod.size.y - shift).max(Abs::zero());
            (frame, rest) = spill.layout(self.composer.engine, pod)?;
        }
        let spill = rest;
        self.frame(frame, align, Gap::default(), false, true)?;

        // If there's still more, save it into the `spill` and finish the
        // region.
        if let Some(spill) = spill {
            self.composer.work.spill = Some(spill);
            return Err(Stop::Finish(Finish::Soft));
        }

        Ok(())
    }

    /// Processes an in-flow frame, generated from a line or block.
    fn frame(
        &mut self,
        frame: Frame,
        align: Axes<FixedAlignment>,
        gap: Gap,
        sticky: bool,
        breakable: bool,
    ) -> Result<(), Stop> {
        // If the frame is sticky and we haven't remembered a preceding sticky
        // element, make a checkpoint which we can restore should we end on
        // this sticky element.
        //
        // The first sticky block within consecutive sticky blocks determines
        // whether this group of sticky blocks has stickiness disabled or not.
        //
        // The criteria used here is: if migrating this group of sticky blocks
        // together with the "attached" block can't improve the lack of space,
        // since we're at the start of the region, then we don't do so, and
        // stickiness is disabled (at least, for this region). Otherwise,
        // migration is allowed.
        //
        // Note that, since the whole region is checked, this ensures sticky
        // blocks at the top of a block - but not necessarily of the page - can
        // still be migrated.
        if sticky
            && self.sticky.is_none()
            && *self.stickable.get_or_insert_with(|| self.regions.may_progress())
        {
            self.sticky = Some(self.snapshot());
        }

        // Handle footnotes.
        //
        // This must happen before we forget a previous sticky snapshot below.
        // If a non-sticky frame's footnote doesn't fit, the frame and any
        // preceding sticky blocks attached to it need to migrate to the next
        // region together. Resetting the sticky state first would then strand
        // those sticky blocks in this region.
        let shift = self.grid_shift(&frame);
        self.composer.footnotes(
            &self.regions,
            &frame,
            shift + frame.height(),
            breakable,
            Migration::ALLOW,
        )?;

        if !sticky && !frame.is_empty() {
            // If the frame isn't sticky, we can forget a previous snapshot. We
            // interrupt a group of sticky blocks, if there was one, so we reset
            // the saved stickable check for the next group of sticky blocks.
            self.sticky = None;
            self.stickable = None;
        }

        // Move the frame's baseline onto the grid with hard spacing.
        if !shift.is_zero() {
            self.use_height(shift);
            self.items.push(Item::Abs(shift, 0));
        }

        // Push an item for the frame.
        self.use_height(frame.height());
        self.used.x.set_max(gap.left + frame.width() + gap.right);
        self.flush_tags();
        self.items.push(Item::Frame(frame, align, gap));
        Ok(())
    }

    /// Moves down below the zones that content spanning `height` from the
    /// current position would land next to.
    fn clear(&mut self, height: Abs) -> Result<(), Stop> {
        let mut y = self.used.y;
        while let Some(bottom) = self
            .zones
            .iter()
            .filter(|zone| zone.covers(y) || zone.overlaps(y, y + height))
            .map(|zone| zone.bottom)
            .max()
            .filter(|&bottom| bottom > y)
        {
            y = bottom;
        }

        let amount = y - self.used.y;
        if amount <= Abs::zero() {
            return Ok(());
        }
        if !self.fits(amount) && self.regions.may_progress() {
            return Err(Stop::Finish(Finish::Soft));
        }
        self.use_height(amount);
        self.items.push(Item::Abs(amount, 0));
        Ok(())
    }

    /// The space from the current position to the top of the next zone below
    /// it.
    fn next_zone(&self) -> Abs {
        self.zones
            .iter()
            .filter(|zone| zone.top > self.used.y)
            .map(|zone| zone.top - self.used.y)
            .min()
            .unwrap_or(Abs::inf())
    }

    /// Processes an absolutely or floatingly placed child.
    fn placed(&mut self, placed: &'b PlacedChild<'a>) -> Result<(), Stop> {
        if placed.wrap && placed.align_y == Smart::Custom(None) {
            self.wrap(placed)?;
        } else if placed.float {
            // If the element is floatingly placed, let the composer handle it.
            // It might require relayout because the area available for
            // distribution shrinks. We make the spacing occupied by weak
            // spacing temporarily available again because it can collapse if it
            // ends up at a break due to the float.
            let weak_spacing = self.weak_spacing();
            self.use_height(-weak_spacing);
            self.composer.float(
                placed,
                &self.regions,
                self.has_frame(),
                Migration::ALLOW,
            )?;
            self.use_height(weak_spacing);
        } else {
            let frame = placed.layout(self.composer.engine, self.regions.base())?;
            self.composer.footnotes(
                &self.regions,
                &frame,
                Abs::zero(),
                true,
                Migration::ALLOW,
            )?;
            self.flush_tags();
            self.items.push(Item::Placed(frame, placed));
        }
        Ok(())
    }

    /// Processes a float that text wraps around and that has no vertical
    /// alignment. It starts at the current position, unless it doesn't fit
    /// there. Then, the composer puts it at the top of the next column.
    fn wrap(&mut self, placed: &'b PlacedChild<'a>) -> Result<(), Stop> {
        if !self.composer.work.floats.is_empty() {
            self.composer.work.floats.push(placed);
            return Ok(());
        }

        let frame = placed.layout(self.composer.engine, self.regions.base())?;
        if !self.regions.size.y.fits(frame.height()) && self.regions.may_progress() {
            self.composer.work.floats.push(placed);
            return Ok(());
        }

        self.composer.footnotes(
            &self.regions,
            &frame,
            Abs::zero(),
            false,
            Migration::ALLOW,
        )?;

        let top = self.used.y;
        self.zones.push(Zone {
            top,
            bottom: top + frame.height() + placed.clearance,
            gap: wrap_gap(placed, &frame),
        });
        self.beside_bottom.set_max(top + frame.height());
        self.flush_tags();
        self.items.push(Item::Placed(frame, placed));
        Ok(())
    }

    /// Processes a float flush.
    fn flush(&mut self) -> Result<(), Stop> {
        // If there are still pending floats, finish the region instead of
        // adding more content to it.
        if !self.composer.work.floats.is_empty() {
            return Err(Stop::Finish(Finish::Soft));
        }
        Ok(())
    }

    /// Processes a column break.
    fn break_(&mut self, weak: bool) -> Result<(), Stop> {
        // If there is a region to break into, break into it.
        if (!weak || !self.items.is_empty())
            && (!self.regions.backlog.is_empty() || self.regions.last.is_some())
        {
            self.composer.work.advance();
            return Err(Stop::Finish(Finish::Forced));
        }
        Ok(())
    }

    /// Arranges the produced items into an output frame.
    ///
    /// This performs alignment and resolves fractional spacing and blocks.
    fn finalize(
        mut self,
        region: Region,
        init: DistributionSnapshot<'a, 'b>,
        forced: bool,
    ) -> SourceResult<(Frame, Abs)> {
        if forced {
            // If this is the very end of the flow, flush pending tags.
            self.flush_tags();
        } else if !self.items.is_empty() && self.items.iter().all(Item::migratable) {
            // Restore the initial state of all items are migratable.
            self.restore(init);
        } else {
            // If we ended on a sticky block, but are not yet at the end of
            // the flow, restore the saved checkpoint to move the sticky
            // suffix to the next region.
            if let Some(snapshot) = self.sticky.take() {
                self.restore(snapshot);
            }
        }

        self.trim_spacing();

        // The region encloses the content that in-flow content keeps clear of.
        if self.used.y < self.beside_bottom {
            let amount = self.beside_bottom - self.used.y;
            self.items.push(Item::Abs(amount, 0));
            self.used.y += amount;
        }

        let used_height_without_fr = self.used.y;

        // Determine the sum of fractionals.
        let mut frs = Fr::zero();
        let mut has_fr_child = false;
        for item in &self.items {
            if let Item::Fr(v, _, child) = item {
                frs += *v;
                has_fr_child |= child.is_some();
            }
        }

        // When we have fractional spacing, occupy the remaining space with it.
        let mut fr_space = Abs::zero();
        if !frs.is_zero() && region.size.y.is_finite() {
            fr_space = region.size.y - self.used.y;
            self.used.y = region.size.y;
        }

        // With a baseline grid, fractional spacing and alignment only move
        // content by whole grid steps, so that it stays on the grid.
        let grid = self.grid;
        let snap = |amount: Abs| grid.map_or(amount, |grid| grid.floor(amount));
        let share = |v: Fr| snap(v.share(frs, fr_space));

        // Lay out fractionally sized blocks.
        let mut fr_frames = vec![];
        if has_fr_child {
            for item in &self.items {
                let Item::Fr(v, _, Some(single)) = item else { continue };
                let length = share(*v);
                let pod = Region::new(Size::new(region.size.x, length), region.expand);
                let frame = single.layout(self.composer.engine, pod)?;
                self.used.x.set_max(frame.width());
                fr_frames.push(frame);
            }
        }

        // Also consider the width of insertions for alignment.
        if !region.expand.x {
            self.used.x.set_max(self.composer.insertion_width());
        }

        // Determine the region's size.
        let size = region.expand.select(region.size, self.used.min(region.size));
        let free = size.y - self.used.y;

        let mut output = Frame::soft(size);
        let mut ruler = FixedAlignment::Start;
        let mut offset = Abs::zero();
        let mut fr_frames = fr_frames.into_iter();

        // Position all items.
        let mut baseline_set = false;
        for item in self.items {
            match item {
                Item::Tag(tag) => {
                    let y = offset + snap(ruler.position(free));
                    let pos = Point::with_y(y);
                    output.push(pos, FrameItem::Tag(tag.clone()));
                }
                Item::Abs(v, _) => {
                    offset += v;
                }
                Item::Fr(v, _, single) => {
                    let length = share(v);
                    if let Some(single) = single {
                        let frame = fr_frames.next().unwrap();
                        let x = single.align.x.position(size.x - frame.width());
                        let pos = Point::new(x, offset);
                        output.push_frame(pos, frame);
                    }
                    offset += length;
                }
                Item::Frame(frame, align, gap) => {
                    ruler = ruler.max(align.y);

                    let free_x = size.x - gap.left - gap.right - frame.width();
                    let x = gap.left + align.x.position(free_x);
                    let y = offset + snap(ruler.position(free));
                    let pos = Point::new(x, y);
                    offset += frame.height();

                    // The baseline of the whole region will be the set to the
                    // baseline of the first in-flow frame. For example, of the
                    // first paragraph, if there is more than one. But also,
                    // inside the paragraph itself, this will be the first line
                    // (since each line is laid out as a separate frame).
                    if !baseline_set {
                        if frame.has_baseline() {
                            output.set_baseline(y + frame.baseline());
                        }
                        baseline_set = true;
                    }

                    output.push_frame(pos, frame);
                }
                Item::Placed(frame, placed) => {
                    let x = placed.align_x.position(size.x - frame.width());
                    let y = match placed.align_y.unwrap_or_default() {
                        Some(align) => align.position(size.y - frame.height()),
                        _ => offset + snap(ruler.position(free)),
                    };

                    let pos = Point::new(x, y)
                        + placed.delta.zip_map(size, Rel::relative_to).to_point();

                    output.push_frame(pos, frame);
                }
            }
        }

        Ok((output, used_height_without_fr))
    }

    /// Whether we already distributed an in-flow frame into this region.
    fn has_frame(&self) -> bool {
        self.items.iter().any(|item| matches!(item, Item::Frame(..)))
    }

    /// Create a snapshot of the work and items.
    fn snapshot(&self) -> DistributionSnapshot<'a, 'b> {
        DistributionSnapshot {
            work: self.composer.work.clone(),
            items: self.items.len(),
            used: self.used,
            zones: self.zones.len(),
            beside_bottom: self.beside_bottom,
        }
    }

    /// Restore a snapshot of the work and items.
    fn restore(&mut self, snapshot: DistributionSnapshot<'a, 'b>) {
        *self.composer.work = snapshot.work;
        self.items.truncate(snapshot.items);
        self.used = snapshot.used;
        self.zones.truncate(snapshot.zones);
        self.beside_bottom = snapshot.beside_bottom;
    }
}

/// The first baseline of a frame: its own, if it has one, or else the topmost
/// baseline of the text it contains, like the first line of a list or the
/// caption of a figure.
fn first_baseline(frame: &Frame) -> Option<Abs> {
    if frame.has_baseline() {
        return Some(frame.baseline());
    }

    frame
        .items()
        .filter_map(|(pos, item)| match item {
            FrameItem::Text(_) => Some(pos.y),
            FrameItem::Group(group) if group.transform.is_identity() => {
                first_baseline(&group.frame).map(|baseline| pos.y + baseline)
            }
            _ => None,
        })
        .reduce(Abs::min)
}
