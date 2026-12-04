//! HTML show rules for layout and shape elements.
//!
//! HTML has no fixed-size regions, so these rules map Typst's layout model to
//! CSS where CSS has an equivalent (flexbox, grid, multi-column, transforms,
//! borders) and lay elements out as inline SVG where it has none (shapes
//! without content, lines, polygons, curves).

use typst_library::diag::WarningSink;
use typst_library::foundations::{
    Content, NativeElement, NativeRuleMap, Packed, ShowFn, Smart, Target,
};
use typst_library::layout::grid::resolve::Entry;
use typst_library::layout::{
    Abs, AlignElem, Alignment, Angle, Axes, BlockElem, ColumnsElem, Corners, Dir,
    GridCell, GridElem, HAlignment, HideElem, Length, MoveElem, PadElem, PlaceElem, Rel,
    RotateElem, ScaleAmount, ScaleElem, Sides, Sizing, SkewElem, Spacing, StackChild,
    StackElem, VAlignment,
};
use typst_library::visualize::{
    CircleElem, Color, CurveElem, EllipseElem, LineElem, Paint, PolygonElem, RectElem,
    SquareElem, Stroke,
};
use typst_syntax::Span;

use crate::css::{self, CssWriter, PropertiesBuilder, ToCss};
use crate::{FrameElem, HtmlElem, tag};

/// Registers the layout and shape rules for the HTML target.
pub fn register(rules: &mut NativeRuleMap) {
    use Target::Html;

    rules.register(Html, ALIGN_RULE);
    rules.register(Html, PAD_RULE);
    rules.register(Html, STACK_RULE);
    rules.register(Html, GRID_RULE);
    rules.register(Html, GRID_CELL_RULE);
    rules.register(Html, COLUMNS_RULE);
    rules.register(Html, PLACE_RULE);
    rules.register(Html, MOVE_RULE);
    rules.register(Html, ROTATE_RULE);
    rules.register(Html, SCALE_RULE);
    rules.register(Html, SKEW_RULE);
    rules.register(Html, HIDE_RULE);

    rules.register(Html, RECT_RULE);
    rules.register(Html, SQUARE_RULE);
    rules.register(Html, ELLIPSE_RULE);
    rules.register(Html, CIRCLE_RULE);
    rules.register(Html, LINE_RULE);
    rules.register::<PolygonElem>(Html, |elem, _, _| Ok(svg(elem)));
    rules.register::<CurveElem>(Html, |elem, _, _| Ok(svg(elem)));
}

const ALIGN_RULE: ShowFn<AlignElem> = |elem, engine, styles| {
    let alignment = elem.alignment.get(styles);
    let body = elem.body.clone().aligned(alignment);
    // Vertical alignment has no meaning without a fixed-height container and
    // start alignment is what HTML does anyway.
    let Some(x) = alignment.x().filter(|&x| x != HAlignment::Start) else {
        return Ok(body);
    };
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    push_horizontal_alignment(&mut css, x);
    Ok(div(body, css, elem.span()))
};

const PAD_RULE: ShowFn<PadElem> = |elem, engine, styles| {
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    push_sides(
        &mut css,
        PADDING,
        Sides::new(
            elem.left.get(styles),
            elem.top.get(styles),
            elem.right.get(styles),
            elem.bottom.get(styles),
        )
        .map(Some),
    );
    Ok(div(elem.body.clone(), css, elem.span()))
};

