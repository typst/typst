use typst_library::diag::warning;
use typst_library::introspection::SplitLocator;
use typst_library::layout::{Frame, Point};
use typst_utils::Numeric;

use super::*;

/// Turns the selected lines into frames.
#[typst_macros::time]
#[expect(clippy::too_many_arguments)]
pub fn finalize(
    engine: &mut Engine,
    p: &Preparation,
    lines: &[Line],
    shape: &ParShape,
    drop_cap: Option<DropCap>,
    region: Size,
    expand: bool,
    locator: &mut SplitLocator<'_>,
) -> SourceResult<ParLines> {
    // Determine the resulting width: Full width of the region if we should
    // expand or there's fractional spacing, fit-to-width otherwise.
    let width = if !region.x.is_finite()
        || (!expand && lines.iter().all(|line| line.fr().is_zero()))
    {
        region.x.min(
            lines
                .iter()
                .enumerate()
                .map(|(i, line)| {
                    let insets = shape.line(i);
                    insets.start + line.width + insets.end
                })
                .max()
                .unwrap_or_default(),
        )
    } else {
        region.x
    };

    // Keep track of active links across lines, as some links might span
    // multiple lines.
    //
    // The list of active links starts with those that began before the
    // paragraph started.
    let mut active_links = p.initial_events.iter().map(|x| &**x).collect::<Vec<_>>();

    // Stack the lines into one frame per region.
    let mut frames = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let insets = shape.line(i);
            commit(engine, p, line, insets, width, region.y, locator, &mut active_links)
        })
        .collect::<SourceResult<Vec<_>>>()?;

    let overhang =
        drop_cap.and_then(|cap| place_drop_cap(engine, p, cap, lines.len(), &mut frames));

    let ends = lines.iter().map(|line| line.end).collect();
    Ok(ParLines { frames, ends, overhang })
}

/// Hangs the drop cap from the first line so that it extends down over the
/// following lines without making the first line taller.
fn place_drop_cap(
    engine: &mut Engine,
    p: &Preparation,
    cap: DropCap,
    lines: usize,
    frames: &mut [Frame],
) -> Option<Overhang> {
    if lines < cap.lines {
        engine.sink.warn(warning!(
            cap.span,
            "drop cap spans more lines than its paragraph has";
            hint: "it may overlap the content below the paragraph";
        ));
    }

    let first = frames.first_mut()?;
    let (x, gap) = match p.config.dir {
        Dir::RTL => (
            first.width() - cap.frame.width(),
            Gap { left: Abs::zero(), right: cap.inset },
        ),
        _ => (Abs::zero(), Gap { left: cap.inset, right: Abs::zero() }),
    };
    let y = first.baseline() - cap.top;
    let bottom = y + cap.frame.height();
    first.prepend_frame(Point::new(x, y), cap.frame);
    Some(Overhang { bottom, gap })
}
