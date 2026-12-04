use comemo::Track;
use ecow::{EcoString, EcoVec, eco_format};
use smallvec::smallvec;
use typst_library::diag::{
    At, ExpectInternal, SourceResult, Trace, Tracepoint, bail, panic_internal, warning,
};
use typst_library::foundations::{
    Content, Context, NativeElement, NativeRuleMap, Packed, Resolve, ShowFn, Smart,
    StyleChain, SymbolElem, Synthesize, Target, Value, dict,
};
use typst_library::introspection::{Counter, Locator, LocatorLink};
use typst_library::layout::{
    Abs, AlignElem, Alignment, Axes, BlockBody, BlockElem, BoxElem, Celled, ChainElem,
    ChainSlot, ColumnsElem, Em, FixedAlignment, Fr, GridCell, GridChild, GridElem,
    GridItem, HAlignment, HElem, HideElem, InlineElem, LayoutElem, Length,
    MarginNoteElem, MoveElem, OuterVAlignment, OverlayElem, PadElem, PageElem, PlaceElem,
    PlacementScope, Ratio, Region, Rel, RepeatElem, RotateElem, ScaleElem, Sides, Size,
    Sizing, SkewElem, Spacing, StackChild, StackElem, TrackSizings, VAlignment, VElem,
};
use typst_library::math::EquationElem;
use typst_library::model::{
    ArtifactElem, ArtifactKind, Attribution, BibliographyElem, ChoiceOptions, CiteElem,
    CiteGroup, CslIndentElem, CslLightElem, Destination, DirectLinkElem, DividerElem,
    EmphElem, EndnoteElem, EndnoteEntry, EndnotesElem, EnumElem, FigureCaption,
    FigureElem, FootnoteElem, FootnoteEntry, FormButton, FormCheckbox, FormChoice,
    FormElem, FormLabel, FormRadioButton, FormRadioGroup, FormSignature, FormTextbox,
    FormWidget, HeadingElem, LinkElem, LinkMarker, ListElem, OutlineElem, OutlineEntry,
    OutlineNode, ParElem, ParbreakElem, PdfMarkerTag, QuoteElem, RefElem, StrongElem,
    TableCell, TableElem, TermsElem, TextboxKind, TitleElem, Works,
    assert_not_inside_form_field,
};
use typst_library::text::{
    DecoLine, Decoration, HighlightElem, ItalicToggle, LinebreakElem, LocalName,
    OverlineElem, RawElem, RawLine, RubyElem, ScriptKind, ShiftSettings, Smallcaps,
    SmallcapsElem, SmartQuoteElem, SmartQuotes, SpaceElem, StrikeElem, SubElem,
    SuperElem, TextElem, TextSize, UnderlineElem, WeightDelta,
};
use typst_library::visualize::{
    CircleElem, Color, CurveElem, EllipseElem, ImageElem, LineElem, PolygonElem,
    RectElem, SquareElem, Stroke,
};
use typst_syntax::{LooselySpanned, Span};
use typst_utils::{Get, Numeric};

/// Register show rules for the [paged target](Target::Paged).
pub fn register(rules: &mut NativeRuleMap) {
    use Target::Paged;

    // Model.
    rules.register(Paged, STRONG_RULE);
    rules.register(Paged, EMPH_RULE);
    rules.register(Paged, LIST_RULE);
    rules.register(Paged, ENUM_RULE);
    rules.register(Paged, TERMS_RULE);
    rules.register(Paged, LINK_MARKER_RULE);
    rules.register(Paged, LINK_RULE);
    rules.register(Paged, DIRECT_LINK_RULE);
    rules.register(Paged, DIVIDER_RULE);
    rules.register(Paged, TITLE_RULE);
    rules.register(Paged, HEADING_RULE);
    rules.register(Paged, FIGURE_RULE);
    rules.register(Paged, FIGURE_CAPTION_RULE);
    rules.register(Paged, QUOTE_RULE);
    rules.register(Paged, FOOTNOTE_RULE);
    rules.register(Paged, FOOTNOTE_ENTRY_RULE);
    rules.register(Paged, ENDNOTE_RULE);
    rules.register(Paged, ENDNOTE_ENTRY_RULE);
    rules.register(Paged, ENDNOTES_RULE);
    rules.register(Paged, OUTLINE_RULE);
    rules.register(Paged, OUTLINE_ENTRY_RULE);
    rules.register(Paged, REF_RULE);
    rules.register(Paged, CITE_GROUP_RULE);
    rules.register(Paged, BIBLIOGRAPHY_RULE);
    rules.register(Paged, CSL_LIGHT_RULE);
    rules.register(Paged, CSL_INDENT_RULE);
    rules.register(Paged, TABLE_RULE);
    rules.register(Paged, TABLE_CELL_RULE);
    rules.register(Paged, FORM_RULE);
    rules.register(Paged, FORM_BUTTON_RULE);
    rules.register(Paged, FORM_CHECKBOX_RULE);
    rules.register(Paged, FORM_RADIO_GROUP_RULE);
    rules.register(Paged, FORM_RADIO_RULE);
    rules.register(Paged, FORM_TEXTBOX_RULE);
    rules.register(Paged, FORM_CHOICE_RULE);
    rules.register(Paged, FORM_SIGNATURE_RULE);
    rules.register(Paged, FORM_LABEL_RULE);
    rules.register(Paged, FORM_WIDGET_RULE);

    // Text.
    rules.register(Paged, SUB_RULE);
    rules.register(Paged, SUPER_RULE);
    rules.register(Paged, UNDERLINE_RULE);
    rules.register(Paged, OVERLINE_RULE);
    rules.register(Paged, STRIKE_RULE);
    rules.register(Paged, HIGHLIGHT_RULE);
    rules.register(Paged, SMALLCAPS_RULE);
    rules.register(Paged, RAW_RULE);
    rules.register(Paged, RAW_LINE_RULE);
    rules.register(Paged, RUBY_RULE);

    // Layout.
    rules.register(Paged, ALIGN_RULE);
    rules.register(Paged, PAD_RULE);
    rules.register(Paged, COLUMNS_RULE);
    rules.register(Paged, CHAIN_RULE);
    rules.register(Paged, CHAIN_SLOT_RULE);
    rules.register(Paged, STACK_RULE);
    rules.register(Paged, OVERLAY_RULE);
    rules.register(Paged, MARGIN_NOTE_RULE);
    rules.register(Paged, GRID_RULE);
    rules.register(Paged, GRID_CELL_RULE);
    rules.register(Paged, MOVE_RULE);
    rules.register(Paged, SCALE_RULE);
    rules.register(Paged, ROTATE_RULE);
    rules.register(Paged, SKEW_RULE);
    rules.register(Paged, REPEAT_RULE);
    rules.register(Paged, HIDE_RULE);
    rules.register(Paged, LAYOUT_RULE);

    // Visualize.
    rules.register(Paged, IMAGE_RULE);
    rules.register(Paged, LINE_RULE);
    rules.register(Paged, RECT_RULE);
    rules.register(Paged, SQUARE_RULE);
    rules.register(Paged, ELLIPSE_RULE);
    rules.register(Paged, CIRCLE_RULE);
    rules.register(Paged, POLYGON_RULE);
    rules.register(Paged, CURVE_RULE);

    // Math.
    rules.register(Paged, EQUATION_RULE);

    // PDF.
    rules.register(Paged, ARTIFACT_RULE);
    rules.register(Paged, PDF_MARKER_TAG_RULE);
}

