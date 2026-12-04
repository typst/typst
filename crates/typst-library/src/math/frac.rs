use typst_syntax::Spanned;

use crate::diag::bail;
use crate::foundations::{Cast, Content, Smart, Value, elem};
use crate::layout::Em;
use crate::math::{DelimiterPair, Mathy};
use crate::visualize::Stroke;

/// How much padding to add around each side of a fraction.
pub const FRAC_PADDING: Em = Em::new(0.1);

/// A mathematical fraction.
///
/// = Example <example>
/// ```example
/// $ 1/2 < (x+1)/2 $
/// $ ((x+1)) / 2 = frac(a, b) $
/// ```
///
/// = Syntax <syntax>
/// This function also has dedicated syntax: Use a slash to turn neighbouring
/// expressions into a fraction. Multiple atoms can be grouped into a single
/// expression using round grouping parentheses. Such parentheses are removed
/// from the output, but you can nest multiple to force them.
#[elem(title = "Fraction", since = "forever", Mathy)]
pub struct FracElem {
    /// The fraction's numerator.
    #[required]
    pub num: Content,

    /// The fraction's denominator.
    #[required]
    pub denom: Content,

    /// How the fraction should be laid out.
    ///
    /// #example(
    ///   title: "Styles",
    ///   ```
    ///   $ frac(x, y, style: "vertical") $
    ///   $ frac(x, y, style: "skewed") $
    ///   $ frac(x, y, style: "horizontal") $
    ///   ```
    /// )
    ///
    /// #example(
    ///   title: "Setting the default",
    ///   ```
    ///   #set math.frac(style: "skewed")
    ///   $ a / b $
    ///   ```
    /// )
    ///
    /// #example(
    ///   title: "Handling of grouping parentheses",
    ///   ```
    ///   // Grouping parentheses are removed.
    ///   #set math.frac(style: "vertical")
    ///   $ (a + b) / b $
    ///
    ///   // Grouping parentheses are removed.
    ///   #set math.frac(style: "skewed")
    ///   $ (a + b) / b $
    ///
    ///   // Grouping parentheses are retained.
    ///   #set math.frac(style: "horizontal")
    ///   $ (a + b) / b $
    ///   ```
    /// )
    ///
    /// #example(
    ///   title: "Different styles in inline vs block equations",
    ///   ```
    ///   // This changes the style for inline equations only.
    ///   #show math.equation.where(block: false): set math.frac(style: "horizontal")
    ///
    ///   This $(x-y)/z = 3$ is inline math, and this is block math:
    ///   $ (x-y)/z = 3 $
    ///   ```
    /// )
    ///
    /// #example(
    ///   title: "Use LaTeX-like convention",
    ///   ```
    ///   // Change the default style.
    ///   #set math.frac(style: "horizontal")
    ///   // Define a shorthand with the original style.
    ///   #let frac = math.frac.with(style: "vertical")
    ///
    ///   $ p/q = frac(p, q) $
    ///
    ///   // The shadowed definition can still be accessed.
    ///   #assert.eq($p/q$, $std.math.frac(p, q)$)
    ///   ```
    /// )
    #[default(FracStyle::Vertical)]
    pub style: FracStyle,

    /// Whether the numerator and denominator are set one size smaller than the
    /// fraction itself.
    ///
    /// By default, the parts of a fraction shrink: In a block equation they
    /// are set at the size of inline math, in inline math at script size, and
    /// so on. When this is `{false}`, they keep the size of the fraction. This
    /// keeps the levels of a continued fraction equally large and, together
    /// with @math.display, makes a fraction in running text as large as in a
    /// block equation. The denominator is cramped either way.
    ///
    /// Horizontal fractions never shrink their parts, so this has no effect
    /// on them.
    ///
    /// #example(
    ///   title: "Continued fraction",
    ///   ```
    ///   $ 1/(1 + 1/(1 + 1/(1 + x))) $
    ///
    ///   #set math.frac(shrink: false)
    ///   $ 1/(1 + 1/(1 + 1/(1 + x))) $
    ///   ```
    /// )
    ///
    /// #example(
    ///   title: "Large fraction in running text",
    ///   ```
    ///   The mean is
    ///   $display(frac(sum_i x_i, n, shrink: #false))$
    ///   for all samples.
    ///   ```
    /// )
    #[default(true)]
    pub shrink: bool,

