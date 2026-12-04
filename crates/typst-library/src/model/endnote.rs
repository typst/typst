use std::num::NonZeroUsize;
use std::str::FromStr;
use std::sync::Arc;

use ecow::eco_format;
use rustc_hash::FxHashMap;
use typst_syntax::{Span, Spanned};
use typst_utils::NonZeroExt;

use crate::diag::{At, SourceResult, StrResult, bail, warning};
use crate::engine::Engine;
use crate::foundations::{
    Content, Label, LocatableSelector, NativeElement, Packed, Selector, ShowSet, Smart,
    StyleChain, Styles, cast, elem, scope,
};
use crate::introspection::{
    Count, Counter, CounterUpdate, DocumentIntrospection, Location, QueryIntrospection,
    QueryLabelIntrospection,
};
use crate::layout::{BlockElem, Em, Length};
use crate::model::{
    DirectLinkElem, FootnoteBody, HeadingElem, Numbering, NumberingPattern, ParElem,
};
use crate::text::{LocalName, SuperElem, TextElem, TextSize};

/// An endnote.
///
/// Like a @footnote, an endnote inserts a superscript number into the text.
/// Instead of appearing at the bottom of the page, the note's content is
/// collected and printed wherever you place an @endnotes listing, for example
/// at the end of a chapter or of the whole document. The number links to the
/// entry in the listing and the entry links back.
///
/// = Example <example>
/// ```example
/// Dumplings are popular.#endnote[
///   Especially among pirates.
/// ]
/// They come in many shapes.#endnote[
///   Most of them are delicious.
/// ]
///
/// #endnotes()
/// ```
///
/// Like footnotes, endnotes attach to the preceding word. A labelled endnote
/// can be referenced again, either with `@label` or by passing its label to
/// `endnote`.
///
/// ```example
/// Typst is a typesetting system.
/// #endnote[See typst.app.] <site>
/// It runs in the browser. @site
///
/// #endnotes(title: none)
/// ```
///
/// An endnote that no @endnotes listing picks up is shown without a link, and
/// Typst emits a warning, because its content would otherwise be lost.
///
/// = Endnotes per chapter <per-chapter>
/// Each listing shows the endnotes since the previous listing. To print the
/// notes at the end of each chapter, place an @endnotes listing there. To
/// restart the numbering, reset the endnote @counter[counter].
///
/// ```example
/// #show heading: it => {
///   counter(endnote).update(0)
///   it
/// }
///
/// = Arrival
/// The ship docked.#endnote[In Hamburg.]
/// #endnotes(title: none)
///
/// = Departure
/// It left at dawn.#endnote[At five.]
/// #endnotes(title: none)
/// ```
#[elem(scope, since = "unreleased", Locatable, Count)]
pub struct EndnoteElem {
    /// How to number endnotes. Accepts a
    /// @numbering[numbering pattern or function] taking a single number.
    ///
    /// By default, the endnote numbering continues throughout your document.
    ///
    /// ```example
    /// #set endnote(numbering: "i")
    ///
    /// Roman#endnote[One] numbers.#endnote[Two]
    ///
    /// #endnotes(title: none)
    /// ```
    #[default(Numbering::Pattern(NumberingPattern::from_str("1").unwrap()))]
    pub numbering: Numbering,

    /// The content to put into the endnote. Can also be the label of another
    /// endnote this one should point to.
    #[required]
    pub body: FootnoteBody,
}

#[scope]
impl EndnoteElem {
    #[elem]
    type EndnoteEntry;
}

impl LocalName for Packed<EndnoteElem> {
    const KEY: &'static str = "endnote";
}

impl EndnoteElem {
    /// Creates a new endnote referencing the endnote with the specified label,
    /// with the other fields from the current endnote cloned.
    pub fn into_ref(&self, label: Label) -> Self {
        Self {
            body: FootnoteBody::Reference(label),
            ..self.clone()
        }
    }