const STRONG_RULE: ShowFn<StrongElem> = |elem, _, styles| {
    Ok(elem
        .body
        .clone()
        .set(TextElem::delta, WeightDelta(elem.delta.get(styles))))
};

const EMPH_RULE: ShowFn<EmphElem> =
    |elem, _, _| Ok(elem.body.clone().set(TextElem::emph, ItalicToggle(true)));

const LIST_RULE: ShowFn<ListElem> = |elem, _, styles| {
    let tight = elem.tight.get(styles);

    let mut realized = BlockElem::multi_layouter(elem.clone(), crate::lists::layout_list)
        .pack()
        .spanned(elem.span());

    if tight {
        let spacing = elem
            .spacing
            .get(styles)
            .unwrap_or_else(|| styles.get(ParElem::leading));
        let v = VElem::new(spacing.into()).with_weak(true).with_attach(true).pack();
        realized = v + realized;
    }

    Ok(realized)
};

const ENUM_RULE: ShowFn<EnumElem> = |elem, _, styles| {
    let tight = elem.tight.get(styles);

    let mut realized = BlockElem::multi_layouter(elem.clone(), crate::lists::layout_enum)
        .pack()
        .spanned(elem.span());

    if tight {
        let spacing = elem
            .spacing
            .get(styles)
            .unwrap_or_else(|| styles.get(ParElem::leading));
        let v = VElem::new(spacing.into()).with_weak(true).with_attach(true).pack();
        realized = v + realized;
    }

    Ok(realized)
};

const TERMS_RULE: ShowFn<TermsElem> = |elem, _, styles| {
    let span = elem.span();
    let tight = elem.tight.get(styles);

    let separator = elem.separator.get_ref(styles);
    let indent = elem.indent.get(styles);
    let hanging_indent = elem.hanging_indent.get(styles);
    let gutter = elem.spacing.get(styles).unwrap_or_else(|| {
        if tight { styles.get(ParElem::leading) } else { styles.get(ParElem::spacing) }
    });

    let pad = hanging_indent + indent;
    let unpad = (!hanging_indent.is_zero())
        .then(|| HElem::new((-hanging_indent).into()).pack().spanned(span));

    let mut children = vec![];
    for child in &elem.children {
        let mut seq = vec![];
        seq.extend(unpad.clone());
        seq.push(PdfMarkerTag::TermsItemLabel(child.term.clone().strong()));
        seq.push(separator.clone().artifact(ArtifactKind::Other));
        seq.push(child.description.clone());

        // Text in wide term lists shall always turn into paragraphs.
        if !tight {
            seq.push(ParbreakElem::shared().clone());
        }

        let item = Content::sequence(seq).spanned(child.span());
        children.push(StackChild::Block(PdfMarkerTag::TermsItemBody(item)));
    }

    let padding =
        Sides::default().with(styles.resolve(TextElem::dir).start(), pad.into());

    let mut realized = StackElem::new(children)
        .with_spacing(Some(gutter.into()))
        .pack()
        .spanned(span)
        .padded(padding)
        .set(TermsElem::within, true);

    if tight {
        let spacing = elem
            .spacing
            .get(styles)
            .unwrap_or_else(|| styles.get(ParElem::leading));
        let v = VElem::new(spacing.into())
            .with_weak(true)
            .with_attach(true)
            .pack()
            .spanned(span);
        realized = v + realized;
    }

    Ok(realized)
};

const LINK_MARKER_RULE: ShowFn<LinkMarker> = |elem, _, _| Ok(elem.body.clone());

const LINK_RULE: ShowFn<LinkElem> = |elem, engine, styles| {
    let span = elem.span();
    let body = elem.body.clone();
    let dest = elem.dest.resolve_early(engine, span)?;
    let alt = dest.alt_text(engine, styles, span)?;
    // Manually construct link marker that spans the whole link elem, not just
    // the body.
    Ok(LinkMarker::new(body, Some(alt), dest).pack().spanned(span))
};

const DIRECT_LINK_RULE: ShowFn<DirectLinkElem> = |elem, _, _| {
    let dest = Destination::Location(elem.loc);
    Ok(elem.body.clone().linked(dest, elem.alt.clone()))
};

const DIVIDER_RULE: ShowFn<DividerElem> =
    |elem, _, _| Ok(LineElem::new().pack().spanned(elem.span()));

const TITLE_RULE: ShowFn<TitleElem> =
    |elem, _, styles| Ok(BlockElem::packed(elem.resolve_body(styles).at(elem.span())?));