    /// How to stroke the fraction line.
    ///
    /// When `{auto}`, the line takes its thickness from the font and its paint
    /// from the text. A stroke that leaves out the thickness or the paint
    /// takes the missing part from there, too. When `{none}`, no line is
    /// drawn, but the fraction keeps its spacing. Use @math.atop to stack two
    /// expressions with the tighter spacing of a binomial.
    ///
    /// This only applies to vertical fractions.
    ///
    /// #example(
    ///   title: "Styling the line",
    ///   ```
    ///   $ frac(a, b, stroke: #red) quad
    ///     frac(a, b, stroke: #1.5pt) quad
    ///     frac(a, b, stroke: #none) $
    ///   ```
    /// )
    #[fold]
    pub stroke: Smart<Option<Stroke>>,

    /// Whether the numerator was originally surrounded by parentheses that were
    /// stripped by the parser.
    #[internal]
    #[parse(None)]
    #[default(false)]
    pub num_deparenthesized: bool,

    /// Whether the denominator was originally surrounded by parentheses that
    /// were stripped by the parser.
    #[internal]
    #[parse(None)]
    #[default(false)]
    pub denom_deparenthesized: bool,
}

/// Fraction style
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Hash, Cast)]
pub enum FracStyle {
    /// Stacked numerator and denominator with a bar.
    #[default]
    Vertical,
    /// Numerator and denominator separated by a slash.
    Skewed,
    /// Numerator and denominator placed inline and parentheses are not
    /// absorbed.
    Horizontal,
}

/// A binomial expression.
///
/// = Example <example>
/// ```example
/// $ binom(n, k) $
/// $ binom(n, k_1, k_2, k_3, ..., k_m) $
/// ```
#[elem(title = "Binomial", since = "forever", Mathy)]
pub struct BinomElem {
    /// The binomial's upper index.
    #[required]
    pub upper: Content,

    /// The binomial's lower index.
    #[required]
    #[variadic]
    #[parse(
        let values = args.all::<Spanned<Value>>()?;
        if values.is_empty() {
            // Prevents one element binomials
            bail!(args.span, "missing argument: lower");
        }
        values.into_iter().map(|spanned| spanned.v.display()).collect()
    )]
    pub lower: Vec<Content>,

    /// Whether the upper and lower indices are set one size smaller than the
    /// binomial itself.
    ///
    /// Works like the @math.frac.shrink[`shrink` parameter of fractions].
    ///
    /// ```example
    /// $ binom(n, binom(k, 2)) quad
    ///   binom(n, binom(k, 2), shrink: #false) $
    /// ```
    #[default(true)]
    pub shrink: bool,
}

/// Two expressions stacked on top of each other without a line in between.
///
/// This uses the vertical spacing of @math.binom[binomials], which is tighter
/// than that of a @math.frac[fraction]. With the `delim` parameter, it also
/// covers notations like Stirling numbers or Legendre symbols.
///
/// = Example <example>
/// ```example
/// $ atop(n, k) quad
///   atop(n, k, delim: "[") quad
///   atop(n, k, delim: "{") $
/// ```
#[elem(since = "unreleased", keywords = ["stack", "genfrac"], Mathy)]
pub struct AtopElem {
    /// The upper expression.
    #[required]
    pub upper: Content,

    /// The lower expression.
    #[required]
    pub lower: Content,

    /// The delimiters around the stacked expressions.
    ///
    /// Can be a single character specifying the left delimiter, in which case
    /// the right delimiter is inferred. Otherwise, can be an array containing
    /// a left and a right delimiter. The delimiters stretch to the height of
    /// the stack, as in a binomial.
    ///
    /// ```example
    /// $ atop(a, b, delim: #("[", ")")) $
    ///
    /// #set math.atop(delim: "(")
    /// $ atop(n, k) = binom(n, k) $
    /// ```
    #[default(DelimiterPair::NONE)]
    pub delim: DelimiterPair,

    /// Whether the expressions are set one size smaller than the stack itself.
    ///
    /// Works like the @math.frac.shrink[`shrink` parameter of fractions].
    ///
    /// ```example
    /// $ atop(a, b) quad atop(a, b, shrink: #false) $
    /// ```
    #[default(true)]
    pub shrink: bool,
}
