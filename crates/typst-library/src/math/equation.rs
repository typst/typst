use std::num::NonZeroUsize;
use std::ops::ControlFlow;

use codex::styling::MathVariant;
use comemo::Tracked;
use ecow::EcoString;
use typst_syntax::{LooselySpanned, Span, Spanned};
use typst_utils::NonZeroExt;

use crate::diag::{SourceDiagnostic, SourceResult, Trace, Tracepoint, bail, warning};
use crate::engine::Engine;
use crate::foundations::{
    Args, Cast, Construct, Content, NativeElement, Packed, Selector, ShowSet, Smart,
    StyleChain, Styles, Synthesize, elem, scope,
};
use crate::introspection::{
    Count, Counter, CounterUpdate, History, Introspect, Introspector, Location,
};
use crate::layout::{
    AlignElem, Alignment, BlockElem, Length, OuterHAlignment, SpecificAlignment,
    VAlignment,
};
use crate::math::{MathSize, Mathy};
use crate::model::{Numbering, Outlinable, ParLine, Refable, Supplement};
use crate::text::{FontFamily, FontList, FontWeight, LocalName, Locale, TextElem};

/// A mathematical equation.
///
/// Can be displayed inline with text or as a separate block. An equation
/// becomes block-level through the presence of whitespace after the opening
/// dollar sign and whitespace before the closing dollar sign.
///
/// = Example <example>
/// ```example
/// #set text(font: "New Computer Modern")
///
/// Let $a$, $b$, and $c$ be the side
/// lengths of a right-angled triangle.
/// Then, we know that:
/// $ a^2 + b^2 = c^2 $
///
/// Prove by induction:
/// $ sum_(k=1)^n k = (n(n+1)) / 2 $
/// ```
///
/// By default, block-level equations will not break across pages. This can be
/// changed through `{show math.equation: set block(breakable: true)}`.
///
/// = Syntax <syntax>
/// This function also has dedicated syntax: Write mathematical markup within
/// dollar signs to create an equation. Starting and ending the equation with
/// whitespace lifts it into a separate block that is centered horizontally. For
/// more details about math syntax, see the @math[main math page].
#[elem(
    scope,
    since = "forever",
    Locatable,
    Tagged,
    Synthesize,
    ShowSet,
    Count,
    LocalName,
    Refable,
    Outlinable
)]
pub struct EquationElem {
    /// Whether the equation is displayed as a separate block.
    #[default(false)]
    pub block: bool,

    /// How to number block-level equations. Accepts a
    /// @numbering[numbering pattern or function] taking a single number.
    ///
    /// ```example
    /// #set math.equation(numbering: "(1)")
    ///
    /// We define:
    /// $ phi.alt := (1 + sqrt(5)) / 2 $ <ratio>
    ///
    /// With @ratio, we get:
    /// $ F_n = floor(1 / sqrt(5) phi.alt^n) $
    /// ```
    pub numbering: Option<Numbering>,

    /// Which parts of block-level equations receive a number.
    ///
    /// - `{"by-equation"}`: Every equation has one number, no matter how many
    ///   lines it has.
    /// - `{"by-line"}`: Every line of an equation has its own number. Lines
    ///   can opt out with @math.equation.line[`math.equation.line`].
    /// - `{"by-label"}`: Only labelled equations and labelled lines have a
    ///   number. If an equation has labelled lines, the lines have numbers and
    ///   the equation as a whole has none.
    ///
    /// To label a line, write a label in code mode, like `{#<name>}`, at its
    /// end. Such a label also ends the line, so a `\` after it is optional.
    ///
    /// In the `{"by-line"}` and `{"by-label"}` modes, a line's number sits on
    /// the line's baseline and only the horizontal component of
    /// @math.equation.number-align[`number-align`] applies to it. If the
    /// numbering is a pattern with more than one counting symbol, such as
    /// `{"(1a)"}`, the numbered lines of an equation with more than one of them
    /// count with the second level of the pattern below a shared number for
    /// the whole equation. A reference to such an equation shows that shared
    /// number. A reference to another equation in these modes shows the
    /// number of its first numbered line.
    ///
    /// ```example
    /// #set math.equation(
    ///   numbering: "(1)",
    ///   numbering-mode: "by-line",
    /// )
    ///
    /// $ a &= b + c #<first> \
    ///     &= d $
    ///
    /// The first step, @first, is
    /// the definition.
    /// ```
    ///
    /// ```example
    /// #set math.equation(
    ///   numbering: "(1a)",
    ///   numbering-mode: "by-label",
    /// )
    ///
    /// $ E = m c^2 $ <energy>
    /// $ x &= y #<step> \
    ///     &= z #<result> $
    /// $ p = q $
    ///
    /// See @energy, @step, and @result.
    /// ```
    #[default(EquationNumberingMode::ByEquation)]
    pub numbering_mode: EquationNumberingMode,

