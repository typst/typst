use comemo::{Track, Tracked};
use ecow::eco_format;
use typst_syntax::{LooselySpanned, Span};

use crate::diag::{
    At, Hint, SourceDiagnostic, SourceResult, Trace, Tracepoint, bail, warning,
};
use crate::engine::Engine;
use crate::foundations::{
    Cast, Content, Context, Func, IntoValue, Label, NativeElement, Packed, Repr,
    Selector, Smart, StyleChain, Synthesize, Value, cast, elem,
};
use crate::introspection::{
    Counter, CounterKey, History, Introspect, Introspector, Location,
    PageNumberingIntrospection, PageSupplementIntrospection, QueryLabelIntrospection,
};
use crate::math::{EquationElem, EquationLine, EquationNumber, EquationNumberingMode};
use crate::model::{
    BibliographyElem, CiteElem, DirectLinkElem, EndnoteElem, EnumItem, EnumItemBody,
    Figurable, FootnoteElem, ListElem, ListItem, Numbering, TermItem, TermsElem,
};
use crate::text::TextElem;

/// A reference to a label or bibliography.
///
/// Takes a label and cross-references it. There are two kind of references,
/// determined by its @ref.form[`form`]: `{"normal"}` and `{"page"}`.
///
/// The default, a `{"normal"}` reference, produces a textual reference to a
/// label. For example, a reference to a heading will yield an appropriate
/// string such as "Section 1" for a reference to the first heading. The word
/// "Section" depends on the @text.lang[`lang`] setting and is localized
/// accordingly. The references are also links to the respective element.
/// Reference syntax can also be used to @cite[cite] from a bibliography.
///
/// As the default form requires a supplement and numbering, the label must be
/// attached to a _referenceable element_. Referenceable elements include
/// @heading[headings], @figure[figures], @math.equation[equations],
/// @footnote[footnotes], and @enum[numbered list items]. A label on an item
/// of a numbered list, or on content inside one, refers to the innermost item
/// and displays its number (see @enum:referencing-items[referencing items]).
/// To create a custom referenceable element like a
/// theorem, you can create a figure of a custom @figure.kind[`kind`] and write
/// a show rule for it. In the future, there might be a more direct way to
/// define a custom referenceable element.
///
/// If you just want to link to a labelled element and not get an automatic
/// textual reference, consider using the @link function instead.
///
/// A `{"page"}` reference produces a page reference to a label, displaying the
/// page number at its location. You can use the
/// @page.supplement[page's supplement] to modify the text before the page
/// number. Unlike a `{"normal"}` reference, the label can be attached to any
/// element as long as the corresponding @page.numbering[page's numbering] is
/// set.
///
/// = Example <example>
/// ```example
/// #set page(numbering: "1")
/// #set heading(numbering: "1.")
/// #set math.equation(numbering: "(1)")
///
/// = Introduction <intro>
/// Recent developments in
/// typesetting software have
/// rekindled hope in previously
/// frustrated researchers. @distress
/// As shown in @results (see
/// #ref(<results>, form: "page")),
/// we ...
///
/// = Results <results>
/// We discuss our approach in
/// comparison with others.
///
/// == Performance <perf>
/// @slow demonstrates what slow
/// software looks like.
/// $ T(n) = O(2^n) $ <slow>
///
/// #bibliography("works.bib")
/// ```
///
/// = Syntax <syntax>
/// This function also has dedicated syntax: A `{"normal"}` reference to a label
/// can be created by typing an `[@]` followed by the name of the label (e.g.
/// `[= Introduction <intro>]` can be referenced by typing `[@intro]`).
///
/// To customize the supplement, add content in square brackets after the
/// reference: `[@intro[Chapter]]`.
///
/// = Customization <customization>
/// When you only ever need to reference pages of a figure/table/heading/etc. in
/// a document, the default `form` field value can be changed to `{"page"}` with
/// a set rule. If you prefer a short "p." supplement over "page", the
/// @page.supplement field can be used for changing this:
///
/// ```example
/// #set page(
///   numbering: "1",
///   supplement: "p.",
/// >>> margin: (bottom: 3em),
/// >>> footer-descent: 1.25em,
/// )
/// #set ref(form: "page")
///
/// #figure(
///   stack(
///     dir: ltr,
///     spacing: 1em,
///     circle(),
///     square(),
///   ),
///   caption: [Shapes],
/// ) <shapes>
///
/// #pagebreak()
///
/// See @shapes for examples
/// of different shapes.
/// ```
///
/// If you write a show rule for references, you can access the referenced
/// element through the `element` field of the reference. The `element` may be
/// `{none}` even if it exists if Typst hasn't discovered it yet, so you always
/// need to handle that case in your code.
///
/// ```example
/// #set heading(numbering: "1.")
/// #set math.equation(numbering: "(1)")
///
/// #show ref: it => {
///   let eq = math.equation
///   let el = it.element
///   // Skip all other references.
///   if el == none or el.func() != eq { return it }
///   // Override equation references.
///   link(el.location(), counter(eq).display(at: el.location()))
/// }
///
/// = Beginnings <beginning>
/// In @beginning we prove @pythagoras.
/// $ a^2 + b^2 = c^2 $ <pythagoras>
/// ```
#[elem(title = "Reference", since = "forever", Locatable, Tagged, Synthesize)]
pub struct RefElem {
    /// The target label that should be referenced.
    ///
    /// Can be a label that is defined in the document or, if the
    /// @ref.form[`form`] is set to `["normal"]`, an entry from the
    /// @bibliography.
    #[required]
    pub target: Label,