    /// Tests if this endnote is a reference to another endnote.
    pub fn is_ref(&self) -> bool {
        matches!(self.body, FootnoteBody::Reference(_))
    }

    /// Returns the content of the body of this endnote if it is not a ref.
    pub fn body_content(&self) -> Option<&Content> {
        match &self.body {
            FootnoteBody::Content(content) => Some(content),
            FootnoteBody::Reference(_) => None,
        }
    }
}

impl Packed<EndnoteElem> {
    /// Returns the number to put into the superscript. It links to the entry
    /// if a listing shows the note. Otherwise, it is plain and a warning is
    /// emitted.
    pub fn realize(
        &self,
        engine: &mut Engine,
        styles: StyleChain,
    ) -> SourceResult<Content> {
        let span = self.span();
        let loc = self.declaration_location(engine).at(span)?;
        let numbering = self.numbering.get_ref(styles);
        let counter = Counter::of(EndnoteElem::ELEM);
        let num = counter.display_at(engine, loc, styles, numbering, span)?;

        if !assign(engine, loc, span).contains_key(&loc) {
            if !self.is_ref() {
                engine.sink.warn(warning!(
                    span, "endnote is not shown in any endnote listing";
                    hint: "add `#endnotes()` after this endnote to show it";
                ));
            }
            return Ok(num);
        }

        let local_name = Packed::<EndnoteElem>::local_name_in(styles);
        let alt = eco_format!("{local_name} {}", num.plain_text());
        Ok(DirectLinkElem::new(loc.variant(1), num, Some(alt))
            .pack()
            .spanned(span))
    }

    /// Returns the location of the definition of this endnote.
    pub fn declaration_location(&self, engine: &mut Engine) -> StrResult<Location> {
        match self.body {
            FootnoteBody::Reference(label) => {
                let element =
                    engine.introspect(QueryLabelIntrospection(label, self.span()))?;
                let endnote = element
                    .to_packed::<EndnoteElem>()
                    .ok_or("referenced element should be an endnote")?;
                if self.location() == endnote.location() {
                    bail!("endnote cannot reference itself");
                }
                endnote.declaration_location(engine)
            }
            FootnoteBody::Content(_) => Ok(self.location().unwrap()),
        }
    }
}

impl Count for Packed<EndnoteElem> {
    fn update(&self) -> Option<Spanned<CounterUpdate>> {
        (!self.is_ref())
            .then(|| Spanned::new(CounterUpdate::Step(NonZeroUsize::ONE), self.span()))
    }
}

cast! {
    EndnoteElem,
    v: Content => v.unpack::<Self>().unwrap_or_else(|v| Self::new(FootnoteBody::Content(v))),
}

/// An entry in an endnote listing.
///
/// This function is not intended to be called directly. Instead, it is used in
/// set and show rules to customize endnote listings.
///
/// ```example
/// #show endnote.entry: set text(blue)
///
/// Blue notes.#endnote[Like jazz.]
///
/// #endnotes(title: none)
/// ```
#[elem(
    name = "entry",
    title = "Endnote Entry",
    since = "unreleased",
    Locatable,
    Tagged,
    ShowSet
)]
pub struct EndnoteEntry {
    /// The endnote for this entry. Its location can be used to determine the
    /// endnote counter state.
    ///
    /// ```example
    /// #show endnote.entry: it => {
    ///   let loc = it.note.location()
    ///   counter(endnote).display(at: loc, "1. ")
    ///   it.note.body
    /// }
    ///
    /// A plain#endnote[Hello] listing.#endnote[World]
    ///
    /// #endnotes(title: none)
    /// ```
    #[required]
    pub note: Packed<EndnoteElem>,

    /// The indent of the first line of each endnote entry.
    ///
    /// ```example
    /// #set endnote.entry(indent: 0em)
    ///
    /// Flush#endnote[No indent.] left.
    ///
    /// #endnotes(title: none)
    /// ```
    #[default(Em::new(1.0).into())]
    pub indent: Length,
}

