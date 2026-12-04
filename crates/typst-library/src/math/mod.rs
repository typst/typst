//! Mathematical formulas.

pub mod accent;
mod attach;
mod cancel;
mod equation;
mod frac;
pub mod ir;
mod lr;
mod matrix;
mod op;
mod root;
mod style;
mod underover;

pub use self::accent::{ACCENT_SHORT_FALL, Accent, AccentElem, AccentMark};
pub use self::attach::*;
pub use self::cancel::*;
pub use self::equation::*;
pub use self::frac::*;
pub use self::lr::*;
pub use self::matrix::*;
pub use self::op::*;
pub use self::root::*;
pub use self::style::*;
pub use self::underover::*;

use typst_utils::singleton;
use unicode_math_class::MathClass;

use crate::diag::bail;
use crate::foundations::{
    BindingDocumentation, Content, Module, NativeElement, Scope, Since, StyleChain, elem,
};
use crate::layout::{Em, HElem, VAlignment};
use crate::text::{FontFamily, TextElem};

// Spacings.
pub const THIN: Em = Em::new(1.0 / 6.0);
pub const MEDIUM: Em = Em::new(2.0 / 9.0);
pub const THICK: Em = Em::new(5.0 / 18.0);
pub const QUAD: Em = Em::new(1.0);
pub const WIDE: Em = Em::new(2.0);