    /// A supplement for the reference.
    ///
    /// If the @ref.form[`form`] is set to `{"normal"}`:
    /// - For references to headings or figures, this is added before the
    ///   referenced number.
    /// - For citations, this can be used to add a page number.
    ///
    /// If the @ref.form[`form`] is set to `{"page"}`, then this is added before
    /// the page number of the label referenced.
    ///
    /// If a function is specified, it is passed the referenced element and
    /// should return content.
    ///
    /// ```example
    /// #set heading(numbering: "1.")
    /// #show ref.where(
    ///   form: "normal"
    /// ): set ref(supplement: it => {
    ///   if it.func() == heading {
    ///     "Chapter"
    ///   } else {
    ///     "Thing"
    ///   }
    /// })
    ///
    /// = Introduction <intro>
    /// In @intro, we see how to turn
    /// Sections into Chapters. And
    /// in @intro[Part], it is done
    /// manually.
    /// ```
    pub supplement: LooselySpanned<Smart<Option<Supplement>>>,

    /// The kind of reference to produce.
    ///
    /// ```example
    /// #set page(numbering: "1")
    ///
    /// Here <here> we are on
    /// #ref(<here>, form: "page").
    /// ```
    #[default(RefForm::Normal)]
    pub form: RefForm,

    /// A synthesized citation.
    #[synthesized]
    pub citation: Option<Packed<CiteElem>>,

    /// The referenced element.
    #[synthesized]
    pub element: Option<Content>,
}

impl Synthesize for Packed<RefElem> {
    fn synthesize(
        &mut self,
        engine: &mut Engine,
        styles: StyleChain,
    ) -> SourceResult<()> {
        let span = self.span();
        let citation = to_citation(self, engine, styles)?;

        let elem = self.as_mut();
        elem.citation = Some(Some(citation));
        elem.element = Some(None);

        if !BibliographyElem::has(engine, elem.target, span)
            && let Ok(found) =
                engine.introspect(QueryLabelIntrospection(elem.target, span))
        {
            elem.element = Some(Some(found));
            return Ok(());
        }

        Ok(())
    }
}