impl Packed<EndnoteEntry> {
    /// Returns the content of the superscript that holds the number and links
    /// back to the endnote, and the entry body.
    pub fn realize(
        &self,
        engine: &mut Engine,
        styles: StyleChain,
    ) -> SourceResult<(Content, Content)> {
        let span = self.span();
        let numbering = self.note.numbering.get_ref(StyleChain::default());
        let counter = Counter::of(EndnoteElem::ELEM);
        let Some(dest) = self.note.location() else {
            bail!(
                span, "endnote entry must have a location";
                hint: "try using a query or a show rule to customize the endnote instead";
            );
        };

        let num = counter.display_at(engine, dest, styles, numbering, span)?;
        let alt = num.plain_text();
        let link = DirectLinkElem::new(dest, num, Some(alt)).pack().spanned(span);
        let sup = SuperElem::new(link).pack().spanned(span);
        let body = self.note.body_content().cloned().unwrap_or_default();
        Ok((sup, body))
    }
}

impl ShowSet for Packed<EndnoteEntry> {
    fn show_set(&self, _: StyleChain) -> Styles {
        let mut out = Styles::new();
        out.set(ParElem::leading, Em::new(0.5).into());
        out.set(TextElem::size, TextSize(Em::new(0.85).into()));
        out.set(BlockElem::above, Smart::Custom(Em::new(0.65).into()));
        out.set(BlockElem::below, Smart::Custom(Em::new(0.65).into()));
        out
    }
}

/// A listing of endnotes.
///
/// Shows the entries of the endnotes it collects, each linked to the place
/// where the note was made. If it collects no endnotes, it shows nothing, not
/// even its title. This makes it safe to place a listing at the end of every
/// chapter in a template.
///
/// ```example
/// Water boils at 100 °C.#endnote[
///   At sea level.
/// ]
///
/// #endnotes()
/// ```
///
/// To customize the individual entries, use a show rule on @endnote.entry.
#[elem(since = "unreleased", Locatable, ShowSet)]
pub struct EndnotesElem {
    /// The title of the listing.
    ///
    /// - When set to `{auto}`, an appropriate title for the
    ///   @text.lang[text language] will be used. This is the default.
    /// - When set to `{none}`, the listing will not have a title.
    /// - A custom title can be set by passing content.
    ///
    /// The title is a heading that is not numbered by default.
    ///
    /// ```example
    /// #set text(lang: "de")
    /// Ein Satz.#endnote[Die Erklärung.]
    ///
    /// #endnotes()
    /// ```
    pub title: Smart<Option<Content>>,

    /// Defines which endnotes to show.
    ///
    /// Typst assigns each endnote in the document to exactly one listing.
    /// Concretely, an endnote is assigned to (in order of precedence)
    /// + the first listing that includes it in its `target` selector; or if
    ///   no such listing exists
    /// + the closest _following_ listing with `{target: auto}`.
    ///
    /// The selector only picks endnotes. Other elements it matches are
    /// ignored.
    ///
    /// ```example
    /// #let aside(body) = block(
    ///   stroke: (left: 1.5pt + blue),
    ///   inset: (left: 1em),
    ///   context {
    ///     body
    ///     endnotes(
    ///       title: none,
    ///       target: selector(endnote).within(here()),
    ///     )
    ///   },
    /// )
    ///
    /// Main text.#endnote[A main note.]
    /// #aside[An aside.#endnote[Listed in the aside.]]
    /// More text.#endnote[Another main note.]
    ///
    /// #endnotes(title: none)
    /// ```
    pub target: Smart<LocatableSelector>,
}

impl Packed<EndnotesElem> {
    /// Realizes the title of the listing.
    pub fn realize_title(&self, styles: StyleChain) -> Option<Content> {
        self.title
            .get_cloned(styles)
            .unwrap_or_else(|| {
                Some(TextElem::packed(Packed::<EndnotesElem>::local_name_in(styles)))
            })
            .map(|title| {
                HeadingElem::new(title)
                    .with_depth(NonZeroUsize::ONE)
                    .pack()
                    .spanned(self.span())
            })
    }