/// Create a module with all math definitions.
pub fn module() -> Module {
    let mut math = Scope::deduplicating();
    math.start_category(crate::Category::Math);
    math.define_elem::<EquationElem>();
    math.define_elem::<TextElem>();
    math.define_elem::<LrElem>();
    math.define_elem::<MidElem>();
    math.define_elem::<AttachElem>();
    math.define_elem::<MultiscriptsElem>();
    math.define_elem::<StretchElem>();
    math.define_elem::<ScriptsElem>();
    math.define_elem::<LimitsElem>();
    math.define_elem::<AccentElem>();
    math.define_elem::<UnderlineElem>();
    math.define_elem::<OverlineElem>();
    math.define_elem::<UnderbraceElem>();
    math.define_elem::<OverbraceElem>();
    math.define_elem::<UnderbracketElem>();
    math.define_elem::<OverbracketElem>();
    math.define_elem::<UnderparenElem>();
    math.define_elem::<OverparenElem>();
    math.define_elem::<UndershellElem>();
    math.define_elem::<OvershellElem>();
    math.define_elem::<CancelElem>();
    math.define_elem::<FracElem>();
    math.define_elem::<BinomElem>();
    math.define_elem::<AtopElem>();
    math.define_elem::<VecElem>();
    math.define_elem::<MatElem>();
    math.define_elem::<CasesElem>();
    math.define_elem::<RootElem>();
    math.define_elem::<ClassElem>();
    math.define_elem::<GroupElem>();
    math.define_elem::<ChooseElem>();
    math.define_elem::<OpElem>();
    math.define_elem::<PrimesElem>();
    math.define_func::<abs>();
    math.define_func::<norm>();
    math.define_func::<round>();
    math.define_func::<sqrt>();
    math.define_func::<upright>();
    math.define_func::<bold>();
    math.define_func::<italic>();
    math.define_func::<serif>();
    math.define_func::<sans>();
    math.define_func::<scr>();
    math.define_func::<cal>();
    math.define_func::<frak>();
    math.define_func::<mono>();
    math.define_func::<bb>();
    math.define_func::<display>();
    math.define_func::<inline>();
    math.define_func::<script>();
    math.define_func::<sscript>();

    // Text operators.
    op::define(&mut math);

    // Spacings.
    math.define("thin", HElem::new(THIN.into()).pack())
        .with_documentation(BindingDocumentation {
            name: "thin",
            title: "Thin space",
            docs: r"
            A mathematical space of width one sixth of an em.

            ```example
            $
              x y \
              x thin y
            $
            ```
            ",
            since: Some(Since::Forever),
            keywords: &[],
            def_site: None,
        });
    math.define("med", HElem::new(MEDIUM.into()).pack())
        .with_documentation(BindingDocumentation {
            name: "med",
            title: "Medium space",
            docs: "
            A mathematical space of width two ninths of an em.

            ```example
            $ (lambda x. x) med y $
            ```
            ",
            since: Some(Since::Forever),
            keywords: &[],
            def_site: None,
        });
    math.define("thick", HElem::new(THICK.into()).pack())
        .with_documentation(BindingDocumentation {
            name: "thick",
            title: "Thick space",
            docs: "
            A mathematical space of width five eighteenths of an em.

            ```example
            $ x thick y $
            ```
            ",
            since: Some(Since::Forever),
            keywords: &[],
            def_site: None,
        });
    math.define("negthin", HElem::new((-THIN).into()).pack())
        .with_documentation(BindingDocumentation {
            name: "negthin",
            title: "Negative thin space",
            docs: "
            A negative mathematical space of width one sixth of an em. It
            undoes a @math.thin[thin space] or pulls neighbors closer together.

            ```example
            $ integral integral f quad
              integral negthin integral f $
            ```
            ",
            since: Some(Since::Unreleased),
            keywords: &["negative"],
            def_site: None,
        });
    math.define("negmed", HElem::new((-MEDIUM).into()).pack())
        .with_documentation(BindingDocumentation {
            name: "negmed",
            title: "Negative medium space",
            docs: "
            A negative mathematical space of width two ninths of an em.

            ```example
            $ a + b quad a + negmed b $
            ```
            ",
            since: Some(Since::Unreleased),
            keywords: &["negative"],
            def_site: None,
        });
    math.define("negthick", HElem::new((-THICK).into()).pack())
        .with_documentation(BindingDocumentation {
            name: "negthick",
            title: "Negative thick space",
            docs: "
            A negative mathematical space of width five eighteenths of an em.

            ```example
            $ a = b quad a = negthick b $
            ```
            ",
            since: Some(Since::Unreleased),
            keywords: &["negative"],
            def_site: None,
        });
    math.define("quad", HElem::new(QUAD.into()).pack())
        .with_documentation(BindingDocumentation {
            name: "quad",
            title: "Quad space",
            docs: r#"
            A one-em wide mathematical space.

            ```example
            $
              f(x) = cases(
                1/x quad &"if" x != 0,
                0 quad &"otherwise",
              )
            $
            ```
            "#,
            since: Some(Since::Forever),
            keywords: &[],
            def_site: None,
        });
    math.define("wide", HElem::new(WIDE.into()).pack())
        .with_documentation(BindingDocumentation {
            name: "wide",
            title: "Wide space",
            docs: r#"
            A two-em wide mathematical space.

            ```example
            $
              f(x) = cases(
                1/x wide &"if" x != 0,
                0 wide &"otherwise",
              )
            $
            ```
            "#,
            since: Some(Since::Forever),
            keywords: &[],
            def_site: None,
        });

    // Symbols.
    crate::symbols::define_math(&mut math);

    Module::new("math", math)
}

/// Trait for recognizing math elements and auto-wrapping them in equations.
pub trait Mathy {}

/// A math alignment point: `&`, `&&`.
#[elem(title = "Alignment Point", since = "forever", Mathy)]
pub struct AlignPointElem {}

impl AlignPointElem {
    /// Get the globally shared alignment point element.
    pub fn shared() -> &'static Content {
        singleton!(Content, AlignPointElem::new().pack())
    }
}

/// Forced use of a certain math class.
///
/// This is useful to treat certain symbols as if they were of a different
/// class, e.g. to make a symbol behave like a relation. The class of a symbol
/// defines the way it is laid out, including spacing around it, and how its
/// scripts are attached by default. Note that the latter can always be
/// overridden using @math.limits[`{limits}`] and @math.scripts[`{scripts}`].
///
/// = Example <example>
/// ```example
/// #let loves = math.class(
///   "relation",
///   sym.suit.heart,
/// )
///
/// $x loves y and y loves 5$
/// ```
#[elem(since = "forever", Mathy)]
pub struct ClassElem {
    /// The class to apply to the content.
    #[required]
    pub class: MathClass,