const STACK_RULE: ShowFn<StackElem> = |elem, engine, styles| {
    let span = elem.span();
    let spacing = elem.spacing.get(styles);
    let explicit = elem
        .children
        .iter()
        .any(|child| matches!(child, StackChild::Spacing(_)));

    let mut children = Vec::with_capacity(elem.children.len());
    let mut prev_block = false;
    for child in &elem.children {
        match child {
            StackChild::Spacing(amount) => {
                children.push(stack_spacer(engine, *amount, span));
                prev_block = false;
            }
            StackChild::Block(body) => {
                if explicit
                    && prev_block
                    && let Some(amount) = spacing
                {
                    children.push(stack_spacer(engine, amount, span));
                }
                children.push(BlockElem::packed(body.clone()));
                prev_block = true;
            }
        }
    }

    let mut css = css::Properties::build(engine.binding_guard(span));
    css.push("display", "flex");
    css.push(
        "flex-direction",
        match elem.dir.get(styles) {
            Dir::LTR => "row",
            Dir::RTL => "row-reverse",
            Dir::TTB => "column",
            Dir::BTT => "column-reverse",
        },
    );
    // CSS `gap` also applies next to explicit spacing, which Typst's
    // `spacing` does not. With explicit spacing, the gaps are spelled out.
    if !explicit && let Some(Spacing::Rel(rel)) = spacing {
        css.push("gap", rel);
    }

    Ok(div(Content::sequence(children), css, span))
};

/// Creates an empty flex item that stands in for stack spacing.
fn stack_spacer(
    engine: &mut typst_library::engine::Engine,
    amount: Spacing,
    span: Span,
) -> Content {
    let mut css = css::Properties::build(engine.binding_guard(span));
    match amount {
        Spacing::Rel(rel) => {
            css.push("flex", "none");
            css.push("flex-basis", rel);
        }
        Spacing::Fr(fr) => css.push("flex-grow", Number(fr.get())),
    }
    HtmlElem::new(tag::div).with_css(css.finish()).pack().spanned(span)
}

const GRID_RULE: ShowFn<GridElem> = |elem, engine, styles| {
    let span = elem.span();
    let grid = elem.grid.as_ref().unwrap();

    // The resolved tracks interleave gutter tracks if there is a gutter.
    let step = if grid.has_gutter { 2 } else { 1 };
    let tracks =
        |sizings: &[Sizing]| Tracks(sizings.iter().step_by(step).copied().collect());
    let gutter = |sizings: &[Sizing]| match sizings.get(1) {
        Some(Sizing::Rel(rel)) if grid.has_gutter && !rel.is_zero() => Some(*rel),
        _ => None,
    };

    let columns = grid.non_gutter_column_count();
    let cells = grid.entries.iter().enumerate().filter_map(|(i, entry)| {
        let Entry::Cell(cell) = entry else { return None };
        let (x, y) = (i % columns, i / columns);
        let mut css = css::Properties::build(engine.binding_guard(span));
        css.push("grid-column", Placement(x, cell.colspan.get()));
        css.push("grid-row", Placement(y, cell.rowspan.get()));
        if let Some(fill) = &cell.fill {
            css.push("background", fill);
        }
        if let Some(body) = cell.body.to_packed::<GridCell>() {
            if let Smart::Custom(inset) = body.inset.get(styles) {
                push_sides(&mut css, PADDING, inset);
            }
            if let Smart::Custom(align) = body.align.get(styles) {
                if let Some(x) = align.x() {
                    css.push("text-align", horizontal(x).0);
                }
                if let Some(y) = align.y() {
                    css.push("align-content", vertical(y));
                }
            }
        }
        Some(
            HtmlElem::new(tag::div)
                .with_body(Some(cell.body.clone()))
                .with_css(css.finish())
                .pack()
                .spanned(cell.body.span()),
        )
    });

    let cells: Vec<_> = cells.collect();

    let mut css = css::Properties::build(engine.binding_guard(span));
    css.push("display", "grid");
    css.push("grid-template-columns", tracks(&grid.cols));
    if grid.rows.iter().step_by(step).any(|row| *row != Sizing::Auto) {
        css.push("grid-template-rows", tracks(&grid.rows));
    }
    // Typst does not stretch auto tracks to the available width.
    css.push("justify-content", "start");
    if let Some(gap) = gutter(&grid.cols) {
        css.push("column-gap", gap);
    }
    if let Some(gap) = gutter(&grid.rows) {
        css.push("row-gap", gap);
    }

    Ok(div(Content::sequence(cells), css, span))
};