const HEADING_RULE: ShowFn<HeadingElem> = |elem, engine, styles| {
    const SPACING_TO_NUMBERING: Em = Em::new(0.3);

    let span = elem.span();
    let mut realized = elem.body.clone();

    let hanging_indent = elem.hanging_indent.get(styles);
    let mut indent = match hanging_indent {
        Smart::Custom(length) => length.resolve(styles),
        Smart::Auto => Abs::zero(),
    };

    if let Some(numbering) = elem.numbering.get_ref(styles).as_ref() {
        let location = elem.location().unwrap();
        let numbering = Counter::of(HeadingElem::ELEM)
            .display_at(engine, location, styles, numbering, span)?
            .spanned(span);
        let align = styles.resolve(AlignElem::alignment);

        if hanging_indent.is_auto() && align.x == FixedAlignment::Start {
            let pod = Region::new(Axes::splat(Abs::inf()), Axes::splat(false));

            // Add spacing that cancels each other on both sides to disable CJ
            // punctuation adjustment during measurement. In the actual heading
            // the numbering will not be at the boundary (negative spacing
            // before and the body after), so there could be misalignment
            // otherwise. If there is ever a cleaner way to disable punctuation
            // adjustment, that would be preferrable.
            let measurable = HElem::new(Abs::pt(-1.0).into()).pack()
                + numbering.clone()
                + HElem::new(Abs::pt(1.0).into()).pack();

            // We don't have a locator for the numbering here, so we just
            // use the measurement infrastructure for now.
            let link = LocatorLink::measure(location, span);
            let size = (engine.library.routines.layout_frame)(
                engine,
                &measurable,
                Locator::link(&link),
                styles,
                pod,
            )?
            .size();

            indent = size.x + SPACING_TO_NUMBERING.resolve(styles);
        }

        // The spacing is weak to eat up a potential leading space in the body.
        let spacing = HElem::new(SPACING_TO_NUMBERING.into()).with_weak(true).pack();

        realized = numbering + spacing + realized;
    }

    Ok(if indent != Abs::zero() {
        let body = HElem::new((-indent).into()).pack() + realized;
        let inset = Sides::default()
            .with(styles.resolve(TextElem::dir).start(), Some(indent.into()));
        BlockElem::new()
            .with_inset(inset)
            .with_body(Some(BlockBody::Content(body)))
            .pack()
    } else {
        BlockElem::packed(realized)
    })
};

const FIGURE_RULE: ShowFn<FigureElem> = |elem, _, styles| {
    let span = elem.span();
    let mut realized = elem.body.clone();

    // Build the caption, if any.
    if let Some(caption) = elem.caption.get_cloned(styles) {
        let (first, second) = match caption.position.get(styles) {
            OuterVAlignment::Top => (caption.pack(), realized),
            OuterVAlignment::Bottom => (realized, caption.pack()),
        };
        realized = Content::sequence(vec![
            first,
            VElem::new(elem.gap.get(styles).into())
                .with_weak(true)
                .pack()
                .spanned(span),
            second,
        ]);
    }

    // Ensure that the body is considered a paragraph.
    realized += ParbreakElem::shared().clone().spanned(span);

    // Wrap the contents in a block.
    realized = BlockElem::packed(realized).spanned(span);

    if elem.scope.get(styles) == PlacementScope::Page {
        bail!(
            span,
            "page-scoped placement is not available for figures";
            hint: "try placing the figure with `place(scope: \"page\", ..)`";
        );
    }

    // Wrap in a float.
    if let Some(align) = elem.placement.get(styles) {
        realized = PlaceElem::new(realized)
            .with_alignment(align.map(|align| HAlignment::Center + align))
            .with_scope(elem.scope.get(styles))
            .with_float(true)
            .pack()
            .spanned(span);
    } else if elem.scope.get(styles) == PlacementScope::Parent {
        bail!(
            span,
            "parent-scoped placement is only available for floating figures";
            hint: "you can enable floating placement with `figure(placement: auto, ..)`";
        );
    }

    Ok(realized)
};

const FIGURE_CAPTION_RULE: ShowFn<FigureCaption> =
    |elem, engine, styles| Ok(BlockElem::packed(elem.realize(engine, styles)?));

const QUOTE_RULE: ShowFn<QuoteElem> = |elem, _, styles| {
    let span = elem.span();
    let block = elem.block.get(styles);

    let mut realized = elem.body.clone();

    if elem.quotes.get(styles).unwrap_or(!block) {
        // Add zero-width weak spacing to make the quotes "sticky".
        let hole = HElem::hole();
        let sticky = Content::sequence([hole.clone(), realized, hole.clone()]);
        realized = QuoteElem::quoted(sticky, styles);
    }

    let attribution = elem.attribution.get_ref(styles);

    if block {
        realized = BlockElem::packed(realized).spanned(span);

        if let Some(attribution) = attribution.as_ref() {
            // Bring the attribution a bit closer to the quote.
            let gap = Spacing::Rel(Em::new(0.9).into());
            let v = VElem::new(gap).with_weak(true).pack();
            realized += v;
            realized +=
                BlockElem::packed(attribution.realize(span)).aligned(Alignment::END);
        }

        realized = PadElem::new(realized).pack();
    } else if let Some(Attribution::Label(label)) = attribution {
        realized += SpaceElem::shared().clone();
        realized += CiteElem::new(*label).pack().spanned(span);
    }

    Ok(realized)
};

const FOOTNOTE_RULE: ShowFn<FootnoteElem> = |elem, engine, styles| {
    // The footnote number that links to the footnote entry.
    let link = elem.realize(engine, styles)?;
    let sup = SuperElem::new(link).pack().spanned(elem.span());
    Ok(HElem::hole().clone() + PdfMarkerTag::Label(sup))
};

const FOOTNOTE_ENTRY_RULE: ShowFn<FootnoteEntry> = |elem, engine, styles| {
    let number_gap = Em::new(0.05);
    let (sup, body) = elem.realize(engine, styles)?;
    let prefix = PdfMarkerTag::Label(sup);
    Ok(Content::sequence([
        HElem::new(elem.indent.get(styles).into()).pack(),
        prefix,
        HElem::new(number_gap.into()).with_weak(true).pack(),
        body,
    ]))
};

