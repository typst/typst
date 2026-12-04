use std::num::NonZeroUsize;
use std::sync::Arc;

use az::SaturatingAs;
use comemo::Track;
use ecow::{EcoVec, eco_format};
use typst_library::diag::{At, ExpectInternal, SourceResult, WarningSink, bail, warning};
use typst_library::foundations::{
    Content, Context, IntoValue, NativeElement, NativeRuleMap, Repr, Selector,
    SequenceElem, ShowFn, Smart, StyleChain, Target,
};
use typst_library::introspection::{
    Counter, CounterKey, DocumentIntrospection, Locator, QueryIntrospection,
};
use typst_library::layout::resolve::{Cell, CellGrid, Entry, Header};
use typst_library::layout::{
    BlockElem, ChainElem, ChainSlot, Em, HElem, OuterVAlignment, Sizing,
};
use typst_library::math::EquationElem;
use typst_library::math::ir::resolve_equation;
use typst_library::model::{
    Attribution, BibliographyElem, ButtonAction, CiteElem, CiteGroup, ContentType,
    CslIndentElem, CslLightElem, Destination, DirectLinkElem, DividerElem,
    EarlyLinkResolver, EmphElem, EndnoteElem, EndnoteEntry, EndnotesElem, EnumElem,
    FigureCaption, FigureElem, FootnoteContainer, FootnoteElem, FootnoteEntry,
    FootnoteMarker, FormButton, FormCheckbox, FormChoice, FormElem, FormLabel,
    FormRadioButton, FormRadioGroup, FormTextbox, HeadingElem, HttpMethod, LinkElem,
    LinkTarget, ListElem, OutlineElem, OutlineEntry, OutlineNode, ParElem, ParbreakElem,
    QuoteElem, RefElem, ResolvedLink, StrongElem, TableCell, TableElem, TermsElem,
    TextboxKind, TitleElem, Works, assert_not_inside_form_field, form_fields_selector,
    gen_field_name,
};
use typst_library::routines::Arenas;
use typst_library::text::{
    DropCapElem, HighlightElem, LinebreakElem, OverlineElem, RawElem, RawLine, RubyElem,
    SmallcapsElem, SpaceElem, StrikeElem, SubElem, SuperElem, TextElem, TextSize,
    UnderlineElem,
};
use typst_library::visualize::{Color, ImageElem};
use typst_syntax::Span;

use crate::mathml::convert_math_to_nodes;
use crate::{FrameElem, HtmlAttr, HtmlAttrs, HtmlElem, HtmlTag, attr, css, tag};

/// Registers show rules for the [HTML target](Target::Html).
pub fn register(rules: &mut NativeRuleMap) {
    use Target::{Html, Paged};

    // Model.
    rules.register(Html, PAR_RULE);
    rules.register(Html, STRONG_RULE);
    rules.register(Html, EMPH_RULE);
    rules.register(Html, LIST_RULE);
    rules.register(Html, ENUM_RULE);
    rules.register(Html, TERMS_RULE);
    rules.register(Html, LINK_RULE);
    rules.register(Html, DIRECT_LINK_RULE);
    rules.register(Html, DIVIDER_RULE);
    rules.register(Html, TITLE_RULE);
    rules.register(Html, HEADING_RULE);
    rules.register(Html, FIGURE_RULE);
    rules.register(Html, FIGURE_CAPTION_RULE);
    rules.register(Html, QUOTE_RULE);
    rules.register(Html, FOOTNOTE_RULE);
    rules.register(Html, FOOTNOTE_MARKER_RULE);
    rules.register(Html, FOOTNOTE_CONTAINER_RULE);
    rules.register(Html, FOOTNOTE_ENTRY_RULE);
    rules.register(Html, ENDNOTE_RULE);
    rules.register(Html, ENDNOTE_ENTRY_RULE);
    rules.register(Html, ENDNOTES_RULE);
    rules.register(Html, OUTLINE_RULE);
    rules.register(Html, OUTLINE_ENTRY_RULE);
    rules.register(Html, REF_RULE);
    rules.register(Html, CITE_GROUP_RULE);
    rules.register(Html, BIBLIOGRAPHY_RULE);
    rules.register(Html, CSL_LIGHT_RULE);
    rules.register(Html, CSL_INDENT_RULE);
    rules.register(Html, TABLE_RULE);
    rules.register(Html, TABLE_CELL_RULE);
    rules.register(Html, FORM_RULE);
    rules.register(Html, FORM_BUTTON_RULE);
    rules.register(Html, FORM_CHECKBOX_RULE);
    rules.register(Html, FORM_RADIO_GROUP_RULE);
    rules.register(Html, FORM_RADIO_RULE);
    rules.register(Html, FORM_TEXTBOX_RULE);
    rules.register(Html, FORM_CHOICE_RULE);
    rules.register(Html, FORM_LABEL_RULE);

    // Text.
    rules.register(Html, SUB_RULE);
    rules.register(Html, SUPER_RULE);
    rules.register(Html, UNDERLINE_RULE);
    rules.register(Html, OVERLINE_RULE);
    rules.register(Html, STRIKE_RULE);
    rules.register(Html, HIGHLIGHT_RULE);
    rules.register(Html, SMALLCAPS_RULE);
    rules.register(Html, RAW_RULE);
    rules.register(Html, RAW_LINE_RULE);
    rules.register(Html, RUBY_RULE);
    rules.register(Html, DROP_CAP_RULE);

    // Layout. Without fixed-size areas, a chain's content stays where it is
    // written and its slots show nothing.
    rules.register::<ChainElem>(Html, |elem, _, _| Ok(elem.body.clone()));
    rules.register::<ChainSlot>(Html, |_, _, _| Ok(Content::empty()));
    crate::layout::register(rules);

    // Visualize.
    rules.register(Html, IMAGE_RULE);

    // Math.
    rules.register(Html, EQUATION_RULE);

    // For the HTML target, `html.frame` is a primitive. In the laid-out target,
    // it should be a no-op so that nested frames don't break (things like `show
    // math.equation: html.frame` can result in nested ones).
    rules.register::<FrameElem>(Paged, |elem, _, _| Ok(elem.body.clone()));
}