const GRID_CELL_RULE: ShowFn<GridCell> = |elem, _, _| Ok(elem.body.clone());

const COLUMNS_RULE: ShowFn<ColumnsElem> = |elem, engine, styles| {
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    css.push("column-count", Number(elem.count.get(styles).get() as f64));
    css.push("column-gap", elem.gutter.get(styles));
    Ok(div(elem.body.clone(), css, elem.span()))
};

const PLACE_RULE: ShowFn<PlaceElem> = |elem, engine, styles| {
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    let x = elem.alignment.get(styles).custom().and_then(Alignment::x);
    if elem.float.get(styles) {
        match x {
            Some(HAlignment::Left) => css.push("float", "left"),
            Some(HAlignment::Start) => css.push("float", "inline-start"),
            Some(HAlignment::Right) => css.push("float", "right"),
            Some(HAlignment::End) => css.push("float", "inline-end"),
            Some(HAlignment::Center) | None => {}
        }
    } else if let Some(x) = x {
        // Without absolute positioning, placed content stays in the flow at
        // the place where it was written.
        push_horizontal_alignment(&mut css, x);
    }
    push_offset(&mut css, elem.dx.get(styles), elem.dy.get(styles));
    Ok(div(elem.body.clone(), css, elem.span()))
};

const MOVE_RULE: ShowFn<MoveElem> = |elem, engine, styles| {
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    push_offset(&mut css, elem.dx.get(styles), elem.dy.get(styles));
    Ok(div(elem.body.clone(), css, elem.span()))
};

const ROTATE_RULE: ShowFn<RotateElem> = |elem, engine, styles| {
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    css.push("transform", Call("rotate", &[&elem.angle.get(styles)]));
    push_origin(&mut css, elem.origin.get(styles));
    Ok(div(elem.body.clone(), css, elem.span()))
};

const SCALE_RULE: ShowFn<ScaleElem> = |elem, engine, styles| {
    let span = elem.span();
    let mut sink = engine.binding_guard(span);
    let mut factor = |amount: Smart<ScaleAmount>| match amount {
        Smart::Custom(ScaleAmount::Ratio(ratio)) => Some(ratio.get()),
        Smart::Auto => None,
        Smart::Custom(ScaleAmount::Length(_)) => {
            sink.emit("scaling to a length was ignored during HTML export".into());
            None
        }
    };
    let (x, y) = (factor(elem.x.get(styles)), factor(elem.y.get(styles)));
    let mut css = css::Properties::build(engine.binding_guard(span));
    let (x, y) = (x.or(y).unwrap_or(1.0), y.or(x).unwrap_or(1.0));
    if x != 1.0 || y != 1.0 {
        css.push("transform", Call("scale", &[&Number(x), &Number(y)]));
        push_origin(&mut css, elem.origin.get(styles));
    }
    Ok(div(elem.body.clone(), css, span))
};

const SKEW_RULE: ShowFn<SkewElem> = |elem, engine, styles| {
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    css.push("transform", Call("skew", &[&elem.ax.get(styles), &elem.ay.get(styles)]));
    push_origin(&mut css, elem.origin.get(styles));
    Ok(div(elem.body.clone(), css, elem.span()))
};

const HIDE_RULE: ShowFn<HideElem> = |elem, _, _| {
    Ok(HtmlElem::new(tag::span)
        .with_body(Some(elem.body.clone()))
        .with_css(css::Properties::new().with("visibility", "hidden"))
        .pack()
        .spanned(elem.span()))
};

const RECT_RULE: ShowFn<RectElem> = |elem, engine, styles| {
    let Some(body) = elem.body.get_cloned(styles) else { return Ok(svg(elem)) };
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    push_box(
        &mut css,
        Shape {
            width: elem.width.get(styles),
            height: elem.height.get(styles),
            fill: elem.fill.get_cloned(styles),
            stroke: elem.stroke.get_cloned(styles),
            inset: elem.inset.get(styles),
        },
    );
    push_radius(&mut css, elem.radius.get(styles));
    Ok(div(body, css, elem.span()))
};

