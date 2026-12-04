use typst_library::diag::{At, ExpectInternal, SourceResult, bail, warning};
use typst_library::engine::Engine;
use typst_library::foundations::{Content, Packed, Repr, Str, StyleChain, select_where};
use typst_library::introspection::{Locator, QueryIntrospection};
use typst_library::layout::{
    Abs, Axes, ChainElem, ChainSlot, Frame, FrameItem, Point, Region, Regions, Size,
};
use typst_syntax::Span;

/// Lays out the part of a chain's content that falls into the given slot.
///
/// Every slot of a chain lays out the whole content into the regions formed
/// by all slots and keeps its own frame. The layout is memoized and its inputs
/// are the same for all slots, so it is only computed once.
#[typst_macros::time(span = elem.span())]
pub fn layout_chain_slot(
    elem: &Packed<ChainSlot>,
    engine: &mut Engine,
    _: Locator,
    _: StyleChain,
    region: Region,
) -> SourceResult<Frame> {
    // Whether the chain and its slots exist depends on introspection, so
    // errors only count once it has converged.
    let frame = slot_frame(elem, engine);
    Ok(engine.delay(frame).unwrap_or_else(|| Frame::soft(region.size)))
}

/// Determines the frame of a slot, or `None` if the slot is not yet known to
/// the introspector.
fn slot_frame(
    elem: &Packed<ChainSlot>,
    engine: &mut Engine,
) -> SourceResult<Option<Frame>> {
    let span = elem.span();
    let chain = find_chain(engine, &elem.name, span)?;

    let slots = engine.introspect(QueryIntrospection(
        select_where!(ChainSlot, name => elem.name.clone()),
        span,
    ));
    let Some(index) = slots.iter().position(|slot| slot.location() == elem.location())
    else {
        return Ok(None);
    };

    let sizes = slots
        .iter()
        .map(|slot| {
            slot.to_packed::<ChainSlot>()
                .and_then(|slot| slot.size)
                .expect_internal("chain slot size must be synthesized")
                .at(span)
        })
        .collect::<SourceResult<Vec<Size>>>()?;

    let first = sizes[0];
    if !sizes[index].x.approx_eq(first.x) {
        bail!(
            span, "all slots of a chain must have the same width";
            hint: "this slot is {} wide, but the first slot of chain {} is {} wide",
                sizes[index].x.repr(), elem.name.repr(), first.x.repr();
            hint: "slots of different widths are not supported yet";
        );
    }

    let backlog: Vec<Abs> = sizes[1..].iter().map(|size| size.y).collect();
    let regions = Regions {
        size: first,
        expand: Axes::splat(true),
        full: first.y,
        backlog: &backlog,
        // Repeating the last slot lets the layout tell whether the content
        // overflows the chain.
        last: Some(sizes[sizes.len() - 1].y),
    };

    let styles = chain
        .styles
        .as_ref()
        .expect_internal("chain styles must be synthesized")
        .at(span)?;
    let fragment = crate::layout_fragment(
        engine,
        &chain.body,
        Locator::synthesize(chain.location().unwrap()),
        StyleChain::new(styles),
        regions,
    )?;

    let mut frames = fragment.into_frames();
    if index < slots.len() - 1 || frames.len() <= slots.len() {
        return Ok(frames.into_iter().nth(index));
    }

    engine.sink.warn(warning!(
        chain.span(),
        "content of chain {} does not fit into its slots",
        elem.name.repr();
        hint: "the content that does not fit is not shown";
        hint: "add another `chain.slot` or enlarge the existing ones";
    ));

    // The content that does not fit still exists for introspection, and
    // elements that started in a slot must also end somewhere. Hence, the
    // last slot carries the introspection tags of the overflowing frames.
    let overflow = frames.split_off(slots.len());
    let mut last = frames.pop().unwrap();
    for frame in &overflow {
        push_tags(&mut last, frame);
    }
    Ok(Some(last))
}

/// Pushes all introspection tags in `frame` and its groups onto `target`.
fn push_tags(target: &mut Frame, frame: &Frame) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Tag(_) => target.push(Point::zero(), item.clone()),
            FrameItem::Group(group) => push_tags(target, &group.frame),
            _ => {}
        }
    }
}

/// Finds the chain with the given name.
fn find_chain(
    engine: &mut Engine,
    name: &Str,
    span: Span,
) -> SourceResult<Packed<ChainElem>> {
    let chains = engine.introspect(QueryIntrospection(
        select_where!(ChainElem, name => name.clone()),
        span,
    ));
    match chains.as_slice() {
        [] => bail!(
            span, "chain {} does not exist", name.repr();
            hint: "create it with `#chain({})[..]`", name.repr();
        ),
        [chain] => Ok(chain.to_packed::<ChainElem>().unwrap().clone()),
        [_, duplicate, ..] => bail!(
            duplicate.span(), "chain {} is defined multiple times", name.repr();
            hint: "chain names must be unique";
        ),
    }
}

/// Shows a chain where it is written, which displays nothing.
///
/// The chain's content only appears in its slots. If it has none, a warning
/// points that out.
pub fn show_chain(elem: &Packed<ChainElem>, engine: &mut Engine) -> Content {
    let slots = engine.introspect(QueryIntrospection(
        select_where!(ChainSlot, name => elem.name.clone()),
        elem.span(),
    ));
    if slots.is_empty() {
        engine.sink.warn(warning!(
            elem.span(),
            "chain {} has no slots",
            elem.name.repr();
            hint: "its content is not shown";
            hint: "show it with `chain.slot({}, width: .., height: ..)`", elem.name.repr();
        ));
    }
    Content::empty()
}