const PAR_RULE: ShowFn<ParElem> =
    |elem, _, _| Ok(HtmlElem::new(tag::p).with_body(Some(elem.body.clone())).pack());

const STRONG_RULE: ShowFn<StrongElem> =
    |elem, _, _| Ok(HtmlElem::new(tag::strong).with_body(Some(elem.body.clone())).pack());

const EMPH_RULE: ShowFn<EmphElem> =
    |elem, _, _| Ok(HtmlElem::new(tag::em).with_body(Some(elem.body.clone())).pack());

const LIST_RULE: ShowFn<ListElem> = |elem, _, styles| {
    Ok(BlockElem::packed(
        HtmlElem::new(tag::ul)
            .with_body(Some(Content::sequence(elem.children.iter().map(|item| {
                // Text in wide lists shall always turn into paragraphs.
                let mut body = item.body.clone();
                if !elem.tight.get(styles) {
                    body += ParbreakElem::shared();
                }
                HtmlElem::new(tag::li)
                    .with_body(Some(body))
                    .pack()
                    .spanned(item.span())
            }))))
            .pack()
            .spanned(elem.span()),
    ))
};

const ENUM_RULE: ShowFn<EnumElem> = |elem, engine, styles| {
    let mut ol = HtmlElem::new(tag::ol);

    let reversed = elem.reversed.get(styles);
    if reversed {
        ol = ol.with_attr(attr::reversed, "reversed");
    }

    let start = elem.resolve_start(engine, styles);
    if let Some(n) = start.custom() {
        ol = ol.with_attr(attr::start, eco_format!("{n}"));
    }

    let start = start.unwrap_or_else(|| elem.default_start(reversed));
    let parents = styles.get_cloned(EnumElem::parents);
    let mut items = vec![];
    let numbers = elem.numbers(start, reversed, styles);
    for (item, number) in elem.children.iter().zip(numbers) {
        let mut li = HtmlElem::new(tag::li);
        if let Smart::Custom(nr) = item.number.get(styles) {
            li = li.with_attr(attr::value, eco_format!("{nr}"));
        }
        // Text in wide enums shall always turn into paragraphs.
        let mut body = item.body.clone();
        if !elem.tight.get(styles) {
            body += ParbreakElem::shared();
        }
        let li = li.with_body(Some(body)).pack().spanned(item.span());
        items.push(elem.item_body(engine, styles, item, &parents, number, li)?);
    }

    let body = Content::sequence(items);
    Ok(BlockElem::packed(ol.with_body(Some(body)).pack().spanned(elem.span())))
};

const TERMS_RULE: ShowFn<TermsElem> = |elem, _, styles| {
    Ok(BlockElem::packed(
        HtmlElem::new(tag::dl)
            .with_body(Some(Content::sequence(elem.children.iter().flat_map(|item| {
                // Text in wide term lists shall always turn into paragraphs.
                let mut description = item.description.clone();
                if !elem.tight.get(styles) {
                    description += ParbreakElem::shared();
                }

                [
                    HtmlElem::new(tag::dt)
                        .with_body(Some(item.term.clone()))
                        .pack()
                        .spanned(item.term.span()),
                    HtmlElem::new(tag::dd)
                        .with_body(Some(description))
                        .pack()
                        .spanned(item.description.span()),
                ]
            }))))
            .pack()
            .spanned(elem.span()),
    ))
};

// Also check `PATCHED_LINK_RULE` in `docs/src/main.rs` when editing this.
const LINK_RULE: ShowFn<LinkElem> = |elem, engine, _| {
    let span = elem.span();
    let dest = elem.dest.resolve_early(engine, span)?;

    let href = match dest {
        Destination::Url(url) => Some(url.clone().into_inner()),
        Destination::Position(_) => {
            engine
                .sink
                .warn(warning!(span, "positional link was ignored during HTML export"));
            None
        }
        Destination::Location(location) => Some(
            EarlyLinkResolver::new(elem.location().unwrap(), span)
                .resolve(engine, location)
                .and_then(|link| link.into_relative_uri())
                .at(span)?,
        ),
    };

    Ok(HtmlElem::new(tag::a)
        .with_optional_attr(attr::href, href)
        .with_body(Some(elem.body.clone()))
        .pack())
};

const DIRECT_LINK_RULE: ShowFn<DirectLinkElem> = |elem, _, _| {
    Ok(LinkElem::new(
        LinkTarget::Dest(Destination::Location(elem.loc)),
        elem.body.clone(),
    )
    .pack())
};

const DIVIDER_RULE: ShowFn<DividerElem> = |elem, _, _| {
    Ok(BlockElem::packed(HtmlElem::new(tag::hr).pack().spanned(elem.span())))
};

const TITLE_RULE: ShowFn<TitleElem> = |elem, _, styles| {
    Ok(BlockElem::packed(
        HtmlElem::new(tag::h1)
            .with_body(Some(elem.resolve_body(styles).at(elem.span())?))
            .pack()
            .spanned(elem.span()),
    ))
};

const HEADING_RULE: ShowFn<HeadingElem> = |elem, engine, styles| {
    let span = elem.span();

    let mut realized = elem.body.clone();
    if let Some(numbering) = elem.numbering.get_ref(styles).as_ref() {
        let location = elem.location().unwrap();
        let numbering = Counter::of(HeadingElem::ELEM)
            .display_at(engine, location, styles, numbering, span)?
            .spanned(span);
        realized = numbering + SpaceElem::shared().clone() + realized;
    }

    // HTML's h1 is closer to a title element. There should only be one.
    // Meanwhile, a level 1 Typst heading is a section heading. For this
    // reason, levels are offset by one: A Typst level 1 heading becomes
    // a `<h2>`.
    let level = elem.resolve_level(styles).get();
    Ok(BlockElem::packed(if level >= 6 {
        engine.sink.warn(warning!(
            span,
            "heading of level {} was transformed to \
             <div role=\"heading\" aria-level=\"{}\">, which is not \
             supported by all assistive technology",
            level, level + 1;
            hint: "HTML only supports <h1> to <h6>, not <h{}>", level + 1;
            hint: "you may want to restructure your document so that \
                   it doesn't contain deep headings";
        ));
        HtmlElem::new(tag::div)
            .with_body(Some(realized))
            .with_attr(attr::role, "heading")
            .with_attr(attr::aria_level, eco_format!("{}", level + 1))
            .pack()
            .spanned(elem.span())
    } else {
        let t = [tag::h2, tag::h3, tag::h4, tag::h5, tag::h6][level - 1];
        HtmlElem::new(t).with_body(Some(realized)).pack().spanned(elem.span())
    }))
};