const SQUARE_RULE: ShowFn<SquareElem> = |elem, engine, styles| {
    let Some(body) = elem.body.get_cloned(styles) else { return Ok(svg(elem)) };
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    push_box(
        &mut css,
        Shape {
            width: elem.width.get(styles),
            height: elem.height.get(styles),
            fill: elem.fill.get_cloned(styles),
            stroke: elem.stroke.get_cloned(styles),
            inset: elem.inset.get(styles),
        },
    );
    push_radius(&mut css, elem.radius.get(styles));
    css.push("aspect-ratio", "1");
    Ok(div(body, css, elem.span()))
};

const ELLIPSE_RULE: ShowFn<EllipseElem> = |elem, engine, styles| {
    let Some(body) = elem.body.get_cloned(styles) else { return Ok(svg(elem)) };
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    push_box(
        &mut css,
        Shape {
            width: elem.width.get(styles),
            height: elem.height.get(styles),
            fill: elem.fill.get_cloned(styles),
            stroke: elem
                .stroke
                .get_cloned(styles)
                .map(|stroke| Sides::splat(Some(stroke))),
            inset: elem.inset.get(styles),
        },
    );
    css.push("border-radius", "50%");
    Ok(div(body, css, elem.span()))
};

const CIRCLE_RULE: ShowFn<CircleElem> = |elem, engine, styles| {
    let Some(body) = elem.body.get_cloned(styles) else { return Ok(svg(elem)) };
    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    push_box(
        &mut css,
        Shape {
            width: elem.width.get(styles),
            height: elem.height.get(styles),
            fill: elem.fill.get_cloned(styles),
            stroke: elem
                .stroke
                .get_cloned(styles)
                .map(|stroke| Sides::splat(Some(stroke))),
            inset: elem.inset.get(styles),
        },
    );
    css.push("border-radius", "50%");
    css.push("aspect-ratio", "1");
    Ok(div(body, css, elem.span()))
};

/// A horizontal line whose length depends on the available width becomes a
/// thematic break styled like the line. Other lines are drawn as SVG.
const LINE_RULE: ShowFn<LineElem> = |elem, engine, styles| {
    let length = elem.length.get(styles);
    if elem.end.get(styles).is_some()
        || elem.angle.get(styles) != Angle::zero()
        || elem.start.get(styles) != Axes::splat(Rel::zero())
        || length.rel.is_zero()
    {
        return Ok(svg(elem));
    }

    let mut css = css::Properties::build(engine.binding_guard(elem.span()));
    css.push("width", length);
    css.push("margin-inline", "0");
    css.push("border", "none");
    css.push("border-top", Border(elem.stroke.get_cloned(styles)));
    Ok(BlockElem::packed(
        HtmlElem::new(tag::hr)
            .with_css(css.finish())
            .pack()
            .spanned(elem.span()),
    ))
};

/// Lays an element out as an inline SVG.
fn svg<T: NativeElement>(elem: &Packed<T>) -> Content {
    let span = elem.span();
    FrameElem::new(elem.clone().pack().spanned(span)).pack().spanned(span)
}

/// Sets the origin of a transform. Like in paged export, the origin refers to
/// the transformed content, so the box shrinks to the content's width.
fn push_origin<S: WarningSink>(css: &mut PropertiesBuilder<S>, origin: Alignment) {
    css.push("width", "fit-content");
    css.push("transform-origin", Origin(origin));
}

/// Wraps content in a block-level `<div>` with the given styles.
fn div<S: WarningSink>(body: Content, css: PropertiesBuilder<S>, span: Span) -> Content {
    BlockElem::packed(
        HtmlElem::new(tag::div)
            .with_body(Some(body))
            .with_css(css.finish())
            .pack()
            .spanned(span),
    )
}