const ENDNOTE_RULE: ShowFn<EndnoteElem> = |elem, engine, styles| {
    let link = elem.realize(engine, styles)?;
    let sup = SuperElem::new(link).pack().spanned(elem.span());
    Ok(HElem::hole().clone() + sup)
};

const ENDNOTE_ENTRY_RULE: ShowFn<EndnoteEntry> = |elem, engine, styles| {
    let number_gap = Em::new(0.05);
    let (sup, body) = elem.realize(engine, styles)?;
    Ok(BlockElem::packed(Content::sequence([
        HElem::new(elem.indent.get(styles).into()).pack(),
        PdfMarkerTag::Label(sup),
        HElem::new(number_gap.into()).with_weak(true).pack(),
        body,
    ])))
};

const ENDNOTES_RULE: ShowFn<EndnotesElem> = |elem, engine, styles| {
    let entries = elem.entries(engine);
    if entries.is_empty() {
        return Ok(Content::empty());
    }
    Ok(Content::sequence(elem.realize_title(styles).into_iter().chain(entries)))
};

const OUTLINE_RULE: ShowFn<OutlineElem> = |elem, engine, styles| {
    fn convert_list(list: Vec<OutlineNode>) -> Content {
        let items = list.into_iter().flat_map(convert_node);
        PdfMarkerTag::Outline(Content::sequence(items))
    }

    fn convert_node(node: OutlineNode) -> impl Iterator<Item = Content> {
        let children = (!node.children.is_empty()).then(|| convert_list(node.children));
        [node.entry.pack()].into_iter().chain(children)
    }

    let title = elem.realize_title(styles);
    let tree = elem.realize_tree(engine, styles)?;
    let body = convert_list(tree);
    Ok(Content::sequence(title.into_iter().chain(Some(body))))
};

const OUTLINE_ENTRY_RULE: ShowFn<OutlineEntry> = |elem, engine, styles| {
    let span = elem.span();
    let context = Context::new(None, Some(styles));
    let context = context.track();

    let prefix = elem.prefix(engine, context, span)?;
    let body = elem.body().at(span)?;
    let page = elem.page(engine, context, span)?;
    let alt = {
        let prefix = prefix.as_ref().map(|p| p.plain_text()).unwrap_or_default();
        let body = body.plain_text();
        let page_str = PageElem::local_name_in(styles);
        let page_nr = page.plain_text();
        let quotes = SmartQuotes::get(
            styles.get_ref(SmartQuoteElem::quotes),
            styles.get(TextElem::lang),
            styles.get(TextElem::region),
            styles.get(SmartQuoteElem::alternative),
        );
        let open = quotes.double_open;
        let close = quotes.double_close;
        eco_format!("{prefix} {open}{body}{close} {page_str} {page_nr}",)
    };
    let inner = elem.build_inner(context, span, body, page)?;
    let block = if elem.element.is::<EquationElem>() {
        // Equation has no body and no levels, so indenting makes no sense.
        let body = prefix.unwrap_or_default() + inner;
        BlockElem::packed(body).spanned(span)
    } else {
        let point = Tracepoint::process::<OutlineEntry>;
        elem.indented(engine, context, span, prefix, inner, Em::new(0.5).into())
            .trace(engine.world, point, span)?
    };

    let loc = elem.element_location().at(span)?;
    Ok(block.linked(Destination::Location(loc), Some(alt)))
};

const REF_RULE: ShowFn<RefElem> = |elem, engine, styles| elem.realize(engine, styles);

const CITE_GROUP_RULE: ShowFn<CiteGroup> = |elem, engine, _| elem.realize(engine);

const BIBLIOGRAPHY_RULE: ShowFn<BibliographyElem> = |elem, engine, styles| {
    const COLUMN_GUTTER: Em = Em::new(0.65);

    let loc = elem.location().unwrap();
    let span = elem.span();

    let mut seq = vec![];
    seq.extend(elem.realize_title(styles));

    let works = Works::generate(engine, elem.span())?;
    let bibliography = works.bibliography(loc, span)?;

    if bibliography.entries.iter().any(|entry| entry.prefix.is_some()) {
        let row_gutter = styles.get(ParElem::spacing);

        let mut cells = vec![];
        for entry in &bibliography.entries {
            let prefix = PdfMarkerTag::ListItemLabel(
                entry.prefix.clone().unwrap_or_default().located(entry.backlink),
            );
            cells.push(GridChild::Item(GridItem::Cell(
                Packed::new(GridCell::new(prefix)).spanned(span),
            )));

            let reference = PdfMarkerTag::BibEntry(entry.body.clone());
            cells.push(GridChild::Item(GridItem::Cell(
                Packed::new(GridCell::new(reference)).spanned(span),
            )));
        }

        let grid = GridElem::new(cells)
            .with_columns(TrackSizings(smallvec![Sizing::Auto; 2]))
            .with_column_gutter(TrackSizings(smallvec![COLUMN_GUTTER.into()]))
            .with_row_gutter(TrackSizings(smallvec![row_gutter.into()]));
        let mut packed = Packed::new(grid).spanned(span);
        packed.synthesize(engine, styles)?;
        // Directly build the block element to avoid the show step for the grid
        // element. This will not generate introspection tags for the element.
        let block = BlockElem::multi_layouter(packed, crate::grid::layout_grid).pack();

        // TODO(accessibility): infer list numbering from style?
        seq.push(PdfMarkerTag::Bibliography(true, block));
    } else {
        let mut body = vec![];
        for entry in &bibliography.entries {
            let realized =
                PdfMarkerTag::BibEntry(entry.body.clone().located(entry.backlink));
            let block = if bibliography.hanging_indent {
                let indent = styles.get(ParElem::hanging_indent);
                let body = HElem::new((-indent).into()).pack() + realized;
                let inset = Sides::default()
                    .with(styles.resolve(TextElem::dir).start(), Some(indent.into()));
                BlockElem::new()
                    .with_inset(inset)
                    .with_body(Some(BlockBody::Content(body)))
                    .pack()
            } else {
                BlockElem::packed(realized)
            };

            body.push(block.spanned(span));
        }
        seq.push(PdfMarkerTag::Bibliography(false, Content::sequence(body)));
    }

    Ok(Content::sequence(seq))
};