const FIGURE_RULE: ShowFn<FigureElem> = |elem, _, styles| {
    let span = elem.span();
    let mut realized = elem.body.clone();

    // Build the caption, if any.
    if let Some(caption) = elem.caption.get_cloned(styles) {
        realized = match caption.position.get(styles) {
            OuterVAlignment::Top => caption.pack() + realized,
            OuterVAlignment::Bottom => realized + caption.pack(),
        };
    }

    // Ensure that the body is considered a paragraph.
    realized += ParbreakElem::shared().clone().spanned(span);

    Ok(BlockElem::packed(
        HtmlElem::new(tag::figure)
            .with_body(Some(realized))
            .with_optional_attr(attr::aria_label, elem.alt.get_cloned(styles))
            .pack()
            .spanned(elem.span()),
    ))
};

const FIGURE_CAPTION_RULE: ShowFn<FigureCaption> = |elem, engine, styles| {
    Ok(BlockElem::packed(
        HtmlElem::new(tag::figcaption)
            .with_body(Some(elem.realize(engine, styles)?))
            .pack()
            .spanned(elem.span()),
    ))
};

const QUOTE_RULE: ShowFn<QuoteElem> = |elem, _, styles| {
    let span = elem.span();
    let block = elem.block.get(styles);

    let mut realized = elem.body.clone();

    if elem.quotes.get(styles).unwrap_or(!block) {
        realized = QuoteElem::quoted(realized, styles);
    }

    let attribution = elem.attribution.get_ref(styles);

    if block {
        let mut blockquote = HtmlElem::new(tag::blockquote).with_body(Some(realized));
        if let Some(Attribution::Content(attribution)) = attribution
            && let Some(link) = attribution.to_packed::<LinkElem>()
            && let LinkTarget::Dest(Destination::Url(url)) = &link.dest
        {
            blockquote = blockquote.with_attr(attr::cite, url.clone().into_inner());
        }

        realized = BlockElem::packed(blockquote.pack().spanned(span));

        if let Some(attribution) = attribution.as_ref() {
            realized += attribution.realize(span);
            realized += ParbreakElem::shared();
        }
    } else if let Some(Attribution::Label(label)) = attribution {
        realized += SpaceElem::shared().clone();
        realized += CiteElem::new(*label).pack().spanned(span);
    }

    Ok(realized)
};

const FOOTNOTE_RULE: ShowFn<FootnoteElem> = |elem, engine, styles| {
    let span = elem.span();

    // The footnote number that links to the footnote entry.
    let link = elem.realize(engine, styles)?;
    let sup = SuperElem::new(link)
        .pack()
        .styled(HtmlElem::role.set(Some("doc-noteref".into())))
        .spanned(span);

    // Indicates the presence of a default footnote rule to emit an error when
    // no footnote container is available.
    let marker = FootnoteMarker::new().pack().spanned(span);

    Ok(HElem::hole().clone() + sup + marker)
};

const FOOTNOTE_MARKER_RULE: ShowFn<FootnoteMarker> = |_, _, _| Ok(Content::empty());

const FOOTNOTE_CONTAINER_RULE: ShowFn<FootnoteContainer> = |elem, engine, _| {
    let mut selector = FootnoteElem::ELEM.select();

    // In bundle export, we only want the footnotes in the current document.
    if let Some(doc_location) =
        engine.introspect(DocumentIntrospection(elem.location().unwrap(), elem.span()))
    {
        selector = Selector::Within {
            selector: Arc::new(FootnoteElem::ELEM.select()),
            ancestor: Arc::new(doc_location.into()),
        };
    }

    // Create entries for all footnotes in the document.
    let notes = engine.introspect(QueryIntrospection(selector, elem.span()));
    let items = notes.into_iter().filter_map(|note| {
        let note = note.into_packed::<FootnoteElem>().unwrap();
        if note.is_ref() {
            return None;
        }

        let loc = note.location().unwrap();
        let span = note.span();
        Some(
            HtmlElem::new(tag::li)
                .with_body(Some(FootnoteEntry::new(note).pack().spanned(span)))
                .with_parent(loc)
                .pack()
                .located(loc.variant(1))
                .spanned(span),
        )
    });

    // Don't create a container if we filtered out all notes.
    let mut items = items.peekable();
    if items.peek().is_none() {
        return Ok(Content::empty());
    }

    // There can be multiple footnotes in a container, so they semantically
    // represent an ordered list. However, the list is already numbered with the
    // footnote superscripts in the DOM, so we turn off CSS' list enumeration.
    let list = HtmlElem::new(tag::ol)
        .with_css(css::Properties::new().with("list-style-type", "none"))
        .with_body(Some(Content::sequence(items)))
        .pack();

    // The user may want to style the whole footnote element so we wrap it in an
    // additional selectable container. This is also how it's done in the ARIA
    // spec (although there, the section also contains an additional heading).
    Ok(BlockElem::packed(
        HtmlElem::new(tag::section)
            .with_attr(attr::role, "doc-endnotes")
            .with_body(Some(list))
            .pack()
            .spanned(elem.span()),
    ))
};

