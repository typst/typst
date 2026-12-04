use std::num::NonZeroUsize;

use typst_library::diag::SourceResult;
use typst_library::engine::Engine;
use typst_library::foundations::{Content, NativeElement, Packed, Smart, StyleChain};
use typst_library::introspection::{
    Counter, CounterUpdate, Location, SplitLocator, Tag, TagFlags,
};
use typst_library::layout::{Abs, FixedAlignment, Frame, FrameItem, Point, Size};
use typst_library::math::{
    EquationElem, EquationLineInfo, EquationNumber, EquationNumberingMode,
};
use typst_library::model::{Numbering, Refable};
use typst_syntax::Span;
use typst_utils::NonZeroExt;

use super::run::MathRunFrameBuilder;
use super::{Clearance, NumberPlacement, away_from, clearance};

/// The numbers that a block-level equation displays.
pub enum EquationNumbers {
    /// One number for the whole equation.
    Whole(Content),
    /// The numbers of the equation's rows, in row order. Rows without a number
    /// have `None`.
    Rows(Vec<Option<Content>>),
}

/// How a line of an equation is numbered.
enum LineNumber {
    None,
    Counter,
    Tag(Content),
}

/// The flags of the tags that make equation numbers and their counter updates
/// visible to introspection.
const FLAGS: TagFlags = TagFlags { introspectable: true, tagged: false };

/// Determines the numbers a block-level equation displays.
///
/// In the `by-line` and `by-label` modes, this also records the numbers for
/// introspection: It adds the tags of their counter updates and of
/// [`EquationNumber`] elements to the rows. A row's number element encloses
/// the row, so that it encloses the row's line markers.
pub fn prepare_numbers(
    elem: &Packed<EquationElem>,
    engine: &mut Engine,
    locator: &mut SplitLocator,
    styles: StyleChain,
    numbering: &Numbering,
    lines: &[EquationLineInfo],
    rows: &mut [(Frame, Point)],
) -> SourceResult<Option<EquationNumbers>> {
    let span = elem.span();
    let counter = Counter::of(EquationElem::ELEM);
    let mode = elem.numbering_mode.get(styles);
    if mode == EquationNumberingMode::ByEquation {
        let number = counter.display_at(
            engine,
            elem.location().unwrap(),
            styles,
            numbering,
            span,
        )?;
        return Ok(Some(EquationNumbers::Whole(number.spanned(span))));
    }

    let kinds: Vec<LineNumber> = (0..rows.len())
        .map(|i| {
            let Some(line) = lines.get(i) else { return LineNumber::None };
            match &line.number {
                Smart::Custom(None) => LineNumber::None,
                Smart::Custom(Some(tag)) => LineNumber::Tag(tag.clone()),
                Smart::Auto if mode == EquationNumberingMode::ByLine || line.labelled => {
                    LineNumber::Counter
                }
                Smart::Auto => LineNumber::None,
            }
        })
        .collect();

    let mut tagger = Tagger {
        engine,
        locator,
        span,
        numbering,
        supplement: elem.supplement(),
    };

    if kinds.iter().all(|kind| matches!(kind, LineNumber::None)) {
        // A labelled equation without numbered lines has one number, like in
        // the `by-equation` mode.
        let Some((first, _)) = rows.first_mut() else { return Ok(None) };
        if mode != EquationNumberingMode::ByLabel || elem.label().is_none() {
            return Ok(None);
        }

        let mut items = tagger.step(NonZeroUsize::ONE);
        let (start, end, loc) = tagger.number(None);
        items.extend([start, end]);
        first.prepend_multiple(items.into_iter().map(|item| (Point::zero(), item)));

        let number = counter.display_at(tagger.engine, loc, styles, numbering, span)?;
        return Ok(Some(EquationNumbers::Whole(number.spanned(span))));
    }

    // Lines count below a shared number for the whole equation if the
    // numbering has a second level for them.
    let counted = kinds
        .iter()
        .filter(|kind| matches!(kind, LineNumber::Counter))
        .count();
    let grouped = counted >= 2
        && matches!(numbering, Numbering::Pattern(pattern) if pattern.pieces() >= 2);
    let level = NonZeroUsize::new(if grouped { 2 } else { 1 }).unwrap();

    let mut numbers = Vec::with_capacity(rows.len());
    for ((row, _), kind) in rows.iter_mut().zip(kinds) {
        let (tag, mut items) = match kind {
            LineNumber::None => {
                numbers.push(None);
                continue;
            }
            LineNumber::Counter => (None, tagger.step(level)),
            LineNumber::Tag(tag) => (Some(tag), vec![]),
        };

        let (start, end, loc) = tagger.number(tag.clone());
        items.push(start);
        row.prepend_multiple(items.into_iter().map(|item| (Point::zero(), item)));
        row.push(Point::zero(), end);

        numbers.push(Some(match tag {
            Some(tag) => tag,
            None => counter
                .display_at(tagger.engine, loc, styles, numbering, span)?
                .spanned(span),
        }));
    }

    if grouped && let Some((first, _)) = rows.first_mut() {
        let mut items = tagger.step(NonZeroUsize::ONE);
        let (start, end, _) = tagger.number(None);
        items.extend([start, end]);
        first.prepend_multiple(items.into_iter().map(|item| (Point::zero(), item)));
    }

    Ok(Some(EquationNumbers::Rows(numbers)))
}