const CSL_LIGHT_RULE: ShowFn<CslLightElem> =
    |elem, _, _| Ok(elem.body.clone().set(TextElem::delta, WeightDelta(-100)));

const CSL_INDENT_RULE: ShowFn<CslIndentElem> =
    |elem, _, _| Ok(PadElem::new(elem.body.clone()).pack());

const TABLE_RULE: ShowFn<TableElem> = |elem, _, _| {
    Ok(BlockElem::multi_layouter(elem.clone(), crate::grid::layout_table).pack())
};

const TABLE_CELL_RULE: ShowFn<TableCell> = |elem, _, styles| {
    show_cell(elem.body.clone(), elem.inset.get(styles), elem.align.get(styles))
};

/// 100% width
const FULL_WIDTH: Smart<Rel<Length>> =
    Smart::Custom(Rel::new(Ratio::one(), Length::zero()));
/// 100% height
const FULL_HEIGHT: Sizing = Sizing::Rel(Rel::new(Ratio::one(), Length::zero()));

const FORM_RULE: ShowFn<FormElem> = |elem, _, styles| {
    elem.assert_not_inside_form(styles)?;
    Ok(elem.body.clone())
};

const FORM_BUTTON_RULE: ShowFn<FormButton> = |elem, _, styles| {
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    let width = elem.width.get(styles);
    let height = elem.height.get(styles);

    Ok(BlockElem::single_layouter(elem.clone(), crate::form::layout_button)
        .with_width(width)
        .with_height(height)
        .pack())
};

const FORM_CHECKBOX_RULE: ShowFn<FormCheckbox> = |elem, _, styles| {
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    let width = elem.width.get(styles).or(Smart::Custom(Em::new(0.8).into()));
    let height = elem.height.get(styles);
    let height = if height.is_auto() { Sizing::Rel(Em::new(0.8).into()) } else { height };

    Ok(BlockElem::single_layouter(elem.clone(), crate::form::layout_checkbox)
        .with_width(width)
        .with_height(height)
        .pack())
};

const FORM_RADIO_GROUP_RULE: ShowFn<FormRadioGroup> = |elem, _, styles| {
    FormElem::try_from_styles(elem, &styles)?;

    let legend = elem.title.get_cloned(styles).map(|title| {
        let span = title.span();
        BlockElem::packed(UnderlineElem::new(title).pack().spanned(span)).spanned(span)
    });

    let body = Content::sequence([legend, Some(elem.body.clone())].into_iter().flatten())
        .spanned(elem.span());

    Ok(BlockElem::packed(body))
};

const FORM_RADIO_RULE: ShowFn<FormRadioButton> = |elem, _, styles| {
    assert_not_inside_form_field(elem, styles)?;

    let width = elem.width.get(styles).or(Smart::Custom(Em::new(0.8).into()));
    let height = elem.height.get(styles);
    let height = if height.is_auto() { Sizing::Rel(Em::new(0.8).into()) } else { height };

    Ok(BlockElem::single_layouter(elem.clone(), crate::form::layout_radio_button)
        .with_width(width)
        .with_height(height)
        .pack())
};

const FORM_TEXTBOX_RULE: ShowFn<FormTextbox> = |elem, engine, styles| {
    let span = elem.span();
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    if elem.placeholder.get_ref(styles).is_some() {
        engine.sink.warn(warning!(
            span, "`placeholder` property was ignored during paged export";
            hint: "the property is not supported in this export format";
        ));
    }

    let kind = elem.kind.get(styles);
    let multiline = kind == TextboxKind::MultiLine;
    let max_length = elem.max_length.get(styles);
    if kind == TextboxKind::FixedWidth && max_length.is_none() {
        bail!(span, "`max-length` must be set when `kind` is `\"fixed-width\"`");
    }
    elem.validate_value_length(styles)?;

    let default_width =
        if multiline { FULL_WIDTH } else { Smart::Custom(Em::new(18.0).into()) };
    let default_height =
        if multiline { Sizing::Rel(Em::new(5.0).into()) } else { Sizing::Auto };
    let width = elem.width.get(styles).or(default_width);
    let height = elem.height.get(styles).or(default_height);

    let body = BlockElem::single_layouter(elem.clone(), crate::form::layout_textbox)
        .with_width(FULL_WIDTH)
        // expand if height is not auto
        .with_height(if height.is_auto() { height } else { FULL_HEIGHT })
        .pack()
        .spanned(span);

    Ok(RectElem::new()
        .with_width(width)
        .with_height(height)
        .with_body(Some(body))
        .pack())
};

const FORM_CHOICE_RULE: ShowFn<FormChoice> = |elem, _, styles| {
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    let width = elem.width.get(styles).or(Smart::Custom(Em::new(10.0).into()));
    let height = elem.height.get(styles);

    let body = BlockElem::single_layouter(elem.clone(), crate::form::layout_choice)
        .with_width(FULL_WIDTH)
        // expand if height is not auto
        .with_height(if height.is_auto() { height } else { FULL_HEIGHT })
        .pack()
        .spanned(elem.span());

    Ok(RectElem::new()
        .with_width(width)
        .with_height(height)
        .with_body(Some(body))
        .pack())
};

const FORM_SIGNATURE_RULE: ShowFn<FormSignature> = |elem, _, styles| {
    FormElem::try_from_styles(elem, &styles)?;
    assert_not_inside_form_field(elem, styles)?;

    let width = elem.width.get(styles);
    let height = elem.height.get(styles);

    let body = BlockElem::single_layouter(elem.clone(), crate::form::layout_signature)
        .with_width(FULL_WIDTH)
        .with_height(FULL_HEIGHT)
        .pack()
        .spanned(elem.span());

    Ok(RectElem::new()
        .with_width(Smart::Custom(width))
        .with_height(height.into())
        .with_body(Some(body))
        .pack())
};

