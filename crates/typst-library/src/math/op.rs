use ecow::EcoString;
use unicode_math_class::MathClass;

use crate::foundations::{Content, NativeElement, Scope, SymbolElem, elem};
use crate::layout::HElem;
use crate::math::{ClassElem, Mathy, THIN, upright};
use crate::text::TextElem;

/// A text operator in an equation.
///
/// = Example <example>
/// ```example
/// $ tan x = (sin x)/(cos x) $
/// $ op("custom",
///      limits: #true)_(n->oo) n $
/// ```
///
/// = #short-or-long[Predefined][Predefined Operators] <predefined>
/// Typst predefines the operators `arccos`, `arcsin`, `arctan`, `arg`,
/// `argmax`, `argmin`, `cos`, `cosh`, `cot`, `coth`, `csc`, `csch`, `ctg`,
/// `deg`, `det`, `dim`, `exp`, `gcd`, `lcm`, `hom`, `id`, `im`, `inf`, `ker`,
/// `lg`, `lim`, `liminf`, `limsup`, `ln`, `log`, `max`, `min`, `mod`, `Pr`,
/// `sec`, `sech`, `sgn`, `sin`, `sinc`, `sinh`, `span`, `sup`, `tan`, `tanh`,
/// `tg` and `tr`.
///
/// ```example
/// $ argmin_(x in RR) f(x) quad sgn(x) quad span(v_1, v_2) $
/// ```
#[elem(title = "Text Operator", since = "forever", Mathy)]
pub struct OpElem {
    /// The operator's text.
    #[required]
    pub text: Content,

    /// Whether the operator should show attachments as limits in display mode.
    #[default(false)]
    pub limits: bool,
}

macro_rules! ops {
    ($($name:ident $(: $value:literal)? $(($tts:tt))?),* $(,)?) => {
        pub(super) fn define(math: &mut Scope) {
            $({
                let operator = EcoString::from(ops!(@name $name $(: $value)?));
                math.define(
                    stringify!($name),
                    // Latex also uses their equivalent of `TextElem` here.
                    OpElem::new(TextElem::new(operator).into())
                        .with_limits(ops!(@limit $($tts)*))
                        .pack()
                );
            })*

            let dif = |d| {
                HElem::new(THIN.into()).with_weak(true).pack()
                    + ClassElem::new(MathClass::Unary, upright(SymbolElem::packed(d))).pack()
            };
            math.define("dif", dif('d'));
            math.define("Dif", dif('D'));
        }
    };
    (@name $name:ident) => { stringify!($name) };
    (@name $name:ident: $value:literal) => { $value };
    (@limit limits) => { true };
    (@limit) => { false };
}

ops! {
    arccos,
    arcsin,
    arctan,
    arg,
    argmax: "arg max" (limits),
    argmin: "arg min" (limits),
    cos,
    cosh,
    cot,
    coth,
    csc,
    csch,
    ctg,
    deg,
    det (limits),
    dim,
    exp,
    gcd (limits),
    lcm (limits),
    hom,
    id,
    im,
    inf (limits),
    ker,
    lg,
    lim (limits),
    liminf: "lim inf" (limits),
    limsup: "lim sup" (limits),
    ln,
    log,
    max (limits),
    min (limits),
    mod,
    Pr (limits),
    sec,
    sech,
    sgn,
    sin,
    sinc,
    sinh,
    span,
    sup (limits),
    tan,
    tanh,
    tg,
    tr,
}
