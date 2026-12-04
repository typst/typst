use typst_library::diag::{At, SourceResult};
use typst_library::engine::Engine;
use typst_library::foundations::{Content, Packed, StyleChain, Styles};
use typst_library::introspection::Locator;
use typst_library::layout::{
    Abs, Axes, Frame, FrameItem, InlineItem, OuterVAlignment, Point, Region, Size,
};
use typst_library::text::{
    BottomEdge, BottomEdgeMetric, RubyElem, TextElem, TopEdge, TopEdgeMetric,
};
use unicode_script::UnicodeScript;

use super::shaping::is_cj_script;

/// Lays out ruby as one inline frame per segment, so that lines can break
/// between the segments of mono ruby.
#[typst_macros::time(span = elem.span())]
pub fn layout_ruby(
    elem: &Packed<RubyElem>,
    engine: &mut Engine,
    locator: Locator,
    styles: StyleChain,
    region: Size,
) -> SourceResult<Vec<InlineItem>> {
    let segments = elem.segments().at(elem.span())?;
    let position = elem.position.get(styles);

    // The annotation touches the em box of the base, so on that side both are
    // measured to the font's ascender or descender. On the other side, the
    // base keeps the paragraph's text edges.
    let ascender = TopEdge::Metric(TopEdgeMetric::Ascender);
    let descender = BottomEdge::Metric(BottomEdgeMetric::Descender);
    let mut base_style = Styles::new();
    match position {
        OuterVAlignment::Top => base_style.set(TextElem::top_edge, ascender),
        OuterVAlignment::Bottom => base_style.set(TextElem::bottom_edge, descender),
    }
    let mut annotation_style = Styles::new();
    annotation_style.set(TextElem::size, elem.size.get(styles));
    annotation_style.set(TextElem::top_edge, ascender);
    annotation_style.set(TextElem::bottom_edge, descender);

    let base_styles = styles.chain(&base_style);
    let annotation_styles = styles.chain(&annotation_style);
    let region = Region::new(Size::new(region.x, Abs::inf()), Axes::splat(false));
    let mut locator = locator.split();

    segments
        .iter()
        .map(|&(base, annotation)| {
            let base = Run::layout(
                engine,
                base,
                locator.next(&base.span()),
                base_styles,
                region,
            )?;
            let annotation = Run::layout(
                engine,
                annotation,
                locator.next(&annotation.span()),
                annotation_styles,
                region,
            )?;

            let width = base.frame.width().max(annotation.frame.width());
            let (base_x, base) = base.spread(engine, width)?;
            let (annotation_x, annotation) = annotation.spread(engine, width)?;

            let (base_y, annotation_y) = match position {
                OuterVAlignment::Top => (annotation.height(), Abs::zero()),
                OuterVAlignment::Bottom => (Abs::zero(), base.height()),
            };
            let mut frame =
                Frame::soft(Size::new(width, base.height() + annotation.height()));
            frame.set_baseline(base_y + base.baseline());
            frame.push_frame(Point::new(base_x, base_y), base);
            frame.push_frame(Point::new(annotation_x, annotation_y), annotation);
            Ok(InlineItem::Frame(frame))
        })
        .collect()
}

/// A laid-out base or annotation, kept with what is needed to lay it out
/// again with wider spacing.
struct Run<'a> {
    content: &'a Content,
    locator: Locator<'a>,
    styles: StyleChain<'a>,
    region: Region,
    frame: Frame,
}

impl<'a> Run<'a> {
    fn layout(
        engine: &mut Engine,
        content: &'a Content,
        locator: Locator<'a>,
        styles: StyleChain<'a>,
        region: Region,
    ) -> SourceResult<Self> {
        let frame =
            crate::layout_frame(engine, content, locator.relayout(), styles, region)?;
        Ok(Self { content, locator, styles, region, frame })
    }

    /// Widens the run to `width` and returns it with its horizontal offset.
    ///
    /// Chinese and Japanese text is spread out with JIS X 4051's 1:2:1 rule:
    /// the space between two characters is twice the space before the first
    /// and after the last. Anything else is centered.
    fn spread(self, engine: &mut Engine, width: Abs) -> SourceResult<(Abs, Frame)> {
        let extra = width - self.frame.width();
        let Some(count) = cj_characters(&self.frame).filter(|&n| n > 1) else {
            return Ok((extra / 2.0, self.frame));
        };

        // Tracking adds the gap after every character but the last one, so
        // centering the result leaves half a gap at each end.
        let gap = extra / count as f64;
        let tracking = self.styles.resolve(TextElem::tracking) + gap;
        let mut style = Styles::new();
        style.set(TextElem::tracking, tracking.into());
        let frame = crate::layout_frame(
            engine,
            self.content,
            self.locator.relayout(),
            self.styles.chain(&style),
            self.region,
        )?;
        Ok(((width - frame.width()) / 2.0, frame))
    }
}

/// Counts the characters of a frame that consists only of Chinese and
/// Japanese text.
fn cj_characters(frame: &Frame) -> Option<usize> {
    let mut count = 0;
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => count += cj_characters(&group.frame)?,
            FrameItem::Text(text) => {
                for cluster in text.glyphs.chunk_by(|a, b| a.range == b.range) {
                    let c = text.text[cluster[0].range()].chars().next()?;
                    if !is_cj_script(c, c.script()) {
                        return None;
                    }
                    count += 1;
                }
            }
            FrameItem::Shape(..) | FrameItem::Link(..) | FrameItem::Tag(_) => {}
            FrameItem::Image(..) | FrameItem::FormField(_) => return None,
        }
    }
    Some(count)
}