const FOOTNOTE_ENTRY_RULE: ShowFn<FootnoteEntry> = |elem, engine, styles| {
    let (sup, body) = elem.realize(engine, styles)?;

    // The prefix is a link back to the first footnote reference, so
    // `doc-backlink` is the appropriate ARIA role.
    let prefix = sup
        .styled(HtmlElem::role.set(Some("doc-backlink".into())))
        .spanned(elem.span());

    // We do not use the ARIA role `doc-footnote` because it "is only for
    // representing individual notes that occur within the body of a work" (see
    // <https://www.w3.org/TR/dpub-aria-1.1/#doc-footnote>). Our footnotes more
    // appropriately modelled as ARIA endnotes. This is also in line with how
    // Pandoc handles footnotes.
    Ok(prefix + body)
};

const ENDNOTE_RULE: ShowFn<EndnoteElem> = |elem, engine, styles| {
    let link = elem.realize(engine, styles)?;
    let sup = SuperElem::new(link)
        .pack()
        .styled(HtmlElem::role.set(Some("doc-noteref".into())))
        .spanned(elem.span());
    Ok(HElem::hole().clone() + sup)
};

const ENDNOTE_ENTRY_RULE: ShowFn<EndnoteEntry> = |elem, engine, styles| {
    let (sup, body) = elem.realize(engine, styles)?;
    let prefix = sup
        .styled(HtmlElem::role.set(Some("doc-backlink".into())))
        .spanned(elem.span());
    Ok(prefix + body)
};

/// Uses the same DOM as the footnote container.
const ENDNOTES_RULE: ShowFn<EndnotesElem> = |elem, engine, styles| {
    let items = elem.notes(engine).into_iter().map(|note| {
        let loc = note.location().unwrap();
        let span = note.span();
        HtmlElem::new(tag::li)
            .with_body(Some(EndnoteEntry::new(note).pack().spanned(span)))
            .with_parent(loc)
            .pack()
            .located(loc.variant(1))
            .spanned(span)
    });

    let mut items = items.peekable();
    if items.peek().is_none() {
        return Ok(Content::empty());
    }

    let list = HtmlElem::new(tag::ol)
        .with_css(css::Properties::new().with("list-style-type", "none"))
        .with_body(Some(Content::sequence(items)))
        .pack();

    Ok(BlockElem::packed(
        HtmlElem::new(tag::section)
            .with_attr(attr::role, "doc-endnotes")
            .with_body(Some(elem.realize_title(styles).unwrap_or_default() + list))
            .pack()
            .spanned(elem.span()),
    ))
};

const OUTLINE_RULE: ShowFn<OutlineElem> = |elem, engine, styles| {
    fn convert_list(list: Vec<OutlineNode>) -> Content {
        // The Digital Publishing ARIA spec also proposed to add
        // `role="directory"` to the `<ol>` element, but this role is
        // deprecated, so we don't do that. The elements are already easily
        // selectable via `nav[role="doc-toc"] ol`.
        HtmlElem::new(tag::ol)
            .with_css(css::Properties::new().with("list-style-type", "none"))
            .with_body(Some(Content::sequence(list.into_iter().map(convert_node))))
            .pack()
    }

    fn convert_node(node: OutlineNode) -> Content {
        let body = if !node.children.is_empty() {
            // The `<div>` is not technically necessary, but otherwise it
            // auto-wraps in a `<p>`, which results in bad spacing. Perhaps, we
            // can remove this in the future. See also:
            // <https://github.com/typst/typst/issues/5907>
            HtmlElem::new(tag::div).with_body(Some(node.entry.pack())).pack()
                + convert_list(node.children)
        } else {
            node.entry.pack()
        };
        HtmlElem::new(tag::li).with_body(Some(body)).pack()
    }

    let title = elem.realize_title(styles);
    let tree = elem.realize_tree(engine, styles)?;
    let list = convert_list(tree);

    Ok(BlockElem::packed(
        HtmlElem::new(tag::nav)
            .with_attr(attr::role, "doc-toc")
            .with_body(Some(title.unwrap_or_default() + list))
            .pack()
            .spanned(elem.span()),
    ))
};

const OUTLINE_ENTRY_RULE: ShowFn<OutlineEntry> = |elem, engine, styles| {
    let span = elem.span();
    let context = Context::new(None, Some(styles));

    let mut realized = elem.body().at(span)?;

    if let Some(prefix) = elem.prefix(engine, context.track(), span)? {
        let wrapped = HtmlElem::new(tag::span)
            .with_attr(attr::class, "prefix")
            .with_body(Some(prefix))
            .pack()
            .spanned(span);

        let separator = match elem.element.to_packed::<FigureElem>() {
            Some(elem) => elem.resolve_separator(styles),
            None => SpaceElem::shared().clone(),
        };

        realized = Content::sequence([wrapped, separator, realized]);
    }

    let loc = elem.element_location().at(span)?;
    let dest = Destination::Location(loc);

    Ok(LinkElem::new(dest.into(), realized).pack())
};

const REF_RULE: ShowFn<RefElem> = |elem, engine, styles| elem.realize(engine, styles);

const CITE_GROUP_RULE: ShowFn<CiteGroup> = |elem, engine, _| {
    Ok(elem
        .realize(engine)?
        .styled(HtmlElem::role.set(Some("doc-biblioref".into()))))
};

// For the bibliography, we have a few elements that should be styled (e.g.
// indent), but inline styles are not apprioriate because they couldn't be
// properly overridden. For those, we currently emit classes so that a user can
// style them with CSS, but do not emit any styles ourselves.
const BIBLIOGRAPHY_RULE: ShowFn<BibliographyElem> = |elem, engine, styles| {
    let loc = elem.location().unwrap();
    let span = elem.span();
    let works = Works::generate(engine, elem.span())?;
    let bibliography = works.bibliography(loc, span)?;

    let items = bibliography.entries.iter().map(|entry| {
        let mut realized = entry.body.clone();

        if let Some(mut prefix) = entry.prefix.clone() {
            // If we have a link back to the first citation referencing this
            // entry, attach the appropriate role.
            if prefix.is::<DirectLinkElem>() {
                prefix = prefix.set(HtmlElem::role, Some("doc-backlink".into()));
            }

            let wrapped = HtmlElem::new(tag::span)
                .with_attr(attr::class, "prefix")
                .with_body(Some(prefix))
                .pack()
                .spanned(span);

            let separator = SpaceElem::shared().clone();
            realized = Content::sequence([wrapped, separator, realized]);
        }

        HtmlElem::new(tag::li)
            .with_body(Some(realized))
            .pack()
            .located(entry.backlink)
            .spanned(span)
    });

    let title = elem.realize_title(styles);
    let list = HtmlElem::new(tag::ul)
        .with_css(css::Properties::new().with("list-style-type", "none"))
        .with_body(Some(Content::sequence(items)))
        .pack()
        .spanned(span);

    Ok(BlockElem::packed(
        HtmlElem::new(tag::section)
            .with_attr(attr::role, "doc-bibliography")
            .with_optional_attr(
                attr::class,
                bibliography.hanging_indent.then_some("hanging-indent"),
            )
            .with_body(Some(title.unwrap_or_default() + list))
            .pack()
            .spanned(elem.span()),
    ))
};

