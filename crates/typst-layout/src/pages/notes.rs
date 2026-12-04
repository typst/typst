use typst_library::diag::{SourceResult, warning};
use typst_library::engine::Engine;
use typst_library::foundations::StyleChain;
use typst_library::introspection::Locator;
use typst_library::layout::{
    Abs, Axes, Dir, Frame, FrameParent, Inherit, MarginNoteElem, MarginNoteSide, Point,
    Region, Sides, Size,
};
use typst_library::model::ParElem;
use typst_library::text::TextElem;
use typst_syntax::Span;

use crate::find::find_in_frame;

/// A margin note that is laid out, but not yet positioned on its page.
///
/// The physical side of the note is only known once the page number is known,
/// so the note is positioned in [`place_margin_notes`] during finalization.
#[derive(Clone)]
pub struct MarginNote {
    /// The baseline of the line with the note's anchor, relative to the top of
    /// the page's text area.
    anchor: Abs,
    side: MarginNoteSide,
    dy: Abs,
    gap: Abs,
    /// The space to keep between this note and the next one on the same side.
    spacing: Abs,
    span: Span,
    /// The note laid out for a page whose inside margin is on the left.
    frame: Frame,
    /// The note laid out for a page whose inside margin is on the right, if
    /// the note's margin has a different width there.
    swapped: Option<Frame>,
}

/// Lays out the margin notes whose anchors are in the page's text area.
pub fn layout_margin_notes(
    engine: &mut Engine,
    inner: &Frame,
    styles: StyleChain,
    margin: Sides<Abs>,
    two_sided: bool,
) -> SourceResult<Vec<MarginNote>> {
    let mut notes = vec![];
    for (anchor, elem) in find_in_frame::<MarginNoteElem>(inner) {
        let side = elem.side.get(styles).unwrap_or_else(|| {
            if two_sided {
                MarginNoteSide::Outside
            } else if styles.resolve(TextElem::dir) == Dir::RTL {
                MarginNoteSide::Left
            } else {
                MarginNoteSide::Right
            }
        });
        let gap = elem.gap.resolve(styles);

        // On a page whose inside margin is on the right, the two-sided
        // margins trade places and the inside and outside notes switch sides.
        let width = |swap: bool| {
            let (left, right) = if two_sided && swap {
                (margin.right, margin.left)
            } else {
                (margin.left, margin.right)
            };
            let width = if side.is_left(swap) { left } else { right };
            (width - gap).max(Abs::zero())
        };

        let loc = elem.location().unwrap();
        let mut layout = |width: Abs| -> SourceResult<Frame> {
            let mut frame = crate::layout_frame(
                engine,
                &elem.body,
                Locator::synthesize(loc),
                styles,
                Region::new(Size::new(width, Abs::inf()), Axes::new(true, false)),
            )?;
            frame.set_parent(FrameParent::new(loc, Inherit::No));
            Ok(frame)
        };

        let frame = layout(width(false))?;
        let swapped = match width(true) {
            other if other != width(false) => Some(layout(other)?),
            _ => None,
        };

        notes.push(MarginNote {
            anchor,
            side,
            dy: elem.dy.resolve(styles),
            gap,
            spacing: styles.resolve(ParElem::spacing),
            span: elem.span(),
            frame,
            swapped,
        });
    }

    Ok(notes)
}

/// Positions margin notes in the frame of a full page.
///
/// Notes on the same side are stacked from top to bottom. A note that would
/// overlap the previous one moves down.
pub fn place_margin_notes(
    engine: &mut Engine,
    page: &mut Frame,
    notes: Vec<MarginNote>,
    margin: Sides<Abs>,
    swap: bool,
) {
    // The notes on the right side and on the left side, with their preferred
    // vertical positions.
    let mut sides: [Vec<(Abs, MarginNote)>; 2] = [vec![], vec![]];
    for mut note in notes {
        if swap && let Some(swapped) = note.swapped.take() {
            note.frame = swapped;
        }
        let baseline =
            if note.frame.has_baseline() { note.frame.baseline() } else { Abs::zero() };
        let top = margin.top + note.anchor + note.dy - baseline;
        sides[note.side.is_left(swap) as usize].push((top, note));
    }

    let limit = page.height() - margin.bottom;
    for (left, mut notes) in [false, true].into_iter().zip(sides) {
        notes.sort_by_key(|&(top, _)| top);

        let mut next = Abs::zero();
        for (top, MarginNote { gap, spacing, span, frame, .. }) in notes {
            let y = top.max(next);
            next = y + frame.height() + spacing;
            if y + frame.height() > limit {
                engine.sink.warn(warning!(
                    span, "margin note does not fit on its page";
                    hint: "try shortening the note or the notes before it";
                ));
            }

            let x = if left {
                margin.left - gap - frame.width()
            } else {
                page.width() - margin.right + gap
            };
            page.push_frame(Point::new(x, y), frame);
        }
    }
}