/// Creates the tags of equation numbers and their counter updates.
struct Tagger<'a, 'e, 'l> {
    engine: &'a mut Engine<'e>,
    locator: &'a mut SplitLocator<'l>,
    span: Span,
    numbering: &'a Numbering,
    supplement: Content,
}

impl Tagger<'_, '_, '_> {
    /// The tags of an update that steps the equation counter at the level.
    fn step(&mut self, level: NonZeroUsize) -> Vec<FrameItem> {
        let update =
            Counter::of(EquationElem::ELEM).update(self.span, CounterUpdate::Step(level));
        let (update, loc, key) = self.locate(update);
        vec![
            FrameItem::Tag(Tag::Start(update, FLAGS)),
            FrameItem::Tag(Tag::End(loc, key, FLAGS)),
        ]
    }

    /// The start and end tags of a number and its location.
    fn number(&mut self, tag: Option<Content>) -> (FrameItem, FrameItem, Location) {
        let number =
            EquationNumber::new(self.numbering.clone(), self.supplement.clone(), tag)
                .pack()
                .spanned(self.span);
        let (number, loc, key) = self.locate(number);
        (
            FrameItem::Tag(Tag::Start(number, FLAGS)),
            FrameItem::Tag(Tag::End(loc, key, FLAGS)),
            loc,
        )
    }

    /// Gives the element a location.
    fn locate(&mut self, mut elem: Content) -> (Content, Location, u128) {
        let key = typst_utils::hash128(&elem);
        let loc = self.locator.next_location(self.engine, key, elem.span());
        elem.set_location(loc);
        (elem, loc, key)
    }
}

/// Places the numbers of an equation's rows beside them.
///
/// Each number sits on the baseline of its row. Like the number of a whole
/// equation, it keeps clear of the equation: The equation moves away from the
/// numbers as far as the region allows, and a number that still lacks room
/// goes onto a line of its own, above its row for numbers at the start and
/// below it for numbers at the end.
pub fn add_row_numbers(
    equation_builder: MathRunFrameBuilder,
    numbers: Vec<Option<Frame>>,
    number_width: Abs,
    number_side: FixedAlignment,
    placement: NumberPlacement,
) -> Frame {
    let NumberPlacement { gutter, leading, .. } = placement;
    let equation_width = equation_builder.size.x;
    let width = placement.frame_width(equation_width, number_width);
    let equation_x =
        placement.equation_x(width, equation_width, number_width, number_side);

    let rows = &equation_builder.frames;
    let mut shift = Abs::zero();
    let mut detached = vec![false; rows.len()];
    for (i, ((row, pos), number)) in rows.iter().zip(&numbers).enumerate() {
        let Some(number) = number else { continue };
        let top = pos.y + row.baseline() - number.baseline();
        match clearance(rows, equation_x, width, number, number_side, top, gutter) {
            Clearance::Free => {}
            Clearance::Shift(needed) => shift = shift.max(needed),
            Clearance::Blocked => detached[i] = true,
        }
    }

    // Lay the rows out from the top, making room for detached numbers.
    let x = equation_x + away_from(number_side, shift);
    let mut placed_rows = Vec::with_capacity(rows.len());
    let mut placed_numbers = vec![];
    let mut inserted = Abs::zero();
    let mut baseline = None;
    let rows = equation_builder.frames.into_iter();
    for ((row, pos), (number, detached)) in rows.zip(numbers.into_iter().zip(detached)) {
        let mut y = pos.y + inserted;
        if let Some(number) = number {
            let number_x = number_side.position(width - number.width());
            let number_y = if !detached {
                y + row.baseline() - number.baseline()
            } else if number_side == FixedAlignment::Start {
                let number_y = y;
                y += number.height() + leading;
                number_y
            } else {
                y + row.height() + leading
            };
            if detached {
                inserted += number.height() + leading;
            }
            placed_numbers.push((Point::new(number_x, number_y), number));
        }
        if placed_rows.is_empty() && row.has_baseline() {
            baseline = Some(y + row.baseline());
        }
        placed_rows.push((Point::new(x + pos.x, y), row));
    }

    // Grow the frame to encompass numbers that are taller than their rows.
    let height = equation_builder.size.y + inserted;
    let placed = placed_rows.into_iter().chain(placed_numbers).collect::<Vec<_>>();
    let top = placed.iter().map(|(pos, _)| pos.y).fold(Abs::zero(), Abs::min);
    let bottom = placed
        .iter()
        .map(|(pos, frame)| pos.y + frame.height())
        .fold(height, Abs::max);

    let mut frame = Frame::soft(Size::new(width, bottom - top));
    if let Some(baseline) = baseline {
        frame.set_baseline(baseline - top);
    }
    for (pos, sub) in placed {
        frame.push_frame(pos - Point::with_y(top), sub);
    }
    frame
}