const CSL_LIGHT_RULE: ShowFn<CslLightElem> = |elem, _, _| {
    Ok(HtmlElem::new(tag::span)
        .with_attr(attr::class, "light")
        .with_body(Some(elem.body.clone()))
        .pack())
};

const CSL_INDENT_RULE: ShowFn<CslIndentElem> = |elem, _, _| {
    Ok(BlockElem::packed(
        HtmlElem::new(tag::div)
            .with_attr(attr::class, "indent")
            .with_body(Some(elem.body.clone()))
            .pack()
            .spanned(elem.span()),
    ))
};

const TABLE_RULE: ShowFn<TableElem> = |elem, _, styles| {
    let grid = elem.grid.as_ref().unwrap();
    Ok(show_cellgrid(grid, styles, elem.span()))
};

fn show_cellgrid(grid: &CellGrid, styles: StyleChain, span: Span) -> Content {
    let elem = |tag, body| HtmlElem::new(tag).with_body(Some(body)).pack().spanned(span);
    let mut rows: Vec<_> = grid.entries.chunks(grid.non_gutter_column_count()).collect();

    let tr = |tag, row: &[Entry]| {
        let row = row
            .iter()
            .filter_map(|entry| entry.as_cell())
            .map(|cell| show_cell(tag, cell, styles));
        elem(tag::tr, Content::sequence(row))
    };

    // TODO(subfooters): similarly to headers, take consecutive footers from
    // the end for 'tfoot'.
    let footer = grid.footer.as_ref().map(|ft| {
        // Convert from gutter to non-gutter coordinates. Use ceil as it might
        // include the previous gutter row
        // (cf. typst-library/layout/grid/resolve.rs).
        let footer_start = if grid.has_gutter { ft.start.div_ceil(2) } else { ft.start };
        let rows = rows.drain(footer_start..);
        elem(tag::tfoot, Content::sequence(rows.map(|row| tr(tag::td, row))))
    });

    // Header range converting from gutter (doubled) to non-gutter coordinates.
    let header_range = |hd: &Header| {
        if grid.has_gutter {
            // Use ceil as it might be `2 * row_amount - 1` if the header is at
            // the end (cf. typst-library/layout/grid/resolve.rs).
            hd.range.start / 2..hd.range.end.div_ceil(2)
        } else {
            hd.range.clone()
        }
    };

    // Store all consecutive headers at the start in 'thead'. All remaining
    // headers are just 'th' rows across the table body.
    let mut consecutive_header_end = 0;
    let first_mid_table_header = grid
        .headers
        .iter()
        .take_while(|hd| {
            let range = header_range(hd);
            let is_consecutive = range.start == consecutive_header_end;
            consecutive_header_end = range.end;
            is_consecutive
        })
        .count();

    let (y_offset, header) = if first_mid_table_header > 0 {
        let removed_header_rows =
            header_range(&grid.headers[first_mid_table_header - 1]).end;
        let rows = rows.drain(..removed_header_rows);

        (
            removed_header_rows,
            Some(elem(tag::thead, Content::sequence(rows.map(|row| tr(tag::th, row))))),
        )
    } else {
        (0, None)
    };

    // TODO: Consider improving accessibility properties of multi-level headers
    // inside tables in the future, e.g. indicating which columns they are
    // relative to and so on. See also:
    // https://www.w3.org/WAI/tutorials/tables/multi-level/
    let mut next_header = first_mid_table_header;
    let mut body =
        Content::sequence(rows.into_iter().enumerate().map(|(relative_y, row)| {
            let y = relative_y + y_offset;
            if let Some(current_header_range) =
                grid.headers.get(next_header).map(|h| header_range(h))
                && current_header_range.contains(&y)
            {
                if y + 1 == current_header_range.end {
                    next_header += 1;
                }

                tr(tag::th, row)
            } else {
                tr(tag::td, row)
            }
        }));

    if header.is_some() || footer.is_some() {
        body = elem(tag::tbody, body);
    }

    let content = header.into_iter().chain(core::iter::once(body)).chain(footer);
    BlockElem::packed(elem(tag::table, Content::sequence(content)))
}

fn show_cell(tag: HtmlTag, cell: &Cell, styles: StyleChain) -> Content {
    let cell = cell.body.clone();
    let Some(cell) = cell.to_packed::<TableCell>() else { return cell };
    let mut attrs = HtmlAttrs::new();
    let span = |n: NonZeroUsize| (n != NonZeroUsize::MIN).then(|| n.to_string());
    if let Some(colspan) = span(cell.colspan.get(styles)) {
        attrs.push(attr::colspan, colspan);
    }
    if let Some(rowspan) = span(cell.rowspan.get(styles)) {
        attrs.push(attr::rowspan, rowspan);
    }
    HtmlElem::new(tag)
        .with_body(Some(cell.clone().pack()))
        .with_attrs(attrs)
        .pack()
        .spanned(cell.span())
}

const TABLE_CELL_RULE: ShowFn<TableCell> = |elem, _, _| Ok(elem.body.clone());

