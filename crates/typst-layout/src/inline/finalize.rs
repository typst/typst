use typst_library::introspection::SplitLocator;
use typst_utils::Numeric;

use super::*;

/// Turns the selected lines into frames.
#[typst_macros::time]
pub fn finalize(
    engine: &mut Engine,
    p: &Preparation,
    lines: &[Line],
    shape: &ParShape,
    region: Size,
    expand: bool,
    locator: &mut SplitLocator<'_>,
) -> SourceResult<Fragment> {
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
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let insets = shape.line(i);
            commit(engine, p, line, insets, width, region.y, locator, &mut active_links)
        })
        .collect::<SourceResult<_>>()
        .map(Fragment::frames)
}
