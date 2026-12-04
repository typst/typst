//! Structure destinations, which PDF/UA-2 requires for links within the
//! document and for the items of a table of contents.
//!
//! A link to an element points at the tag of that element. The tag gets an
//! identifier (see [`Tags::target_id`](crate::tags::Tags::target_id)), which krilla resolves when it writes
//! the destination.

use ecow::EcoVec;
use krilla::tagging::{self as kt, Node, TagKind};
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::{SmallVec, smallvec};
use typst_library::diag::{SourceDiagnostic, error};
use typst_library::foundations::NativeElement;
use typst_library::introspection::{Introspector, Location};
use typst_library::model::HeadingElem;
use typst_syntax::Span;

use crate::convert::GlobalContext;
use crate::tags::groups::GroupId;

/// The groups whose tags are targets of structure destinations or refer to
/// such a target.
#[derive(Default)]
pub struct StructureTargets {
    /// Groups whose tag gets an identifier, because something points at it.
    ids: FxHashMap<GroupId, kt::TagId>,
    /// Table of contents items and the tag of the entry they refer to.
    refs: FxHashMap<GroupId, kt::TagId>,
    /// The identifier of a target group without a tag, which goes to the
    /// first tagged descendant instead.
    pending: Option<kt::TagId>,
}

impl StructureTargets {
    /// Collects the targets of links, bookmarks, and outline entries.
    pub fn collect(gc: &mut GlobalContext) -> Self {
        let mut targets = Self::default();
        if !gc.options.strict_tags() {
            return targets;
        }

        // Bookmarks point at headings. Links already have identifiers.
        let headings = gc.document.introspector().query(&HeadingElem::ELEM.select());
        let tags = &mut gc.tags;
        for loc in headings.iter().filter_map(|heading| heading.location()) {
            tags.target_id(loc);
        }

        for (id, target) in tags.tree.groups.outline_targets.clone() {
            let target_id = tags.target_id(target);
            targets.refs.insert(id, target_id);
        }

        let groups = &tags.tree.groups;
        // The order does not matter, the result is a map.
        #[allow(clippy::iter_over_hash_type)]
        for (loc, target_id) in &tags.target_ids {
            if let Some(&id) = groups.by_element.get(loc) {
                targets.ids.insert(id, target_id.clone());
            }
        }

        targets
    }

    /// Adds the identifier and the references of a group to its tag.
    pub fn apply(&mut self, id: GroupId, mut tag: TagKind) -> TagKind {
        if tag.id().is_none() {
            let target = self.ids.get(&id).cloned().or_else(|| self.pending.take());
            tag.set_id(target);
        }
        if let Some(target) = self.refs.get(&id) {
            tag.set_refs(Some(smallvec![target.clone()]));
        }
        tag
    }

    /// Passes the identifier of a group without a tag on to its first tagged
    /// descendant. For example, a link back to a footnote then leads to the
    /// footnote's marker. Returns whether the identifier was passed on, in
    /// which case [`Self::end_pass_down`] must follow after the descendants.
    pub fn pass_down(&mut self, id: GroupId) -> bool {
        if self.pending.is_some() {
            return false;
        }
        self.pending = self.ids.get(&id).cloned();
        self.pending.is_some()
    }

    /// Drops an identifier that no descendant took.
    pub fn end_pass_down(&mut self) {
        self.pending = None;
    }
}

/// Checks that each link target has a tag and drops references to elements
/// without one.
///
/// A link whose target has no tag cannot be a structure destination, which
/// PDF/UA-2 requires. A table of contents item may refer to an element
/// without a tag, for example one within an artifact. It then simply has no
/// reference.
pub fn finish_structure_targets(
    children: &mut [Node],
    link_targets: &FxHashMap<Location, Span>,
    target_ids: &FxHashMap<Location, kt::TagId>,
    errors: &mut EcoVec<SourceDiagnostic>,
) {
    let mut ids = FxHashSet::default();
    collect_ids(children, &mut ids);
    prune_refs(children, &ids);

    let mut missing: Vec<Span> = link_targets
        .iter()
        .filter(|(loc, _)| !target_ids.get(loc).is_some_and(|id| ids.contains(id)))
        .map(|(_, span)| *span)
        .collect();
    missing.sort_by_key(|span| span.into_raw());
    for span in missing {
        errors.push(error!(
            span,
            "PDF/UA-2 error: link target has no tag";
            hint: "PDF/UA-2 requires links within the document to lead to \
                   the tag of an element";
            hint: "link to an element such as a heading, figure, table, \
                   or equation";
        ));
    }
}

fn collect_ids(nodes: &[Node], ids: &mut FxHashSet<kt::TagId>) {
    for node in nodes {
        if let Node::Group(group) = node {
            if let Some(id) = group.tag.id() {
                ids.insert(id.clone());
            }
            collect_ids(&group.children, ids);
        }
    }
}

fn prune_refs(nodes: &mut [Node], ids: &FxHashSet<kt::TagId>) {
    for node in nodes {
        if let Node::Group(group) = node {
            if let Some(refs) = group.tag.refs()
                && !refs.iter().all(|id| ids.contains(id))
            {
                let kept: SmallVec<[kt::TagId; 1]> =
                    refs.iter().filter(|id| ids.contains(id)).cloned().collect();
                group.tag.set_refs((!kept.is_empty()).then_some(kept));
            }
            prune_refs(&mut group.children, ids);
        }
    }
}
