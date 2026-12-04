use typst_library::foundations::Styles;
use typst_library::introspection::Locator;
use typst_library::layout::{Axes, Frame, Ratio, Region, Transform};
use typst_library::text::{
    BottomEdge, BottomEdgeMetric, DropCapElem, TextEdgeBounds, TopEdge, TopEdgeMetric,
    variant,
};
use typst_syntax::Span;

use super::*;
use crate::inline::shaping::first_font;

/// A drop cap, laid out and scaled to its final size.
pub struct DropCap {
    /// The scaled drop cap. Its top is level with the top edge of the
    /// paragraph's first line.
    pub frame: Frame,
    /// How many lines the drop cap spans.
    pub lines: usize,
    /// How far the top edge of the paragraph's text lies above a baseline.
    pub top: Abs,
    /// How far the lines next to the drop cap are inset.
    pub inset: Abs,
    /// The span of the drop cap element.
    pub span: Span,
}

impl DropCap {
    /// Lays out the drop cap of a paragraph with the given styles.
    pub fn layout(
        engine: &mut Engine,
        elem: &Packed<DropCapElem>,
        locator: Locator,
        styles: StyleChain,
        par: StyleChain,
        region: Size,
    ) -> SourceResult<Self> {
        let lines = elem.lines.get(styles).get();
        let gap = elem.gap.resolve(styles);

        // The drop cap reaches from the top edge of the first line down to the
        // baseline of the last line it spans.
        let (top, bottom) = text_edges(engine, par);
        let pitch = top + bottom + par.resolve(ParElem::leading);
        let height = top + pitch * (lines - 1) as f64;

        // Measured between the cap height and the baseline, the body's height
        // is that of its capital letters, which are scaled to the full height.
        let mut edges = Styles::new();
        edges.set(TextElem::top_edge, TopEdge::Metric(TopEdgeMetric::CapHeight));
        edges.set(TextElem::bottom_edge, BottomEdge::Metric(BottomEdgeMetric::Baseline));
        let region = Region::new(Size::new(region.x, Abs::inf()), Axes::splat(false));
        let mut frame = crate::layout_frame(
            engine,
            &elem.body,
            locator,
            styles.chain(&edges),
            region,
        )?;

        if frame.height() > Abs::zero() {
            let scale = Ratio::new(height / frame.height());
            frame.transform(Transform::scale(scale, scale));
            frame.set_size(frame.size() * scale.get());
        }

        let inset = frame.width() + gap;
        Ok(Self { frame, lines, top, inset, span: elem.span() })
    }
}

/// How far the top and bottom edges of a line of plain text in the paragraph
/// lie from its baseline.
fn text_edges(engine: &Engine, styles: StyleChain) -> (Abs, Abs) {
    let size = styles.resolve(TextElem::size);
    first_font(engine, styles, variant(styles), size)
        .map(|font| {
            font.edges(
                styles.get(TextElem::top_edge),
                styles.get(TextElem::bottom_edge),
                size,
                TextEdgeBounds::Zero,
            )
        })
        .unwrap_or_default()
}
