use std::num::NonZeroUsize;

use codex::styling::MathVariant;
use ecow::EcoString;
use typst_syntax::{LooselySpanned, Span, Spanned};
use typst_utils::NonZeroExt;

use crate::diag::{SourceResult, Trace, Tracepoint};
use crate::engine::Engine;
use crate::foundations::{
    Content, NativeElement, Packed, ShowSet, Smart, StyleChain, Styles, Synthesize, elem,
};
use crate::introspection::{Count, Counter, CounterUpdate, Location};
use crate::layout::{
    AlignElem, Alignment, BlockElem, OuterHAlignment, SpecificAlignment, VAlignment,
};
use crate::math::MathSize;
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
        (self.block.get(StyleChain::default()) && self.numbering().is_some())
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
        Counter::of(EquationElem::ELEM).display_at(engine, loc, styles, numbering, span)
    }
}

impl Outlinable for Packed<EquationElem> {
    fn outlined(&self) -> bool {
        self.block.get(StyleChain::default()) && self.numbering().is_some()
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