const FORM_LABEL_RULE: ShowFn<FormLabel> = |elem, engine, _| {
    // Check that label exists and points to form field
    elem.resolve_early(engine, elem.span())?;

    Ok(elem.body.clone())
};

const FORM_WIDGET_RULE: ShowFn<FormWidget> = |elem, _, styles| {
    let span = elem.span();
    let field = styles
        .get_ref(FormWidget::parent)
        .as_ref()
        .expect_internal("form widget must have a parent")
        .at(span)?;

    let content = if let Some(button) = field.to_packed::<FormButton>() {
        button_widget_rule(
            button.width.get(styles),
            button.height.get(styles),
            button.body.clone(),
        )
    } else if field.is::<FormCheckbox>() {
        checkbox_widget_rule(elem.checked.get(styles).unwrap_or_default(), span)
    } else if field.is::<FormRadioButton>() {
        radio_widget_rule(elem.checked.get(styles).unwrap_or_default(), span)
    } else if let Some(textbox) = field.to_packed::<FormTextbox>() {
        let value = textbox.value.get_cloned(styles).unwrap_or_default();
        let kind = textbox.kind.get(styles);
        let expand_height =
            kind == TextboxKind::MultiLine || !textbox.height.get(styles).is_auto();
        textbox_widget_rule(
            value,
            textbox
                .max_length
                .get(styles)
                .filter(|_| kind == TextboxKind::FixedWidth),
            expand_height,
            styles.get(FormWidget::font_cap_height),
            [],
            span,
        )
    } else if let Some(choice_field) = field.to_packed::<FormChoice>() {
        let options = choice_field.options.get_ref(styles);
        let value = choice_field.value_indices.clone().unwrap_or_default();
        let multiple = choice_field.multiple.get(styles);
        if multiple {
            listbox_widget_rule(value, options, choice_field.disabled.get(styles), span)
        } else {
            let value = value
                .first()
                .and_then(|&index| {
                    options.0.get(index).map(|opt| opt.display_or_mapping_name())
                })
                .unwrap_or_default();

            // dropdown's appearance is very similar to a textbox
            textbox_widget_rule(
                value,
                None,
                !choice_field.height.get(styles).is_auto(),
                styles.get(FormWidget::font_cap_height),
                [
                    HElem::new(Spacing::Fr(Fr::one())).pack().spanned(span),
                    SymbolElem::packed("▾").spanned(span),
                ],
                span,
            )
        }
    } else if field.is::<FormSignature>() {
        Content::empty()
    } else {
        panic_internal("unknown field type").at(span)?
    };

    Ok(content)
};

fn button_widget_rule(
    width: Smart<Rel<Length>>,
    height: Sizing,
    body: Content,
) -> Content {
    // Expand if button has explicit width/height
    let width = width.map(|_| Rel::one());
    let height = if height.is_auto() { height } else { FULL_HEIGHT };
    RectElem::new()
        .with_width(width)
        .with_height(height)
        .with_body(Some(body))
        .pack()
}

fn checkbox_widget_rule(checked: bool, span: Span) -> Content {
    // Always include symbol to set baseline of off frame
    let body = SymbolElem::packed("✓")
        .aligned(HAlignment::Center + VAlignment::Horizon)
        .set(HideElem::hidden, !checked)
        .set(TextElem::size, TextSize(Em::new(0.8).into()))
        .spanned(span);
    RectElem::new()
        .with_width(FULL_WIDTH)
        .with_height(FULL_HEIGHT)
        .with_inset(Sides::splat(Some(Rel::zero())))
        .with_body(Some(body))
        .pack()
}

fn radio_widget_rule(checked: bool, span: Span) -> Content {
    let inner_circle = if checked {
        CircleElem::new()
            .with_width(FULL_WIDTH)
            .with_height(FULL_HEIGHT)
            .with_outset(Sides::splat(Some(Rel::zero())))
            .with_fill(Some(Color::BLACK.into()))
            .pack()
    } else {
        // Include empty text to set baseline of frame
        TextElem::packed("")
    }
    .aligned(HAlignment::Center + VAlignment::Horizon)
    .spanned(span);
    CircleElem::new()
        .with_width(FULL_WIDTH)
        .with_height(FULL_HEIGHT)
        .with_inset(Sides::splat(Some(Abs::pt(1.0).into())))
        .with_body(Some(inner_circle))
        .pack()
}

fn textbox_widget_rule(
    value: EcoString,
    fixed_width: Option<u32>,
    expand_height: bool,
    font_cap_height: Option<Em>,
    trailing_content: impl IntoIterator<Item = Content>,
    span: Span,
) -> Content {
    let value_text = if let Some(max_length) = fixed_width {
        GridElem::new(
            value
                .chars()
                .map(|c| GridChild::try_from(TextElem::packed(c).spanned(span)).unwrap())
                // ensure there is always at least one grid element, so that auto height works
                .chain(value.is_empty().then(|| {
                    GridChild::try_from(TextElem::packed("").spanned(span)).unwrap()
                }))
                .collect(),
        )
        .with_columns(TrackSizings(smallvec![Fr::one().into(); max_length as usize]))
        .with_align(LooselySpanned::detached(Celled::Value(Smart::Custom(
            HAlignment::Center + VAlignment::Horizon,
        ))))
        .pack()
        .spanned(span)
    } else {
        TextElem::packed(value).spanned(span)
    };
    let standard_font_height = font_cap_height
        .filter(|_| !expand_height && fixed_width.is_none())
        .map(|height| {
            Content::sequence([
                BoxElem::new()
                    .with_height(Smart::Custom(height.into()))
                    .pack()
                    .spanned(span),
                // The word joiner ensures the box stays in the same line as the value
                TextElem::packed("\u{2060}").spanned(span),
            ])
            .spanned(span)
            .set(HideElem::hidden, true)
        });
    let body = Content::sequence(
        [standard_font_height, Some(value_text)]
            .into_iter()
            .flatten()
            .chain(trailing_content),
    )
    .spanned(span);

    let inset_x =
        Some(if fixed_width.is_some() { Rel::zero() } else { Em::new(0.35).into() });
    let inset_y = Some(Em::new(0.5).into());
    let inset = Sides::new(inset_x, inset_y, inset_x, inset_y);
    BlockElem::new()
        .with_breakable(false)
        .with_width(FULL_WIDTH)
        .with_height(if expand_height { FULL_HEIGHT } else { Sizing::Auto })
        .with_inset(inset)
        .with_body(Some(BlockBody::Content(body)))
        .pack()
}

