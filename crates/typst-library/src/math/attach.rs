use typst_utils::default_math_class;
use unicode_math_class::MathClass;

use crate::diag::HintedStrResult;
use crate::foundations::{
    Array, Content, NoneValue, SequenceElem, StyleChain, Value, cast, elem,
};
use crate::layout::{Length, Rel};
use crate::math::{AlignPointElem, EquationElem, MathSize, Mathy};
use crate::text::SpaceElem;

/// A base with optional attachments.
///
/// ```example
/// $ attach(
///   Pi, t: alpha, b: beta,
///   tl: 1, tr: 2+3, bl: 4+5, br: 6,
/// ) $
/// ```
///
/// If you want to add accents (hats, tildes, arrows, etc.) instead of scripts
/// or corner attachments, use the @math.accent[`accent`] function instead.
#[elem(since = "forever", Mathy)]
pub struct AttachElem {
    /// The base to which things are attached.
    #[required]
    pub base: Content,

    /// The top attachment, smartly positioned at top-right or above the base.
    ///
    /// You can wrap the base in `{limits()}` or `{scripts()}` to override the
    /// smart positioning.
    pub t: Option<Content>,

    /// The bottom attachment, smartly positioned at the bottom-right or below
    /// the base.
    ///
    /// You can wrap the base in `{limits()}` or `{scripts()}` to override the
    /// smart positioning.
    pub b: Option<Content>,

    /// The top-left attachment (before the base).
    pub tl: Option<Content>,

    /// The bottom-left attachment (before base).
    pub bl: Option<Content>,

    /// The top-right attachment (after the base).
    pub tr: Option<Content>,

    /// The bottom-right attachment (after the base).
    pub br: Option<Content>,
}

/// A base with several columns of sub- and superscripts on either side.
///
/// Unlike @math.attach, which takes at most one script per corner, this
/// staggers several scripts horizontally. This is the notation of tensor
/// indices, where the order of upper and lower indices matters, and of nuclide
/// symbols with both mass and atomic number before the base.
///
/// Each corner takes the scripts of its columns from left to right, both after
/// and before the base. Separate them with alignment points (`&`) in math or
/// pass an array in code. A column without a script on one side leaves a gap
/// there. The scripts of a column before the base are aligned on their right
/// edge, those after the base on their left edge.
///
/// Like with @math.attach, the top and bottom attachments go above and below a
/// base that takes limits. In HTML export, the scripts become a MathML
/// `mmultiscripts` element.
///
/// = Example <example>
/// ```example
/// $ multiscripts(T, tr: mu & & rho, br: & nu) $
/// $ multiscripts(R, tr: & sigma, br: mu & & nu) $
/// $ multiscripts(X, tl: A, bl: Z, tr: c, br: n) $
/// ```
#[elem(
    since = "unreleased",
    keywords = ["tensor", "index", "mmultiscripts", "prescripts", "staggered"],
    Mathy
)]
pub struct MultiscriptsElem {
    /// The base to which the scripts are attached.
    #[required]
    pub base: Content,

    /// The top attachment, smartly positioned above the base or as the first
    /// superscript after it.
    ///
    /// ```example
    /// $ multiscripts(sum, t: n, b: i, tl: a & b) $
    /// ```
    pub t: Option<Content>,

    /// The bottom attachment, smartly positioned below the base or as the
    /// first subscript after it.
    pub b: Option<Content>,

    /// The superscripts after the base.
    ///
    /// ```example
    /// #let indices = ($mu$, none, $rho$)
    /// $ multiscripts(T, tr: #indices, br: & nu) $
    /// ```
    pub tr: Scripts,

    /// The subscripts after the base.
    pub br: Scripts,

    /// The superscripts before the base.
    pub tl: Scripts,

    /// The subscripts before the base.
    pub bl: Scripts,
}

/// The scripts of one corner of a @math.multiscripts element, one per column.
/// A missing script leaves a gap in its column.
#[derive(Debug, Default, Clone, PartialEq, Hash)]
pub struct Scripts(pub Vec<Option<Content>>);

cast! {
    Scripts,
    self => self.0.into_value(),
    _: NoneValue => Self::default(),
    v: Array => Self(
        v.into_iter()
            .map(|v| match v {
                Value::None => Ok(None),
                v => v.cast::<Content>().map(Some),
            })
            .collect::<HintedStrResult<_>>()?,
    ),
    v: Content => Self(split_columns(&v)),
}

