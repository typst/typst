use krilla::action::{Action, LinkAction};
use krilla::annotation::Target;
use krilla::destination::XyzDestination;
use krilla::geom as kg;
use typst_library::diag::{At, ExpectInternal, SourceResult, bail};
use typst_library::introspection::PagedPosition;
use typst_library::layout::{Abs, Point, Size};
use typst_library::model::{Destination, Linkage, ResolvedLink};
use typst_syntax::Span;

use crate::convert::{FrameContext, GlobalContext, PageIndexConverter};
use crate::tags::{self, AnnotationId, GroupId};
use crate::util::{PointExt, RectExt, bounding_box};

pub(crate) struct LinkAnnotation {
    pub kind: LinkAnnotationKind,
    pub alt: Option<String>,
    pub span: Span,
    pub rects: Vec<kg::Rect>,
    pub target: Target,
}

pub(crate) enum LinkAnnotationKind {
    /// A link annotation that is tagged within a `Link` structure element.
    Tagged(AnnotationId),
    /// A link annotation within an artifact.
    Artifact,
}

pub(crate) fn handle_link(
    gc: &mut GlobalContext,
    fc: &mut FrameContext,
    link: &Linkage,
    size: Size,
) -> SourceResult<()> {
    // PDF/X forbids annotations. Print shops expect links, including those
    // of references and footnotes, to disappear rather than to fail the
    // export, so they are left out.
    if gc.options.validators().print().is_some() {
        return Ok(());
    }

    // PDF/UA-2 requires links within the document to be structure
    // destinations, so they also point at the tag of the target element.
    let strict = gc.options.strict_tags();
    let mut structure_target = None;

    let target = match &link.dest {
        Destination::Url(u) => {
            Target::Action(Action::Link(LinkAction::new(u.to_string())))
        }
        Destination::Position(p) => {
            let Some(dest) = pos_to_xyz(&gc.page_index_converter, *p) else {
                return Ok(());
            };
            Target::Destination(krilla::destination::Destination::Xyz(dest))
        }
        Destination::Location(loc) => {
            if let Some(resolver) = gc.link_resolver
                && let Some(kind @ ResolvedLink::Cross { .. }) = resolver.resolve(*loc)
                && let Ok(uri) = kind.into_relative_uri()
            {
                // Cross-links could potentially also be emitted as Go-To Remote
                // actions (for PDFs) or Launch actions for other files.
                // However, this is not yet supported in krilla. Viewer support
                // is not great either way: Link actions are good for browsers
                // while the others work better in Acrobat.
                Target::Action(Action::Link(LinkAction::new(uri.into())))
            } else if let Some(nd) = gc.loc_to_names.get(loc) {
                // If a named destination has been registered, it's already guaranteed to
                // not point to an excluded page. It also already has its
                // structure target.
                structure_target = strict.then_some(*loc);
                Target::Destination(krilla::destination::Destination::Named(nd.clone()))
            } else {
                // TODO: Consider erroring or at least warning if the location
                // cannot be resolved.
                let pos = gc
                    .document
                    .introspector()
                    .position(*loc)
                    .unwrap_or(PagedPosition::ORIGIN);
                let Some(mut dest) = pos_to_xyz(&gc.page_index_converter, pos) else {
                    return Ok(());
                };
                if strict {
                    structure_target = Some(*loc);
                    dest = dest.with_structure_target(gc.tags.target_id(*loc));
                }
                Target::Destination(krilla::destination::Destination::Xyz(dest))
            }
        }
    };
    let is_position = matches!(link.dest, Destination::Position(_));

    let rect = bounding_box(fc, size).to_krilla().unwrap();

    if tags::disabled(gc) {
        if let Some(widget_span) = gc.tags.in_widget {
            bail!(
                widget_span,
                "form fields may not contain links";
                hint: "a link was used within this form field";
                hint: "references, citations, and footnotes \
                       are also considered links in PDF";
            );
        }
        if gc.tags.in_tiling
            && let Some(accessibility) = gc.options.validators().accessibility()
        {
            let validator = accessibility.as_str();
            bail!(
                Span::detached(),
                "{validator} error: PDF artifacts may not contain links";
                hint: "a link was used within a tiling";
                hint: "references, citations, and footnotes \
                       are also considered links in PDF";
            );
        }

        fc.push_link_annotation(
            GroupId::INVALID,
            LinkAnnotation {
                kind: LinkAnnotationKind::Artifact,
                alt: None,
                span: Span::detached(),
                rects: vec![rect],
                target,
            },
        );
        return Ok(());
    }

    let (group_id, link) = (gc.tags.tree.parent_link(link.origin))
        .expect_internal("expected link ancestor in logical tree")
        .at(Span::detached())?;
    let alt = link.alt.as_ref().map(Into::into);

    if strict && is_position {
        bail!(
            link.span(),
            "PDF/UA-2 error: links must point to an element";
            hint: "PDF/UA-2 requires links within the document to lead to \
                   the tag of an element";
            hint: "link to a label or a location instead of a position";
        );
    }
    if let Some(loc) = structure_target {
        gc.tags.link_targets.entry(loc).or_insert(link.span());
    }

    if gc.tags.tree.parent_artifact().is_some() {
        if let Some(accessibility) = gc.options.validators().accessibility() {
            let validator = accessibility.as_str();
            bail!(
                link.span(),
                "{validator} error: PDF artifacts may not contain links";
                hint: "references, citations, and footnotes \
                       are also considered links in PDF";
            );
        }

        fc.push_link_annotation(
            group_id,
            LinkAnnotation {
                kind: LinkAnnotationKind::Artifact,
                alt,
                span: link.span(),
                rects: vec![rect],
                target,
            },
        );
        return Ok(());
    }

    // Unfortunately quadpoints still aren't well supported by most PDF readers.
    // So only add multiple quadpoint entries to one annotation when targeting
    // PDF/UA. Otherwise generate multiple annotations, to avoid pdf readers
    // falling back to the bounding box rectangle, which can span parts unrelated
    // to the link. For example if there is a linebreak:
    // ```
    // Imagine this is a paragraph containing a link. It starts here https://github.com/
    // typst/typst and then ends on another line.
    // ```
    // The bounding box would span the entire paragraph, which is undesirable.
    let join_annotations = gc.options.validators().accessibility().is_some();
    match fc.get_link_annotation(group_id) {
        Some(annotation) if join_annotations => annotation.rects.push(rect),
        _ => {
            let annot_id = gc.tags.annotations.reserve();
            fc.push_link_annotation(
                group_id,
                LinkAnnotation {
                    kind: LinkAnnotationKind::Tagged(annot_id),
                    alt,
                    span: link.span(),
                    rects: vec![rect],
                    target,
                },
            );
            let group = gc.tags.tree.groups.get_mut(group_id);
            group.push_annotation(annot_id);
        }
    }

    Ok(())
}

/// Turns a position link into a PDF XYZ destination.
///
/// - Takes into account page index conversion (if only part of the document is
///   exported)
/// - Consistently shifts the link by 10pt because the position of e.g.
///   backlinks to footnotes is always at the baseline and if you link directly
///   to it, the text will not be visible since it is right above.
pub(crate) fn pos_to_xyz(
    pic: &PageIndexConverter,
    pos: PagedPosition,
) -> Option<XyzDestination> {
    let page_index = pic.pdf_page_index(pos.page.get() - 1)?;
    let adjusted =
        Point::new(pos.point.x, (pos.point.y - Abs::pt(10.0)).max(Abs::zero()));
    Some(XyzDestination::new(page_index, adjusted.to_krilla()))
}