/// The resolved properties of a shape with content.
struct Shape {
    width: Smart<Rel<Length>>,
    height: Sizing,
    fill: Option<Paint>,
    stroke: Smart<Sides<Option<Option<Stroke>>>>,
    inset: Sides<Option<Rel<Length>>>,
}

/// Styles a `<div>` like a shape around content.
fn push_box<S: WarningSink>(css: &mut PropertiesBuilder<S>, shape: Shape) {
    // Like in Typst, the size includes the inset and the stroke.
    css.push("box-sizing", "border-box");
    match shape.width {
        Smart::Custom(width) => css.push("width", width),
        // Shapes fit their content.
        Smart::Auto => css.push("width", "fit-content"),
    }
    if let Sizing::Rel(height) = shape.height {
        css.push("height", height);
    }
    if let Some(fill) = &shape.fill {
        css.push("background", fill);
    }

    // Without an explicit stroke, shapes only have a default stroke if they
    // are not filled.
    let stroke = match shape.stroke {
        Smart::Auto if shape.fill.is_none() => Sides::splat(Some(Stroke::default())),
        Smart::Auto => Sides::splat(None),
        Smart::Custom(sides) => sides.map(|side| side.map(Option::unwrap_or_default)),
    };
    if stroke.is_uniform() {
        if let Some(stroke) = stroke.left {
            css.push("border", Border(stroke));
        }
    } else {
        for (name, side) in
            BORDER
                .iter()
                .zip([stroke.left, stroke.top, stroke.right, stroke.bottom])
        {
            if let Some(stroke) = side {
                css.push(name, Border(stroke));
            }
        }
    }

    push_sides(css, PADDING, shape.inset);
}

/// Pushes the `border-radius` of a shape.
fn push_radius<S: WarningSink>(
    css: &mut PropertiesBuilder<S>,
    radius: Corners<Option<Rel<Length>>>,
) {
    let radius = radius.map(Option::unwrap_or_default);
    if radius.is_uniform() {
        if !radius.top_left.is_zero() {
            css.push("border-radius", radius.top_left);
        }
    } else {
        css.push(
            "border-radius",
            Spaced(&[
                &radius.top_left,
                &radius.top_right,
                &radius.bottom_right,
                &radius.bottom_left,
            ]),
        );
    }
}

/// The CSS shorthand and physical properties for the sides of a box model
/// area.
type SideNames = (&'static str, [&'static str; 4]);

const PADDING: SideNames =
    ("padding", ["padding-left", "padding-top", "padding-right", "padding-bottom"]);
const BORDER: [&str; 4] = ["border-left", "border-top", "border-right", "border-bottom"];

/// Pushes the non-zero sides of a box model area.
fn push_sides<S: WarningSink>(
    css: &mut PropertiesBuilder<S>,
    names: SideNames,
    sides: Sides<Option<Rel<Length>>>,
) {
    let (shorthand, names) = names;
    if sides.is_uniform() {
        if let Some(value) = sides.left
            && !value.is_zero()
        {
            css.push(shorthand, value);
        }
        return;
    }
    let sides = [sides.left, sides.top, sides.right, sides.bottom];
    for (name, side) in names.into_iter().zip(sides) {
        if let Some(value) = side
            && !value.is_zero()
        {
            css.push(name, value);
        }
    }
}

/// Aligns the children of a `<div>` and the lines within them horizontally.
///
/// A single-column grid aligns block-level children like images and tables,
/// which `text-align` alone does not move.
fn push_horizontal_alignment<S: WarningSink>(
    css: &mut PropertiesBuilder<S>,
    x: HAlignment,
) {
    let (text, items) = horizontal(x);
    css.push("display", "grid");
    css.push("justify-items", items);
    css.push("text-align", text);
}