    /// The alignment of the equation numbering.
    ///
    /// By default, the alignment is `{end + horizon}`. For the horizontal
    /// component, you can use `{right}`, `{left}`, or `{start}` and `{end}` of
    /// the text direction; for the vertical component, you can use `{top}`,
    /// `{horizon}`, or `{bottom}`.
    ///
    /// ```example
    /// #set math.equation(numbering: "(1)", number-align: bottom)
    ///
    /// We can calculate:
    /// $ E &= sqrt(m_0^2 + p^2) \
    ///     &approx 125 "GeV" $
    /// ```
    #[default(SpecificAlignment::Both(OuterHAlignment::End, VAlignment::Horizon))]
    pub number_align: SpecificAlignment<OuterHAlignment, VAlignment>,

    /// A supplement for the equation.
    ///
    /// For references to equations, this is added before the referenced number.
    ///
    /// If a function is specified, it is passed the referenced equation and
    /// should return content.
    ///
    /// ```example
    /// #set math.equation(numbering: "(1)", supplement: [Eq.])
    ///
    /// We define:
    /// $ phi.alt := (1 + sqrt(5)) / 2 $ <ratio>
    ///
    /// With @ratio, we get:
    /// $ F_n = floor(1 / sqrt(5) phi.alt^n) $
    /// ```
    pub supplement: LooselySpanned<Smart<Option<Supplement>>>,

    /// An alternative description of the mathematical equation.
    ///
    /// This should describe the full equation in natural language and will be
    /// made available to Assistive Technology. You can learn more in the
    /// @guides:accessibility:textual-representations[Textual Representations
    /// section of the Accessibility Guide].
    ///
    /// ```example
    /// #math.equation(
    ///   alt: "integral from 1 to infinity of a x squared plus b with respect to x",
    ///   block: true,
    ///   $ integral_1^oo a x^2 + b dif x $,
    /// )
    /// ```
    pub alt: Option<EcoString>,

    /// The font weight of the equation.
    ///
    /// By default, equations use the book weight (450), which matches regular
    /// text in the default math font, whatever the weight of the surrounding
    /// text. With `{auto}`, the weight follows the surrounding text instead:
    /// it is 50 units heavier than the text around it. This way, equations in
    /// bold headings are bold, too.
    ///
    /// In both cases, @strong makes equations bold as it increases the weight
    /// relative to its surroundings. To set an absolute weight independently
    /// of the surroundings, specify it directly.
    ///
    /// ```example
    /// #set math.equation(weight: auto)
    ///
    /// = Solving $x^2 = 2$
    /// Regular $x^2 = 2$ and *strong $x^2 = 2$.*
    /// ```
    #[default(Smart::Custom(FontWeight::from_number(450)))]
    pub weight: Smart<FontWeight>,