const FORM_RULE: ShowFn<FormElem> = |elem, _, styles| {
    elem.assert_not_inside_form(styles)?;
    let mut attributes = HtmlAttrs::new();

    if let Some(target) = elem.target.get_cloned(styles).transpose() {
        attributes.push(attr::action, &*target.v.url);

        if let Smart::Custom(content_type) = target.v.content_type {
            if target.v.method == HttpMethod::Get
                && content_type != ContentType::UrlEncoded
            {
                bail!(
                    target.span,
                    "method `\"get\"` is only supported with content-type `\"url-encoded\"`"
                );
            }
            let content_type = match content_type {
                ContentType::UrlEncoded => "application/x-www-form-urlencoded",
                ContentType::Multipart => "multipart/form-data",
                ContentType::Plain => "text/plain",
                ContentType::Pdf | ContentType::Fdf | ContentType::Xfdf => {
                    bail!(
                        target.span,
                        "content-type `{}` is not supported in HTML export",
                        content_type.into_value().repr()
                    )
                }
            };
            attributes.push(attr::enctype, content_type);
        }

        let method = match target.v.method {
            HttpMethod::Get => "get",
            HttpMethod::Post => "post",
        };
        attributes.push(attr::method, method);
    }

    Ok(HtmlElem::new(tag::form)
        .with_attrs(attributes)
        .with_body(Some(elem.body.clone()))
        .pack())
};