fn listbox_widget_rule(
    value: EcoVec<usize>,
    options: &ChoiceOptions,
    disabled: bool,
    span: Span,
) -> Content {
    let inset_x = Some(Em::new(0.35).into());
    let inset_y = Some(Em::new(0.5).into());
    let inset = Sides::new(inset_x, inset_y, inset_x, inset_y);
    let children = options.0.iter().enumerate().map(|(i, option)| {
        let name = option.display_or_mapping_name();
        let selected = value.contains(&i);
        let fill = selected.then_some(FormChoice::listbox_selected_paint(disabled));

        let mut text = TextElem::packed(name).spanned(span);
        if selected && !disabled {
            text = text.set(TextElem::fill, Color::WHITE.into());
        }

        BlockElem::new()
            .with_width(FULL_WIDTH)
            .with_breakable(false)
            .with_inset(inset)
            .with_fill(fill)
            .with_body(Some(BlockBody::Content(text)))
            .pack()
            .spanned(span)
    });

    StackElem::new(children.map(StackChild::Block).collect()).pack()
}

const SUB_RULE: ShowFn<SubElem> = |elem, _, styles| {
    show_script(
        styles,
        elem.body.clone(),
        elem.typographic.get(styles),
        elem.baseline.get(styles),
        elem.size.get(styles),
        ScriptKind::Sub,
    )
};

const SUPER_RULE: ShowFn<SuperElem> = |elem, _, styles| {
    show_script(
        styles,
        elem.body.clone(),
        elem.typographic.get(styles),
        elem.baseline.get(styles),
        elem.size.get(styles),
        ScriptKind::Super,
    )
};

fn show_script(
    styles: StyleChain,
    body: Content,
    typographic: bool,
    baseline: Smart<Length>,
    size: Smart<TextSize>,
    kind: ScriptKind,
) -> SourceResult<Content> {
    let font_size = styles.resolve(TextElem::size);
    Ok(body.set(
        TextElem::shift_settings,
        Some(ShiftSettings {
            typographic,
            shift: baseline.map(|l| -Em::from_length(l, font_size)),
            size: size.map(|t| Em::from_length(t.0, font_size)),
            kind,
        }),
    ))
}

const UNDERLINE_RULE: ShowFn<UnderlineElem> = |elem, _, styles| {
    Ok(elem.body.clone().set(
        TextElem::deco,
        smallvec![Decoration {
            line: DecoLine::Underline {
                stroke: elem.stroke.resolve(styles).unwrap_or_default(),
                offset: elem.offset.resolve(styles),
                evade: elem.evade.get(styles),
                background: elem.background.get(styles),
            },
            extent: elem.extent.resolve(styles),
        }],
    ))
};

const OVERLINE_RULE: ShowFn<OverlineElem> = |elem, _, styles| {
    Ok(elem.body.clone().set(
        TextElem::deco,
        smallvec![Decoration {
            line: DecoLine::Overline {
                stroke: elem.stroke.resolve(styles).unwrap_or_default(),
                offset: elem.offset.resolve(styles),
                evade: elem.evade.get(styles),
                background: elem.background.get(styles),
            },
            extent: elem.extent.resolve(styles),
        }],
    ))
};

const STRIKE_RULE: ShowFn<StrikeElem> = |elem, _, styles| {
    Ok(elem.body.clone().set(
        TextElem::deco,
        smallvec![Decoration {
            // Note that we do not support evade option for strikethrough.
            line: DecoLine::Strikethrough {
                stroke: elem.stroke.resolve(styles).unwrap_or_default(),
                offset: elem.offset.resolve(styles),
                background: elem.background.get(styles),
            },
            extent: elem.extent.resolve(styles),
        }],
    ))
};

const HIGHLIGHT_RULE: ShowFn<HighlightElem> = |elem, _, styles| {
    Ok(elem.body.clone().set(
        TextElem::deco,
        smallvec![Decoration {
            line: DecoLine::Highlight {
                fill: elem.fill.get_cloned(styles),
                stroke: elem
                    .stroke
                    .resolve(styles)
                    .unwrap_or_default()
                    .map(|stroke| stroke.map(Stroke::unwrap_or_default)),
                top_edge: elem.top_edge.get(styles),
                bottom_edge: elem.bottom_edge.get(styles),
                radius: elem.radius.resolve(styles).unwrap_or_default(),
            },
            extent: elem.extent.resolve(styles),
        }],
    ))
};

const SMALLCAPS_RULE: ShowFn<SmallcapsElem> = |elem, _, styles| {
    let sc = if elem.all.get(styles) { Smallcaps::All } else { Smallcaps::Minuscules };
    Ok(elem.body.clone().set(TextElem::smallcaps, Some(sc)))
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

    let mut realized = Content::sequence(seq);

    if elem.block.get(styles) {
        // Align the text before inserting it into the block.
        realized = realized.aligned(elem.align.get(styles).into());
        realized = BlockElem::packed(realized).spanned(elem.span());
    }

    Ok(realized)
};

const RAW_LINE_RULE: ShowFn<RawLine> = |elem, _, _| Ok(elem.body.clone());

const RUBY_RULE: ShowFn<RubyElem> = |elem, _, _| {
    Ok(InlineElem::layouter(elem.clone(), crate::inline::layout_ruby).pack())
};

const ALIGN_RULE: ShowFn<AlignElem> =
    |elem, _, styles| Ok(elem.body.clone().aligned(elem.alignment.get(styles)));