    /// The content to which the class is applied.
    #[required]
    pub body: Content,
}

/// Sets several lines as one unit within a surrounding expression.
///
/// Without a group, a linebreak in an equation starts a new line of the whole
/// equation. Inside a group, the lines and their alignment points stay
/// local, and the group sits in the surrounding line like any other
/// expression. This is useful for conditions under a sum, a system of
/// equations next to a brace, or a derivation that is part of a larger
/// formula.
///
/// = Example <example>
/// ```example
/// $ f(x) = lr(\{ group(
///     x &"if" x >= 0,
///     -x &"otherwise",
///   )) $
///
/// $ sum_(group(0 <= i <= m \ 0 < j < n)) P(i, j) $
/// ```
#[elem(since = "unreleased", keywords = ["aligned", "gathered", "substack"], Mathy)]
pub struct GroupElem {
    /// The lines to group.
    ///
    /// Lines are separated by linebreaks (`\`) and aligned at alignment
    /// points (`&`), as in a block equation. When given multiple positional
    /// arguments, each one becomes a line.
    #[required]
    #[variadic]
    #[parse(
        let lines = args.all::<Content>()?;
        if lines.is_empty() {
            bail!(args.span, "missing argument: body");
        }
        lines
    )]
    pub body: Vec<Content>,

    /// Which line of the group sits on the baseline of the surrounding
    /// expression.
    ///
    /// - `{top}`: The first line.
    /// - `{horizon}`: None of them. Instead, the group is centered on the
    ///   math axis, like a fraction.
    /// - `{bottom}`: The last line.
    ///
    /// ```example
    /// $ x = group(a \ b \ c, align: #top)
    ///   = group(a \ b \ c)
    ///   = group(a \ b \ c, align: #bottom) $
    /// ```
    #[default(VAlignment::Horizon)]
    pub align: VAlignment,
}

/// An iterator that alternates between the `Left` and `Right` values, if the
/// initial value is not `None`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LeftRightAlternator {
    None,
    Left,
    Right,
}

impl Iterator for LeftRightAlternator {
    type Item = LeftRightAlternator;

    fn next(&mut self) -> Option<Self::Item> {
        let r = Some(*self);
        match self {
            Self::None => {}
            Self::Left => *self = Self::Right,
            Self::Right => *self = Self::Left,
        }
        r
    }
}

/// Resolve a prioritized iterator over the font families for math.
///
/// If the equation has a text font, it comes right after the equation's fonts.
pub fn families(styles: StyleChain<'_>) -> impl Iterator<Item = &'_ FontFamily> + Clone {
    let text = styles.get_ref(EquationElem::text_style).iter().flat_map(|t| &t.font);
    styles
        .get_ref(TextElem::font)
        .into_iter()
        .chain(text)
        .chain(fallback_families(styles))
}

/// Resolve a prioritized iterator over the font families that may provide the
/// math constants.
///
/// Unlike [`families`], this excludes the text font.
pub fn base_families(styles: StyleChain<'_>) -> impl Iterator<Item = &'_ FontFamily> {
    styles
        .get_ref(TextElem::font)
        .into_iter()
        .chain(fallback_families(styles))
}

/// The families to fall back to for math, if fallback is enabled.
fn fallback_families(styles: StyleChain) -> std::slice::Iter<'static, FontFamily> {
    let fallbacks = singleton!(Vec<FontFamily>, {
        [
            "new computer modern math",
            "libertinus serif",
            "twitter color emoji",
            "noto color emoji",
            "apple color emoji",
            "segoe ui emoji",
        ]
        .into_iter()
        .map(FontFamily::new)
        .collect()
    });

    if styles.get(TextElem::fallback) { fallbacks.iter() } else { [].iter() }
}