/// Splits content into columns at alignment points, trimming spaces. Empty
/// columns become `None`.
fn split_columns(content: &Content) -> Vec<Option<Content>> {
    let children = match content.to_packed::<SequenceElem>() {
        Some(sequence) => sequence.children.as_slice(),
        None => std::slice::from_ref(content),
    };

    children
        .split(|child| child.is::<AlignPointElem>())
        .map(|column| {
            let is_space = |child: &Content| child.is::<SpaceElem>();
            let start = column.iter().position(|c| !is_space(c))?;
            let end = column.iter().rposition(|c| !is_space(c))?;
            Some(Content::sequence(column[start..=end].iter().cloned()))
        })
        .collect()
}

/// Grouped primes.
///
/// ```example
/// $ a'''_b = a^'''_b $
/// ```
///
/// = Syntax <syntax>
/// This function has dedicated syntax: use apostrophes instead of primes. They
/// will automatically attach to the previous element, moving superscripts to
/// the next level.
#[elem(since = "0.11.0", Mathy)]
pub struct PrimesElem {
    /// The number of grouped primes.
    #[required]
    pub count: usize,
}

/// Forces a base to display attachments as scripts.
///
/// ```example
/// $ scripts(sum)_1^2 != sum_1^2 $
/// ```
#[elem(since = "forever", Mathy)]
pub struct ScriptsElem {
    /// The base to attach the scripts to.
    #[required]
    pub body: Content,
}

/// Forces a base to display attachments as limits.
///
/// ```example
/// $ limits(A)_1^2 != A_1^2 $
/// ```
#[elem(since = "forever", Mathy)]
pub struct LimitsElem {
    /// The base to attach the limits to.
    #[required]
    pub body: Content,

    /// Whether to also force limits in inline equations.
    ///
    /// When applying limits globally (e.g., through a show rule), it is
    /// typically a good idea to disable this.
    #[default(true)]
    pub inline: bool,
}

/// Stretches a glyph.
///
/// This function can also be used to automatically stretch the base of an
/// attachment, so that it fits the top and bottom attachments.
///
/// Note that only some glyphs can be stretched, and which ones can depend on
/// the math font being used. However, most math fonts are the same in this
/// regard.
///
/// ```example
/// $ H stretch(=)^"define" U + p V $
/// $ f : X stretch(->>, size: #150%)_"surjective" Y $
/// $ x stretch(harpoons.ltrb, size: #3em) y
///     stretch(\[, size: #150%) z $
/// ```
#[elem(since = "0.12.0", Mathy)]
pub struct StretchElem {
    /// The glyph to stretch.
    #[required]
    pub body: Content,

    /// The size to stretch to, relative to the maximum size of the glyph and
    /// its attachments.
    ///
    /// Note that the resulting glyph may not have the exact desired size. A
    /// stretched glyph may be either a pre-defined glyph, or a glyph assembled
    /// from building blocks provided by the font. The possible sizes may not
    /// cover the entire span. In the example below, when the `size` parameter
    /// is increased from `{101%}` to `{200%}`, the selected glyph remains the
    /// same, so the actual size does not change.
    ///
    /// #example(
    ///   title: "Size of ∫ growing discontinuously",
    ///   ```
    ///   >>> #set align(center)
    ///   #for size in (
    ///     100%, // short
    ///     101%, 200%, // tall
    ///     201%, 300%, 400%, 500%, 600%, // taller
    ///   ) {
    ///     $stretch(integral, size: #size)$
    ///   }
    ///   ```
    /// )
    #[default(Rel::one())]
    pub size: Rel<Length>,
}

/// Describes in which situation a frame should use limits for attachments.
#[derive(Debug, Copy, Clone)]
pub enum Limits {
    /// Always scripts.
    Never,
    /// Display limits only in `display` math.
    Display,
    /// Always limits.
    Always,
}

impl Limits {
    /// The default limit configuration if the given character is the base.
    pub fn for_char(c: char) -> Self {
        Self::for_char_with_class(c, default_math_class(c))
    }

    /// The default limit configuration for a character with a known default class.
    pub fn for_char_with_class(c: char, class: Option<MathClass>) -> Self {
        match class {
            Some(MathClass::Large) => {
                if is_integral_char(c) {
                    Limits::Never
                } else {
                    Limits::Display
                }
            }
            Some(MathClass::Relation) => Limits::Always,
            _ => Limits::Never,
        }
    }

    /// The default limit configuration for a math class.
    pub fn for_class(class: MathClass) -> Self {
        match class {
            MathClass::Large => Self::Display,
            MathClass::Relation => Self::Always,
            _ => Self::Never,
        }
    }

    /// Whether limits should be displayed in this context.
    pub fn active(&self, styles: StyleChain) -> bool {
        match self {
            Self::Always => true,
            Self::Display => styles.get(EquationElem::size) == MathSize::Display,
            Self::Never => false,
        }
    }
}

/// Determines if the character is one of a variety of integral signs.
fn is_integral_char(c: char) -> bool {
    ('∫'..='∳').contains(&c) || ('⨋'..='⨜').contains(&c)
}