const FORM_BUTTON_RULE: ShowFn<FormButton> = |elem, engine, styles| {
    let span = elem.span();
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    let mut attributes = HtmlAttrs::new();
    let action = match elem.action.get(styles) {
        Some(ButtonAction::Submit) => "submit",
        Some(ButtonAction::Reset) => "reset",
        None => "button",
    };
    attributes.push(attr::r#type, action);

    if let Smart::Custom(name) = elem.name.get_ref(styles) {
        attributes.push(attr::name, name);
    }

    if elem.disabled.get(styles) {
        attributes.push(attr::disabled, "");
    }

    let mut css = css::Properties::build(engine.binding_guard(span));
    set_css_width_height(&mut css, elem.width.get(styles), elem.height.get(styles));

    Ok(BlockElem::packed(
        HtmlElem::new(tag::button)
            .with_attrs(attributes)
            .with_css(css.finish())
            .with_body(Some(elem.body.clone()))
            .pack()
            .spanned(span),
    ))
};

const FORM_CHECKBOX_RULE: ShowFn<FormCheckbox> = |elem, engine, styles| {
    let span = elem.span();
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    let mut attributes = HtmlAttrs::new();
    attributes.push(attr::r#type, "checkbox");
    if let Smart::Custom(name) = elem.name.get_ref(styles) {
        attributes.push(attr::name, name);
    }

    if elem.checked.get(styles) {
        attributes.push(attr::checked, "");
    }

    if elem.disabled.get(styles) {
        attributes.push(attr::disabled, "");
    }

    if elem.required.get(styles) {
        attributes.push(attr::required, "");
    }

    let mut css = css::Properties::build(engine.binding_guard(span));
    set_css_width_height(&mut css, elem.width.get(styles), elem.height.get(styles));

    Ok(BlockElem::packed(
        HtmlElem::new(tag::input)
            .with_attrs(attributes)
            .with_css(css.finish())
            .pack()
            .spanned(span),
    ))
};

const FORM_RADIO_GROUP_RULE: ShowFn<FormRadioGroup> = |elem, engine, styles| {
    let span = elem.span();
    FormElem::try_from_styles(elem, &styles)?;

    let mut attributes = HtmlAttrs::new();

    if elem.disabled.get(styles) {
        attributes.push(attr::disabled, "");
    }

    let selected = elem.resolve_selected_early(engine, styles);
    engine.delay(selected);

    let legend = elem.title.get_cloned(styles).map(|title| {
        let span = title.span();
        HtmlElem::new(tag::legend).with_body(Some(title)).pack().spanned(span)
    });

    let body = Content::sequence([legend, Some(elem.body.clone())].into_iter().flatten())
        .spanned(span);

    Ok(HtmlElem::new(tag::fieldset)
        .with_attrs(attributes)
        .with_body(Some(body))
        .pack())
};

const FORM_RADIO_RULE: ShowFn<FormRadioButton> = |elem, engine, styles| {
    let span = elem.span();
    assert_not_inside_form_field(elem, styles)?;
    let group = FormRadioGroup::try_from_styles(elem, &styles)?;
    let mut attributes = HtmlAttrs::new();
    attributes.push(attr::r#type, "radio");
    if let Smart::Custom(value) = elem.value.get_ref(styles) {
        attributes.push(attr::value, value);
    }

    let selected = group.selected.get_ref(styles);
    if selected.is_some() && selected == &elem.label() {
        attributes.push(attr::checked, "");
    }

    if group.required.get(styles) {
        attributes.push(attr::required, "");
    }

    let group_name =
        group
            .name
            .get_cloned(styles)
            .map(SourceResult::Ok)
            .unwrap_or_else(|| {
                let counter =
                    Counter::new(CounterKey::Selector(form_fields_selector().clone()));
                let context = Context::new(group.location(), Some(styles));
                let counter_state = counter.get(engine, context.track(), span)?;
                Ok(gen_field_name(counter_state.first()))
            })?;
    attributes.push(attr::name, group_name);

    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    set_css_width_height(&mut css, elem.width.get(styles), elem.height.get(styles));

    Ok(BlockElem::packed(
        HtmlElem::new(tag::input)
            .with_attrs(attributes)
            .with_css(css.finish())
            .pack()
            .spanned(span),
    ))
};

const FORM_TEXTBOX_RULE: ShowFn<FormTextbox> = |elem, engine, styles| {
    let span = elem.span();
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    let mut attributes = HtmlAttrs::new();
    if let Smart::Custom(name) = elem.name.get_ref(styles) {
        attributes.push(attr::name, name);
    }

    if elem.disabled.get(styles) {
        attributes.push(attr::disabled, "");
    }

    if elem.required.get(styles) {
        attributes.push(attr::required, "");
    }

    if let Some(max_length) = elem.max_length.get(styles) {
        attributes.push(attr::maxlength, max_length.to_string());
    }

    let kind = elem.kind.get(styles);
    if kind == TextboxKind::FixedWidth {
        engine.sink.warn(warning!(
            span, "`kind: \"fixed-width\"` property was ignored during HTML export";
            hint: "fixed-width textboxes are not supported in this export format";
            hint: "textbox is treated as single-line instead";
        ));
    }

    elem.validate_value_length(styles)?;

    if let Some(placeholder) = elem.placeholder.get_ref(styles) {
        attributes.push(attr::placeholder, placeholder);
    }

    if let Smart::Custom(spellcheck) = elem.spellcheck.get(styles) {
        attributes.push(attr::spellcheck, if spellcheck { "true" } else { "false" });
        attributes.push(attr::autocorrect, if spellcheck { "on" } else { "off" });
    }

    let mut css = css::Properties::build(engine.binding_guard(span));
    set_css_width_height(&mut css, elem.width.get(styles), elem.height.get(styles));

    let is_textarea = kind == TextboxKind::MultiLine;
    let value = elem.value.get_ref(styles).as_ref();
    let body = if is_textarea {
        let body = value.map(|value| TextElem::packed(value).spanned(span));

        HtmlElem::new(tag::textarea)
            .with_attrs(attributes)
            .with_css(css.finish())
            .with_body(body)
            .pack()
            .spanned(span)
    } else {
        attributes.push(attr::r#type, "text");

        if let Some(value) = value {
            attributes.push(attr::value, value);
        }

        HtmlElem::new(tag::input)
            .with_attrs(attributes)
            .with_css(css.finish())
            .pack()
            .spanned(span)
    };
    Ok(BlockElem::packed(body))
};

const FORM_CHOICE_RULE: ShowFn<FormChoice> = |elem, engine, styles| {
    let span = elem.span();
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    let mut attributes = HtmlAttrs::new();
    if let Smart::Custom(name) = elem.name.get_ref(styles) {
        attributes.push(attr::name, name);
    }

    let options = elem.options.get_ref(styles);
    let selected_values = elem
        .value_indices
        .as_ref()
        .expect_internal("synthesized `value_indices` not set")
        .at(span)?;
    let multiple = elem.multiple.get(styles);

    if multiple {
        attributes.push(attr::multiple, "");
    }

    if elem.disabled.get(styles) {
        attributes.push(attr::disabled, "");
    }

    if elem.required.get(styles) {
        attributes.push(attr::required, "");
    }

    let body = options
        .0
        .iter()
        .enumerate()
        .map(|(i, option)| {
            let body = TextElem::packed(option.display_or_mapping_name()).spanned(span);
            let mut option_attrs = HtmlAttrs::new();
            option_attrs.push(attr::value, &option.mapping_name);

            if selected_values.contains(&i) {
                option_attrs.push(attr::selected, "");
            }

            HtmlElem::new(tag::option)
                .with_attrs(option_attrs)
                .with_body(Some(body))
                .pack()
                .spanned(span)
        })
        .collect();

    let mut css = css::Properties::build(engine.binding_guard(span));
    set_css_width_height(&mut css, elem.width.get(styles), elem.height.get(styles));

    Ok(BlockElem::packed(
        HtmlElem::new(tag::select)
            .with_attrs(attributes)
            .with_css(css.finish())
            .with_body(Some(SequenceElem::new(body).pack()))
            .pack()
            .spanned(span),
    ))
};

const FORM_LABEL_RULE: ShowFn<FormLabel> = |elem, engine, _| {
    let span = elem.span();
    let location = elem.resolve_early(engine, span)?;

    let id = EarlyLinkResolver::new(elem.location().unwrap(), span)
        .resolve(engine, location)
        .and_then(|link| match link {
            ResolvedLink::Local { anchor } => Ok(anchor),
            ResolvedLink::Cross { .. } => {
                bail!("form labels can only target fields in the same document")
            }
        })
        .at(span)?;

    Ok(HtmlElem::new(tag::label)
        .with_attr(attr::r#for, id)
        .with_body(Some(elem.body.clone()))
        .pack())
};

const SUB_RULE: ShowFn<SubElem> =
    |elem, _, _| Ok(HtmlElem::new(tag::sub).with_body(Some(elem.body.clone())).pack());

const SUPER_RULE: ShowFn<SuperElem> =
    |elem, _, _| Ok(HtmlElem::new(tag::sup).with_body(Some(elem.body.clone())).pack());

const UNDERLINE_RULE: ShowFn<UnderlineElem> = |elem, _, _| {
    // Note: In modern HTML, `<u>` is not the underline element, but
    // rather an "Unarticulated Annotation" element (see HTML spec
    // 4.5.22). Using `text-decoration` instead is recommended by MDN.
    Ok(HtmlElem::new(tag::span)
        .with_css(css::Properties::new().with("text-decoration", "underline"))
        .with_body(Some(elem.body.clone()))
        .pack())
};

const OVERLINE_RULE: ShowFn<OverlineElem> = |elem, _, _| {
    Ok(HtmlElem::new(tag::span)
        .with_css(css::Properties::new().with("text-decoration", "overline"))
        .with_body(Some(elem.body.clone()))
        .pack())
};

const STRIKE_RULE: ShowFn<StrikeElem> =
    |elem, _, _| Ok(HtmlElem::new(tag::s).with_body(Some(elem.body.clone())).pack());

const HIGHLIGHT_RULE: ShowFn<HighlightElem> =
    |elem, _, _| Ok(HtmlElem::new(tag::mark).with_body(Some(elem.body.clone())).pack());

const SMALLCAPS_RULE: ShowFn<SmallcapsElem> = |elem, _, styles| {
    let variant = if elem.all.get(styles) { "all-small-caps" } else { "small-caps" };
    Ok(HtmlElem::new(tag::span)
        .with_css(css::Properties::new().with("font-variant-caps", variant))
        .with_body(Some(elem.body.clone()))
        .pack())
};

const RAW_RULE: ShowFn<RawElem> = |elem, _, styles| {
    let lines = elem.lines.as_deref().unwrap_or_default();

    let mut seq = EcoVec::with_capacity((2 * lines.len()).saturating_sub(1));
    for (i, line) in lines.iter().enumerate() {
        if i != 0 {
            seq.push(LinebreakElem::shared().clone());
        }

        seq.push(line.clone().pack());
    }

    let lang = elem.lang.get_ref(styles);
    let code = HtmlElem::new(tag::code)
        .with_optional_attr(const { HtmlAttr::constant("data-lang") }, lang.clone())
        .with_body(Some(Content::sequence(seq)))
        .pack()
        .spanned(elem.span());

    Ok(if elem.block.get(styles) {
        BlockElem::packed(
            HtmlElem::new(tag::pre)
                .with_body(Some(code))
                .pack()
                .spanned(elem.span()),
        )
    } else {
        code
    })
};

/// This is used by `RawElem::synthesize` through a routine.
///
/// It's a temporary workaround until `TextElem::fill` is supported in HTML
/// export.
#[doc(hidden)]
pub fn html_span_filled(content: Content, color: Color) -> Content {
    let span = content.span();
    HtmlElem::new(tag::span)
        .with_css(css::Properties::build(()).with("color", color).finish())
        .with_body(Some(content))
        .pack()
        .spanned(span)
}

const RAW_LINE_RULE: ShowFn<RawLine> = |elem, _, _| Ok(elem.body.clone());

const RUBY_RULE: ShowFn<RubyElem> = |elem, engine, styles| {
    let span = elem.span();
    let segments = elem.segments().at(span)?;

    // Browsers render `<rt>` at half size by default.
    let mut annotation_css = css::Properties::build(engine.binding_guard(span));
    let TextSize(size) = elem.size.get(styles);
    if size != Em::new(0.5).into() {
        annotation_css.push("font-size", size);
    }
    let annotation_css = annotation_css.finish();

    let mut body = EcoVec::with_capacity(2 * segments.len());
    for (base, annotation) in segments {
        body.push(base.clone());
        body.push(
            HtmlElem::new(tag::rt)
                .with_css(annotation_css.clone())
                .with_body(Some(annotation.clone()))
                .pack(),
        );
    }

    let mut ruby = HtmlElem::new(tag::ruby);
    if elem.position.get(styles) == OuterVAlignment::Bottom {
        ruby = ruby.with_css(css::Properties::new().with("ruby-position", "under"));
    }
    Ok(ruby.with_body(Some(Content::sequence(body))).pack())
};

const DROP_CAP_RULE: ShowFn<DropCapElem> = |elem, engine, styles| {
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    css.push("initial-letter", eco_format!("{}", elem.lines.get(styles)).as_str());
    css.push("margin-inline-end", elem.gap.get(styles));
    Ok(HtmlElem::new(tag::span)
        .with_css(css.finish())
        .with_body(Some(elem.body.clone()))
        .pack())
};

// Also check `PATCHED_IMAGE_RULE` in `docs/src/main.rs` when editing this.
const IMAGE_RULE: ShowFn<ImageElem> = |elem, engine, styles| {
    let image = elem.decode(engine, styles)?;

    let mut attrs = HtmlAttrs::new();
    let src = typst_svg::WebImage::new(&image).to_base64_url();
    attrs.push(attr::src, src);

    if let Some(alt) = elem.alt.get_cloned(styles) {
        attrs.push(attr::alt, alt);
    }

    // The `width` and `height` properties on the HTML element are only used to
    // reserve space while the browser is fetching. They are integers. Still, in
    // case of fractional image sizes, rounding is better than nothing and will
    // not disrupt the aspect ratio of the final image.
    let cast = |v: f64| eco_format!("{}", v.round().saturating_as::<i64>());
    attrs.push(attr::width, cast(image.width()));
    attrs.push(attr::height, cast(image.height()));

    let mut css = css::Properties::build(engine.binding_guard(elem.span()));

    // TODO: Exclude in semantic profile.
    if let Some(value) = typst_svg::convert_image_scaling(image.scaling()) {
        css.push("image-rendering", value);
    }

    set_css_width_height(&mut css, elem.width.get(styles), elem.height.get(styles));

    Ok(BlockElem::packed(
        HtmlElem::new(tag::img)
            .with_attrs(attrs)
            .with_css(css.finish())
            .pack()
            .spanned(elem.span()),
    ))
};

const EQUATION_RULE: ShowFn<EquationElem> = |elem, engine, styles| {
    let arenas = Arenas::default();
    let item = resolve_equation(
        elem,
        engine,
        Locator::synthesize(elem.location().unwrap()),
        &arenas,
        styles,
    )?
    .item;

    let block = elem.block.get(styles);
    let body = convert_math_to_nodes(item, engine, styles, block)?;
    let math = HtmlElem::new(tag::mathml::math)
        .with_body(Some(Content::sequence(body)))
        .with_optional_attr(attr::mathml::display, block.then_some("block"))
        .pack()
        .spanned(elem.span());

    Ok(if block { BlockElem::packed(math) } else { math })
};

/// Returns the body of a MathML `HtmlElem`, if the content is one.
#[doc(hidden)]
pub fn html_mathml_body<'a>(
    content: &'a Content,
    styles: StyleChain<'a>,
) -> Option<Option<&'a Content>> {
    let elem = content.to_packed::<HtmlElem>()?;
    tag::mathml::is_mathml(elem.tag).then(|| elem.body.get_ref(styles).as_ref())
}

/// Set the width and height css attributes on a properties builder.
fn set_css_width_height<S: WarningSink>(
    css: &mut css::PropertiesBuilder<S>,
    width: impl Into<Sizing>,
    height: impl Into<Sizing>,
) {
    // TODO: Exclude in semantic profile?
    match width.into() {
        Sizing::Auto | Sizing::Fr(_) => {}
        Sizing::Rel(rel) => css.push("width", rel),
    }

    // TODO: Exclude in semantic profile?
    match height.into() {
        Sizing::Auto | Sizing::Fr(_) => {}
        Sizing::Rel(rel) => css.push("height", rel),
    }
}
