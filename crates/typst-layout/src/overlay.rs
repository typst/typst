use typst_library::diag::SourceResult;
use typst_library::engine::Engine;
use typst_library::foundations::{Packed, StyleChain};
use typst_library::introspection::Locator;
use typst_library::layout::{Abs, Axes, Frame, OverlayElem, Point, Region, Size};
use typst_utils::Numeric;

/// Layout the overlay.
///
/// The overlay's size is the maximum of its children's natural sizes. Every
/// child is then laid out again into a region of exactly that size, so that
/// alignment and placement inside a layer are relative to the whole overlay.
#[typst_macros::time(span = elem.span())]
pub fn layout_overlay(
    elem: &Packed<OverlayElem>,
    engine: &mut Engine,
    locator: Locator,
    styles: StyleChain,
    region: Region,
) -> SourceResult<Frame> {
    let mut locator = locator.split();
    let layers: Vec<_> = elem
        .children
        .iter()
        .map(|child| (child, locator.next(&child.span())))
        .collect();

    let fixed = region.expand & region.size.map(Abs::is_finite);
    let mut size = fixed.select(region.size, Size::zero());
    if !(fixed.x && fixed.y) {
        let measure = Region::new(region.size, fixed);
        for (child, locator) in &layers {
            let frame =
                crate::layout_frame(engine, child, locator.relayout(), styles, measure)?;
            size = size.max(frame.size());
        }
    }

    let pod = Region::new(size, Axes::splat(true));
    let mut output = Frame::soft(size);
    for (child, locator) in layers {
        let frame = crate::layout_frame(engine, child, locator, styles, pod)?;
        output.push_frame(Point::zero(), frame);
    }

    Ok(output)
}