const PAD_RULE: ShowFn<PadElem> = |elem, _, _| {
    Ok(BlockElem::multi_layouter(elem.clone(), crate::pad::layout_pad).pack())
};

const COLUMNS_RULE: ShowFn<ColumnsElem> = |elem, _, _| {
    Ok(BlockElem::multi_layouter(elem.clone(), crate::flow::layout_columns).pack())
};

const CHAIN_RULE: ShowFn<ChainElem> =
    |elem, engine, _| Ok(crate::chain::show_chain(elem, engine));

const CHAIN_SLOT_RULE: ShowFn<ChainSlot> = |elem, _, _| {
    let size = elem
        .size
        .expect_internal("chain slot size must be synthesized")
        .at(elem.span())?;
    Ok(BlockElem::single_layouter(elem.clone(), crate::chain::layout_chain_slot)
        .with_width(Smart::Custom(size.x.into()))
        .with_height(Sizing::Rel(size.y.into()))
        .pack())
};

const STACK_RULE: ShowFn<StackElem> = |elem, _, _| {
    Ok(BlockElem::multi_layouter(elem.clone(), crate::stack::layout_stack).pack())
};

const OVERLAY_RULE: ShowFn<OverlayElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::overlay::layout_overlay).pack())
};

/// Page layout finds the note through its tags and lays it out in the margin.
/// In the text, the note leaves a word joiner. It keeps the tags inside of the
/// paragraph when the note ends it and attaches the note to the preceding
/// word.
const MARGIN_NOTE_RULE: ShowFn<MarginNoteElem> =
    |_, _, _| Ok(TextElem::packed('\u{2060}'));

const GRID_RULE: ShowFn<GridElem> = |elem, _, _| {
    Ok(BlockElem::multi_layouter(elem.clone(), crate::grid::layout_grid).pack())
};

const GRID_CELL_RULE: ShowFn<GridCell> = |elem, _, styles| {
    show_cell(elem.body.clone(), elem.inset.get(styles), elem.align.get(styles))
};

/// Function with common code to display a grid cell or table cell.
fn show_cell(
    mut body: Content,
    inset: Smart<Sides<Option<Rel<Length>>>>,
    align: Smart<Alignment>,
) -> SourceResult<Content> {
    let inset = inset.unwrap_or_default().map(Option::unwrap_or_default);

    if inset != Sides::default() {
        // Only pad if some inset is not 0pt.
        // Avoids a bug where using .padded() in any way inside Show causes
        // alignment in align(...) to break.
        body = body.padded(inset);
    }

    if let Smart::Custom(alignment) = align {
        body = body.aligned(alignment);
    }

    Ok(body)
}

const MOVE_RULE: ShowFn<MoveElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::transforms::layout_move).pack())
};

const SCALE_RULE: ShowFn<ScaleElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::transforms::layout_scale).pack())
};

const ROTATE_RULE: ShowFn<RotateElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::transforms::layout_rotate).pack())
};

const SKEW_RULE: ShowFn<SkewElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::transforms::layout_skew).pack())
};

const REPEAT_RULE: ShowFn<RepeatElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::repeat::layout_repeat).pack())
};

const HIDE_RULE: ShowFn<HideElem> =
    |elem, _, _| Ok(elem.body.clone().set(HideElem::hidden, true));

const LAYOUT_RULE: ShowFn<LayoutElem> = |elem, _, _| {
    Ok(BlockElem::multi_layouter(
        elem.clone(),
        |elem, engine, locator, styles, regions| {
            // Gets the current region's base size, which will be the size of the
            // outer container, or of the page if there is no such container.
            let Size { x, y } = regions.base();
            let loc = elem.location().unwrap();
            let context = Context::new(Some(loc), Some(styles));
            let size = dict! { "width" => x, "height" => y };
            let result = elem
                .func
                .call::<Value>(engine, context.track(), [size], elem.span())?
                .display();
            crate::flow::layout_fragment(engine, &result, locator, styles, regions)
        },
    )
    .pack())
};

const IMAGE_RULE: ShowFn<ImageElem> = |elem, _, styles| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::image::layout_image)
        .with_width(elem.width.get(styles))
        .with_height(elem.height.get(styles))
        .pack())
};

const LINE_RULE: ShowFn<LineElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::shapes::layout_line).pack())
};

const RECT_RULE: ShowFn<RectElem> = |elem, _, styles| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::shapes::layout_rect)
        .with_width(elem.width.get(styles))
        .with_height(elem.height.get(styles))
        .pack())
};

const SQUARE_RULE: ShowFn<SquareElem> = |elem, _, styles| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::shapes::layout_square)
        .with_width(elem.width.get(styles))
        .with_height(elem.height.get(styles))
        .pack())
};

const ELLIPSE_RULE: ShowFn<EllipseElem> = |elem, _, styles| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::shapes::layout_ellipse)
        .with_width(elem.width.get(styles))
        .with_height(elem.height.get(styles))
        .pack())
};

const CIRCLE_RULE: ShowFn<CircleElem> = |elem, _, styles| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::shapes::layout_circle)
        .with_width(elem.width.get(styles))
        .with_height(elem.height.get(styles))
        .pack())
};

const POLYGON_RULE: ShowFn<PolygonElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::shapes::layout_polygon).pack())
};

const CURVE_RULE: ShowFn<CurveElem> = |elem, _, _| {
    Ok(BlockElem::single_layouter(elem.clone(), crate::shapes::layout_curve).pack())
};

const EQUATION_RULE: ShowFn<EquationElem> = |elem, _, styles| {
    if elem.block.get(styles) {
        Ok(BlockElem::multi_layouter(elem.clone(), crate::math::layout_equation_block)
            .pack())
    } else {
        Ok(InlineElem::layouter(elem.clone(), crate::math::layout_equation_inline).pack())
    }
};

const ARTIFACT_RULE: ShowFn<ArtifactElem> = |elem, _, _| Ok(elem.body.clone());

const PDF_MARKER_TAG_RULE: ShowFn<PdfMarkerTag> = |elem, _, _| Ok(elem.body.clone());