impl Packed<RefElem> {
    /// Realize as a linked, textual reference.
    pub fn realize(
        &self,
        engine: &mut Engine,
        styles: StyleChain,
    ) -> SourceResult<Content> {
        let span = self.span();
        let elem = engine.introspect(QueryLabelIntrospection(self.target, span));

        let form = self.form.get(styles);
        if form == RefForm::Page {
            let elem = elem.at(span)?;
            let elem = elem.clone();

            let loc = elem.location().unwrap();
            let numbering = engine
                .introspect(PageNumberingIntrospection(loc, span))
                .ok_or_else(|| eco_format!("cannot reference without page numbering"))
                .hint(eco_format!(
                    "you can enable page numbering with `#set page(numbering: \"1\")`"
                ))
                .at(span)?;
            let supplement = engine.introspect(PageSupplementIntrospection(loc, span));
            let numbers = Counter::new(CounterKey::Page).display_at(
                engine,
                loc,
                styles,
                &numbering.trimmed(),
                span,
            )?;

            return realize_reference(
                self, engine, styles, numbers, supplement, loc, elem,
            );
        }
        // RefForm::Normal

        if BibliographyElem::has(engine, self.target, span) {
            if let Ok(elem) = elem {
                bail!(
                    span,
                    "label `{}` occurs both in the document and a bibliography",
                    self.target.repr();
                    hint: "change either the {}'s label or the \
                           bibliography key to resolve the ambiguity",
                    elem.func().name();
                );
            }

            return Ok(to_citation(self, engine, styles)?.pack().spanned(span));
        }

        let elem = elem.at(span)?;

        if let Some(footnote) = elem.to_packed::<FootnoteElem>() {
            return Ok(footnote.into_ref(self.target).pack().spanned(span));
        }

        if let Some(endnote) = elem.to_packed::<EndnoteElem>() {
            return Ok(endnote.into_ref(self.target).pack().spanned(span));
        }

        let elem = elem.clone();
        let target = if elem.can::<dyn Refable>() || elem.can::<dyn Figurable>() {
            elem.clone()
        } else {
            let loc = elem.location().unwrap();
            match engine.introspect(EnclosingItemIntrospection(loc, span)) {
                EnclosingItem::Numbered(body) => body,
                EnclosingItem::Bullet => bail!(
                    span, "cannot reference an item of a bullet list";
                    hint: "only items of numbered lists (`enum`) have a number";
                ),
                EnclosingItem::Term => bail!(
                    span, "cannot reference an item of a term list";
                    hint: "only items of numbered lists (`enum`) have a number";
                ),
                EnclosingItem::UnnumberedLine => bail!(
                    span, "cannot reference an equation line without a number";
                    hint: "in the `by-line` numbering mode, lines are numbered \
                           unless they opt out; in the `by-label` mode, only \
                           labelled lines are numbered";
                ),
                EnclosingItem::None => elem.clone(),
            }
        };

        let refable = target
            .with::<dyn Refable>()
            .ok_or_else(|| {
                if elem.can::<dyn Figurable>() {
                    eco_format!(
                        "cannot reference {} directly, try putting it into a figure",
                        elem.func().name()
                    )
                } else {
                    eco_format!("cannot reference {}", elem.func().name())
                }
            })
            .at(span)?;

        let numbering = refable
            .numbering()
            .ok_or_else(|| {
                eco_format!("cannot reference {} without numbering", target.func().name())
            })
            .hint(eco_format!(
                "you can enable {} numbering with `#set {}(numbering: \"1.\")`",
                target.func().name(),
                if target.func() == EquationElem::ELEM {
                    "math.equation"
                } else {
                    target.func().name()
                }
            ))
            .at(span)?;

        let loc = target.location().unwrap();
        let numbers = refable.display_number(
            engine,
            loc,
            styles,
            &numbering.clone().trimmed(),
            span,
        )?;

        realize_reference(self, engine, styles, numbers, refable.supplement(), loc, elem)
    }
}

/// Show a reference to `elem`, linking to `loc`.
fn realize_reference(
    reference: &Packed<RefElem>,
    engine: &mut Engine,
    styles: StyleChain,
    numbers: Content,
    supplement: Content,
    loc: Location,
    elem: Content,
) -> SourceResult<Content> {
    let span = reference.span();

    let sup = reference.supplement.get_ref(styles);
    let supplement = match &sup.v {
        Smart::Auto => supplement,
        Smart::Custom(None) => Content::empty(),
        Smart::Custom(Some(supplement)) => supplement
            .resolve(engine, styles, [elem], sup.span)
            .trace(engine.world, Tracepoint::process::<RefElem>, span)?,
    };

    let alt = {
        let supplement = supplement.plain_text();
        let numbering = numbers.plain_text();
        eco_format!("{supplement} {numbering}",)
    };

    let mut content = numbers;
    if !supplement.is_empty() {
        content = supplement + TextElem::packed("\u{a0}") + content;
    }

    content = content.spanned(span);

    Ok(DirectLinkElem::new(loc, content, Some(alt)).pack().spanned(span))
}

/// Turn a reference into a citation.
fn to_citation(
    reference: &Packed<RefElem>,
    engine: &mut Engine,
    styles: StyleChain,
) -> SourceResult<Packed<CiteElem>> {
    let mut elem = Packed::new(CiteElem::new(reference.target).with_supplement(
        match reference.supplement.get_cloned(styles).v {
            Smart::Custom(Some(Supplement::Content(content))) => Some(content),
            _ => None,
        },
    ));

    elem.synthesize(engine, styles)?;

    Ok(elem)
}

/// Additional content for a reference.
#[derive(Debug, Clone, PartialEq, Hash)]
pub enum Supplement {
    Content(Content),
    Func(Func),
}

impl Supplement {
    /// Tries to resolve the supplement into its content.
    pub fn resolve<T: IntoValue>(
        &self,
        engine: &mut Engine,
        styles: StyleChain,
        args: impl IntoIterator<Item = T>,
        span: Span,
    ) -> SourceResult<Content> {
        Ok(match self {
            Supplement::Content(content) => content.clone(),
            Supplement::Func(func) => {
                let context = Context::new(None, Some(styles));
                func.call::<Value>(engine, context.track(), args, span)?.display()
            }
        })
    }
}

cast! {
    Supplement,
    self => match self {
        Self::Content(v) => v.into_value(),
        Self::Func(v) => v.into_value(),
    },
    v: Content => Self::Content(v),
    v: Func => Self::Func(v),
}