/// The CSS `text-align` and `justify-items` values for a horizontal alignment.
fn horizontal(x: HAlignment) -> (&'static str, &'static str) {
    match x {
        HAlignment::Start => ("start", "start"),
        HAlignment::Left => ("left", "left"),
        HAlignment::Center => ("center", "center"),
        HAlignment::Right => ("right", "right"),
        HAlignment::End => ("end", "end"),
    }
}

/// The CSS `align-content` value for a vertical alignment.
fn vertical(y: VAlignment) -> &'static str {
    match y {
        VAlignment::Top => "start",
        VAlignment::Horizon => "center",
        VAlignment::Bottom => "end",
    }
}

/// Shifts a `<div>` without affecting the layout around it.
fn push_offset<S: WarningSink>(
    css: &mut PropertiesBuilder<S>,
    dx: Rel<Length>,
    dy: Rel<Length>,
) {
    if dx.is_zero() && dy.is_zero() {
        return;
    }
    css.push("position", "relative");
    if !dx.is_zero() {
        css.push("left", dx);
    }
    if !dy.is_zero() {
        css.push("top", dy);
    }
}

/// A CSS number.
struct Number(f64);

impl ToCss for Number {
    fn emit(&self, w: &mut CssWriter) {
        w.number(self.0);
    }
}

/// Space-separated CSS values.
struct Spaced<'a>(&'a [&'a dyn ToCss]);

impl ToCss for Spaced<'_> {
    fn emit(&self, w: &mut CssWriter) {
        for (i, value) in self.0.iter().enumerate() {
            if i > 0 {
                w.write(" ");
            }
            value.emit(w);
        }
    }
}

/// A CSS function call with comma-separated arguments.
struct Call<'a>(&'static str, &'a [&'a dyn ToCss]);

impl ToCss for Call<'_> {
    fn emit(&self, w: &mut CssWriter) {
        w.write(self.0);
        w.write("(");
        for (i, value) in self.1.iter().enumerate() {
            if i > 0 {
                w.write(", ");
            }
            value.emit(w);
        }
        w.write(")");
    }
}

/// Grid track sizes for `grid-template-columns` and `grid-template-rows`.
struct Tracks(Vec<Sizing>);

impl ToCss for Tracks {
    fn emit(&self, w: &mut CssWriter) {
        for (i, track) in self.0.iter().enumerate() {
            if i > 0 {
                w.write(" ");
            }
            match track {
                Sizing::Auto => w.write("auto"),
                Sizing::Rel(rel) => rel.emit(w),
                Sizing::Fr(fr) => {
                    w.number(fr.get());
                    w.write("fr");
                }
            }
        }
    }
}

/// The placement of a cell in a CSS grid, from a zero-based index and a span.
struct Placement(usize, usize);

impl ToCss for Placement {
    fn emit(&self, w: &mut CssWriter) {
        w.number((self.0 + 1) as f64);
        if self.1 > 1 {
            w.write(" / span ");
            w.number(self.1 as f64);
        }
    }
}

/// A `transform-origin` from an alignment.
struct Origin(Alignment);

impl ToCss for Origin {
    fn emit(&self, w: &mut CssWriter) {
        w.write(match self.0.x().unwrap_or(HAlignment::Center) {
            HAlignment::Start | HAlignment::Left => "left",
            HAlignment::Center => "center",
            HAlignment::End | HAlignment::Right => "right",
        });
        w.write(" ");
        w.write(match self.0.y().unwrap_or(VAlignment::Horizon) {
            VAlignment::Top => "top",
            VAlignment::Horizon => "center",
            VAlignment::Bottom => "bottom",
        });
    }
}

/// A CSS border from a stroke.
struct Border(Stroke);

impl ToCss for Border {
    fn emit(&self, w: &mut CssWriter) {
        let Stroke { paint, thickness, dash, .. } = &self.0;
        thickness.unwrap_or(Abs::pt(1.0).into()).emit(w);
        w.write(if matches!(dash, Smart::Custom(Some(_))) {
            " dashed "
        } else {
            " solid "
        });
        paint.clone().unwrap_or(Color::BLACK.into()).emit(w);
    }
}