    /// The font for text within the equation.
    ///
    /// Text comprises strings like `{"if"}`, content blocks like `{#[word]}`,
    /// other non-math content like boxes, and the equation number. Letters,
    /// symbols, numbers, and operators like `{sin}` keep the equation's font.
    ///
    /// - `{none}`: Text uses the equation's font.
    /// - `{auto}`: Text uses the font of the text around the equation.
    /// - A font family or a list of them: Text uses these fonts.
    ///
    /// With a text font, text also keeps the weight of the text around the
    /// equation. Characters that the text font lacks fall back to the
    /// equation's font. Conversely, letters and symbols that the equation's
    /// font lacks fall back to the text font before any other font, which
    /// helps with characters like CJK ones.
    ///
    /// ```example
    /// #set text(font: "Libertinus Serif")
    /// #set math.equation(numbering: "(1)")
    ///
    /// $ "profit" = sum_i x_i
    ///     quad "if" #[margin] > 0 $
    ///
    /// #set math.equation(text-font: auto)
    /// $ "profit" = sum_i x_i
    ///     quad "if" #[margin] > 0 $
    /// ```
    pub text_font: Option<Smart<FontList>>,

    /// The resolved font and weight for text within the equation.
    #[internal]
    #[ghost]
    pub text_style: Option<MathTextStyle>,

    /// The gap between pairs of aligned columns.
    ///
    /// Alignment points split each line into columns that are alternately
    /// right- and left-aligned. Each such pair forms a block, and this gap
    /// separates adjacent blocks. It also applies to @math.group[groups]
    /// within the equation.
    ///
    /// ```example
    /// #set math.equation(column-gap: 2em)
    /// $ a &= b + c & d &= e \
    ///   x + y &= z & w &= 1 $
    /// ```
    pub column_gap: Length,

    /// The contents of the equation.
    #[required]
    pub body: Content,

    /// The size of the glyphs.
    #[internal]
    #[default(MathSize::Text)]
    #[ghost]
    pub size: MathSize,

    /// The style variant to select.
    #[internal]
    #[ghost]
    pub variant: Option<MathVariant>,

    /// Affects the height of exponents.
    #[internal]
    #[default(false)]
    #[ghost]
    pub cramped: bool,

    /// Whether to use bold glyphs.
    #[internal]
    #[default(false)]
    #[ghost]
    pub bold: bool,

    /// Whether to use italic glyphs.
    #[internal]
    #[ghost]
    pub italic: Option<bool>,

    /// Values of `scriptPercentScaleDown` and `scriptScriptPercentScaleDown`
    /// respectively in the current font's MathConstants table.
    #[internal]
    #[default((70, 50))]
    #[ghost]
    pub script_scale: (i16, i16),

    /// The locale of this element (used for the alternative description).
    #[internal]
    #[synthesized]
    pub locale: Locale,
}

#[scope]
impl EquationElem {
    #[elem]
    type EquationLine;
}

/// Which parts of block-level equations receive a number.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Hash, Cast)]
pub enum EquationNumberingMode {
    /// Every equation has one number.
    #[default]
    ByEquation,
    /// Every line of an equation has its own number.
    ByLine,
    /// Only labelled equations and labelled lines have a number.
    ByLabel,
}

impl Synthesize for Packed<EquationElem> {
    fn synthesize(
        &mut self,
        engine: &mut Engine,
        styles: StyleChain,
    ) -> SourceResult<()> {
        let sup = self.as_ref().supplement.get_ref(styles);
        let supplement = match &sup.v {
            Smart::Auto => TextElem::packed(Self::local_name_in(styles)),
            Smart::Custom(None) => Content::empty(),
            Smart::Custom(Some(supplement)) => {
                let point = Tracepoint::process::<EquationElem>;
                supplement
                    .resolve(engine, styles, [self.clone().pack()], sup.span)
                    .trace(engine.world, point, self.span())?
            }
        };

        self.supplement.set(Spanned {
            span: supplement.span(),
            v: Smart::Custom(Some(Supplement::Content(supplement))),
        });

        self.locale = Some(Locale::get_in(styles));

        Ok(())
    }
}