    /// The endnotes this listing shows, in document order.
    pub fn notes(&self, engine: &mut Engine) -> Vec<Packed<EndnoteElem>> {
        let loc = self.location().unwrap();
        let span = self.span();
        let assignment = assign(engine, loc, span);
        let selector = scoped(engine, loc, span, EndnoteElem::ELEM.select());
        engine
            .introspect(QueryIntrospection(selector, span))
            .into_iter()
            .filter_map(|elem| elem.into_packed::<EndnoteElem>().ok())
            .filter(|note| assignment.get(&note.location().unwrap()) == Some(&loc))
            .collect()
    }

    /// The entries this listing shows. Each entry is located such that the
    /// endnote it belongs to can link to it.
    pub fn entries(&self, engine: &mut Engine) -> Vec<Content> {
        self.notes(engine)
            .into_iter()
            .map(|note| {
                let loc = note.location().unwrap();
                let span = note.span();
                EndnoteEntry::new(note).pack().spanned(span).located(loc.variant(1))
            })
            .collect()
    }
}

impl ShowSet for Packed<EndnotesElem> {
    fn show_set(&self, _: StyleChain) -> Styles {
        let mut out = Styles::new();
        out.set(HeadingElem::numbering, None);
        out
    }
}

impl LocalName for Packed<EndnotesElem> {
    const KEY: &'static str = "endnotes";
}

/// Assigns every endnote of the document containing `loc` to the location of
/// the listing that shows it. Endnotes that no listing shows are absent.
///
/// Explicit `target` selectors take precedence, earlier listings first. The
/// remaining endnotes go to the closest following listing with
/// `{target: auto}`.
fn assign(
    engine: &mut Engine,
    loc: Location,
    span: Span,
) -> FxHashMap<Location, Location> {
    let mut assignment = FxHashMap::default();

    let listings = scoped(engine, loc, span, EndnotesElem::ELEM.select());
    for listing in engine.introspect(QueryIntrospection(listings, span)) {
        let listing = listing.to_packed::<EndnotesElem>().unwrap();
        let Smart::Custom(LocatableSelector(target)) =
            listing.target.get_cloned(StyleChain::default())
        else {
            continue;
        };

        let target = scoped(engine, loc, span, target);
        for elem in engine.introspect(QueryIntrospection(target, span)) {
            if let Some(note) = elem.to_packed::<EndnoteElem>()
                && !note.is_ref()
            {
                assignment
                    .entry(note.location().unwrap())
                    .or_insert(listing.location().unwrap());
            }
        }
    }

    let both = scoped(
        engine,
        loc,
        span,
        Selector::Or([EndnoteElem::ELEM.select(), EndnotesElem::ELEM.select()].into()),
    );
    let mut pending = vec![];
    for elem in engine.introspect(QueryIntrospection(both, span)) {
        let elem_loc = elem.location().unwrap();
        if let Some(note) = elem.to_packed::<EndnoteElem>() {
            if !note.is_ref() && !assignment.contains_key(&elem_loc) {
                pending.push(elem_loc);
            }
        } else if let Some(listing) = elem.to_packed::<EndnotesElem>()
            && listing.target.get_ref(StyleChain::default()).is_auto()
        {
            assignment.extend(pending.drain(..).map(|note| (note, elem_loc)));
        }
    }

    assignment
}

/// Restricts a selector to the document containing `loc`. In bundle export,
/// endnotes and listings of different documents don't see each other.
fn scoped(
    engine: &mut Engine,
    loc: Location,
    span: Span,
    selector: Selector,
) -> Selector {
    match engine.introspect(DocumentIntrospection(loc, span)) {
        Some(document) => Selector::Within {
            selector: Arc::new(selector),
            ancestor: Arc::new(document.into()),
        },
        None => selector,
    }
}
