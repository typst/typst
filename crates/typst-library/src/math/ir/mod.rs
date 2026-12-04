//! Intermediate representation for math.

mod item;
mod multiline;
mod process;
mod resolve;

pub use self::item::*;
pub use self::multiline::AlignedRow;

use self::resolve::MathResolver;
use crate::diag::SourceResult;
use crate::engine::Engine;
use crate::foundations::{Packed, StyleChain};
use crate::introspection::Locator;
use crate::math::{EquationElem, EquationLineInfo};
use crate::routines::Arenas;

/// An equation's body resolved into a [`MathItem`].
#[derive(Debug)]
pub struct ResolvedEquation<'a> {
    /// The resolved body.
    pub item: MathItem<'a>,
    /// The settings of each line of a block-level equation, in order. Has one
    /// entry per row if the item is multiline and a single entry otherwise.
    /// Empty for inline equations.
    pub lines: Vec<EquationLineInfo>,
}

/// Resolves an equation's body into a [`MathItem`].
///
/// The returned `MathItem` has the same lifetime as the provided arenas.
#[typst_macros::time(name = "math ir creation")]
pub fn resolve_equation<'a>(
    elem: &'a Packed<EquationElem>,
    engine: &mut Engine,
    locator: Locator<'a>,
    arenas: &'a Arenas,
    styles: StyleChain<'a>,
) -> SourceResult<ResolvedEquation<'a>> {
    let mut context = MathResolver::new(engine, locator, arenas);
    context.resolve_equation_body(&elem.body, styles, elem.block.get(styles))
}