impl ShowSet for Packed<EquationElem> {
    fn show_set(&self, styles: StyleChain) -> Styles {
        let mut out = Styles::new();
        if self.block.get(styles) {
            out.set(AlignElem::alignment, Alignment::CENTER);
            out.set(BlockElem::breakable, false);
            out.set(ParLine::numbering, None);
            out.set(EquationElem::size, MathSize::Display);
        } else {
            out.set(EquationElem::size, MathSize::Text);
        }
        let weight = match self.weight.get(styles) {
            Smart::Custom(weight) => weight,
            Smart::Auto => styles.get(TextElem::weight).thicken(50),
        };
        out.set(TextElem::weight, weight);
        if let Some(font) = self.text_font.get_cloned(styles) {
            out.set(
                EquationElem::text_style,
                Some(MathTextStyle {
                    font: font.unwrap_or_else(|| styles.get_cloned(TextElem::font)),
                    weight: styles.get(TextElem::weight),
                }),
            );
        }
        out.set(
            TextElem::font,
            FontList(vec![FontFamily::new("New Computer Modern Math")]),
        );
        out
    }
}

/// The font and weight for text within an equation.
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct MathTextStyle {
    /// The text font, which falls back to the equation's font.
    pub font: FontList,
    /// The weight of the text around the equation.
    pub weight: FontWeight,
}

impl Count for Packed<EquationElem> {
    fn update(&self) -> Option<Spanned<CounterUpdate>> {
        // In the other modes, layout steps the counter for each number.
        (self.block.get(StyleChain::default())
            && self.numbering().is_some()
            && self.numbering_mode.get(StyleChain::default())
                == EquationNumberingMode::ByEquation)
            .then(|| Spanned::new(CounterUpdate::Step(NonZeroUsize::ONE), self.span()))
    }
}

impl LocalName for Packed<EquationElem> {
    const KEY: &'static str = "equation";
}

impl Refable for Packed<EquationElem> {
    fn supplement(&self) -> Content {
        // After synthesis, this should always be custom content.
        match self.supplement.get_cloned(StyleChain::default()).v {
            Smart::Custom(Some(Supplement::Content(content))) => content,
            _ => Content::empty(),
        }
    }

    fn numbering(&self) -> Option<&Numbering> {
        self.numbering.get_ref(StyleChain::default()).as_ref()
    }

    fn display_number(
        &self,
        engine: &mut Engine,
        loc: Location,
        styles: StyleChain,
        numbering: &Numbering,
        span: Span,
    ) -> SourceResult<Content> {
        if self.numbering_mode.get(StyleChain::default())
            == EquationNumberingMode::ByEquation
        {
            return Counter::of(EquationElem::ELEM)
                .display_at(engine, loc, styles, numbering, span);
        }

        let Some(number) = engine.introspect(FirstNumberIntrospection(loc, span)) else {
            bail!(span, "equation has no number");
        };
        let number = number.to_packed::<EquationNumber>().unwrap();
        number.display_number(engine, number.location().unwrap(), styles, numbering, span)
    }
}

impl Outlinable for Packed<EquationElem> {
    fn outlined(&self) -> bool {
        let styles = StyleChain::default();
        self.block.get(styles)
            && self.numbering().is_some()
            && match self.numbering_mode.get(styles) {
                EquationNumberingMode::ByEquation | EquationNumberingMode::ByLine => true,
                EquationNumberingMode::ByLabel => {
                    self.label().is_some() || has_line_label(&self.body)
                }
            }
    }

    fn prefix(&self, numbers: Content) -> Content {
        let supplement = self.supplement();
        if !supplement.is_empty() {
            supplement + TextElem::packed('\u{a0}') + numbers
        } else {
            numbers
        }
    }

    fn body(&self) -> Content {
        Content::empty()
    }
}