/// The form of the reference.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Hash, Cast)]
pub enum RefForm {
    /// Produces a textual reference to a label.
    #[default]
    Normal,
    /// Produces a page reference to a label.
    Page,
}

/// Marks an element as being able to be referenced. This is used to implement
/// the `@ref` element.
pub trait Refable {
    /// The supplement, if not overridden by the reference.
    fn supplement(&self) -> Content;

    /// Returns the numbering of this element.
    fn numbering(&self) -> Option<&Numbering>;

    /// Displays the number of this element, which is located at `loc`, with
    /// the given numbering.
    fn display_number(
        &self,
        engine: &mut Engine,
        loc: Location,
        styles: StyleChain,
        numbering: &Numbering,
        span: Span,
    ) -> SourceResult<Content>;
}

/// The innermost list item or equation line that contains an element, as far
/// as references are concerned.
#[derive(Debug, Clone, PartialEq, Hash)]
enum EnclosingItem {
    /// An item of a numbered list, represented by its located body.
    Numbered(Content),
    /// An item of a bullet list.
    Bullet,
    /// An item of a term list.
    Term,
    /// A line without a number in an equation whose lines are numbered.
    UnnumberedLine,
    /// The element is not part of a list item.
    None,
}

/// Finds the list item or equation number that a reference to the element at
/// the location refers to: The element itself if it is a list item and
/// otherwise the innermost item or line number that contains it.
#[derive(Debug, Clone, PartialEq, Hash)]
struct EnclosingItemIntrospection(Location, Span);

impl Introspect for EnclosingItemIntrospection {
    type Output = EnclosingItem;

    fn introspect(
        &self,
        _: &mut Engine,
        introspector: Tracked<dyn Introspector + '_>,
    ) -> Self::Output {
        let loc = self.0;
        let Some(elem) = introspector.query_first(&Selector::Location(loc)) else {
            return EnclosingItem::None;
        };

        let bodies = Selector::Elem(EnumItemBody::ELEM, None);
        if elem.is::<EnumItem>() {
            // The tags of list items end up after their list, so the item's
            // body comes before it.
            let count = introspector.query_count_before(&bodies, loc);
            return introspector.query(&bodies)[..count]
                .iter()
                .rev()
                .find(|body| body.to_packed::<EnumItemBody>().unwrap().item == Some(loc))
                .map_or(EnclosingItem::None, |body| {
                    EnclosingItem::Numbered(body.clone())
                });
        } else if elem.is::<ListItem>() {
            return EnclosingItem::Bullet;
        } else if elem.is::<TermItem>() {
            return EnclosingItem::Term;
        }

        let contains = |ancestor: &Content, loc: Location| {
            !introspector
                .query(&Selector::Within {
                    selector: Selector::Location(loc).into(),
                    ancestor: Selector::Location(ancestor.location().unwrap()).into(),
                })
                .is_empty()
        };

        let innermost = |selector: Selector| {
            let count = introspector.query_count_before(&selector, loc);
            introspector.query(&selector)[..count]
                .iter()
                .rev()
                .find(|candidate| contains(candidate, loc))
                .cloned()
        };

        // A line of an equation is numbered by the number that encloses it. If
        // there is none, the line has a number only if the whole equation is
        // numbered as one.
        if elem.is::<EquationLine>() {
            if let Some(number) = innermost(Selector::Elem(EquationNumber::ELEM, None)) {
                return EnclosingItem::Numbered(number);
            }
            if let Some(equation) = innermost(Selector::Elem(EquationElem::ELEM, None)) {
                let packed = equation.to_packed::<EquationElem>().unwrap();
                let by_equation = packed.numbering_mode.get(StyleChain::default())
                    == EquationNumberingMode::ByEquation;
                return if by_equation || packed.numbering().is_none() {
                    EnclosingItem::Numbered(equation)
                } else {
                    EnclosingItem::UnnumberedLine
                };
            }
        }

        // Bullet and term lists don't have item bodies, but they only contain
        // items, so containment in a list is containment in one of its items.
        let body = innermost(bodies);
        let list = innermost(Selector::Or(
            [ListElem::ELEM, TermsElem::ELEM]
                .into_iter()
                .map(|elem| Selector::Elem(elem, None))
                .collect(),
        ));

        match (body, list) {
            (Some(body), Some(list)) if !contains(&body, list.location().unwrap()) => {
                EnclosingItem::Numbered(body)
            }
            (_, Some(list)) if list.is::<ListElem>() => EnclosingItem::Bullet,
            (_, Some(_)) => EnclosingItem::Term,
            (Some(body), None) => EnclosingItem::Numbered(body),
            (None, None) => EnclosingItem::None,
        }
    }

    fn diagnose(&self, _: &History<Self::Output>) -> SourceDiagnostic {
        warning!(self.1, "list item containing the referenced element did not stabilize")
    }
}