/// Configures a line of a block-level equation.
///
/// Place it at the end of a line to change how the line is numbered. Like a
/// line label, it also ends the line, so a `\` after it is optional. A label
/// written directly after it labels the line.
///
/// ```example
/// #set math.equation(
///   numbering: "(1)",
///   numbering-mode: "by-line",
/// )
/// #let nonumber = math.equation.line(number: none)
/// #let tag(body) = math.equation.line(number: body)
///
/// $ a &= b #nonumber
///     &= c \
///     &= d #tag[($*$)] #<star> $
///
/// The last step, @star, is special.
/// ```
///
/// Line settings only take effect directly in the body of an equation and in
/// the `{"by-line"}` and `{"by-label"}`
/// @math.equation.numbering-mode[numbering modes]. A line label also works
/// in the `{"by-equation"}` mode: References to it show the number of the
/// equation.
#[elem(name = "line", title = "Equation Line", since = "unreleased", Mathy)]
pub struct EquationLine {
    /// How the line is numbered.
    ///
    /// - `{auto}`: The line is numbered as the equation's
    ///   @math.equation.numbering-mode[numbering mode] says.
    ///   In the `{"by-label"}` mode, that means only if it has a label.
    /// - `{none}`: The line has no number, even in the `{"by-line"}` mode.
    /// - Content: The line shows this content instead of a number and does not
    ///   step the equation counter. References to the line show the content
    ///   as well.
    pub number: Smart<Option<Content>>,
}

/// The settings of one line of a block-level equation, collected from the
/// line markers at its end.
#[derive(Debug, Default, Clone, PartialEq, Hash)]
pub struct EquationLineInfo {
    /// How the line is numbered.
    pub number: Smart<Option<Content>>,
    /// Whether the line has a label.
    pub labelled: bool,
}

impl EquationLineInfo {
    /// The settings of a single line marker.
    pub fn of(line: &Packed<EquationLine>, styles: StyleChain) -> Self {
        Self {
            number: line.number.get_cloned(styles),
            labelled: line.label().is_some(),
        }
    }

    /// Adds the settings of a later marker on the same line.
    pub fn merge(&mut self, other: Self) {
        if other.number.is_custom() {
            self.number = other.number;
        }
        self.labelled |= other.labelled;
    }
}

/// Whether the body of an equation contains a labelled line.
///
/// This misses lines produced by show rules or contextual content, but those
/// can only affect whether the equation appears in an outline.
fn has_line_label(body: &Content) -> bool {
    body.traverse(&mut |elem| {
        if elem.is::<EquationLine>() && elem.label().is_some() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .is_break()
}

/// A number that a block-level equation displays in the `by-line` and
/// `by-label` numbering modes, next to one of its lines or next to the whole
/// equation.
///
/// Layout creates these so that references find the number of a line. The
/// counter updates for a number precede it, so the counter at its location is
/// the number.
#[elem(Construct, Unqueriable, Locatable, Refable)]
pub struct EquationNumber {
    /// The numbering of the equation.
    #[internal]
    #[required]
    pub numbering: Numbering,

    /// The resolved supplement of the equation.
    #[internal]
    #[required]
    pub supplement: Content,

    /// Content shown instead of the counter.
    #[internal]
    #[required]
    pub tag: Option<Content>,
}

impl Construct for EquationNumber {
    fn construct(_: &mut Engine, args: &mut Args) -> SourceResult<Content> {
        bail!(args.span, "cannot be constructed manually");
    }
}

impl Refable for Packed<EquationNumber> {
    fn supplement(&self) -> Content {
        self.supplement.clone()
    }

    fn numbering(&self) -> Option<&Numbering> {
        Some(&self.numbering)
    }

    fn display_number(
        &self,
        engine: &mut Engine,
        loc: Location,
        styles: StyleChain,
        numbering: &Numbering,
        span: Span,
    ) -> SourceResult<Content> {
        match &self.tag {
            Some(tag) => Ok(tag.clone()),
            None => Counter::of(EquationElem::ELEM)
                .display_at(engine, loc, styles, numbering, span),
        }
    }
}

/// Finds the first number within an equation.
#[derive(Debug, Clone, PartialEq, Hash)]
struct FirstNumberIntrospection(Location, Span);

impl Introspect for FirstNumberIntrospection {
    type Output = Option<Content>;

    fn introspect(
        &self,
        _: &mut Engine,
        introspector: Tracked<dyn Introspector + '_>,
    ) -> Self::Output {
        introspector.query_first(&Selector::Within {
            selector: EquationNumber::ELEM.select().into(),
            ancestor: Selector::Location(self.0).into(),
        })
    }

    fn diagnose(&self, _: &History<Self::Output>) -> SourceDiagnostic {
        warning!(self.1, "number of the equation did not stabilize")
    }
}
