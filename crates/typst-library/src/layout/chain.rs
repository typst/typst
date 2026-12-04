use crate::diag::{SourceResult, bail};
use crate::engine::Engine;
use crate::foundations::{
    Content, Packed, Resolve, Smart, Str, StyleChain, Styles, Synthesize, elem, scope,
};
use crate::layout::{Length, Size};

/// Flows content through a chain of separately placed slots.
///
/// A chain holds content that does not appear where the chain is written.
/// Instead, the content fills the chain's @chain.slot[slots] one after
/// another, like linked text frames in desktop publishing software. Slots are
/// filled in the order in which they appear in the document. Each slot is a
/// fixed-size block that can be positioned anywhere, for example with
/// @place, and may sit on a different page than the chain itself.
///
/// The content of a chain is styled as if it was laid out where the chain is
/// written: set and show rules that are active at the chain apply to it, those
/// active at a slot do not. A @colbreak in the content moves the rest of it to
/// the next slot.
///
/// In HTML export, the content of a chain stays where the chain is written and
/// its slots show nothing.
///
/// = Example <example>
/// ```example
/// #set page(height: 130pt)
/// #set par(justify: true)
///
/// #chain("story")[
///   = A Story
///   #lorem(24)
/// ]
///
/// #place(top + left, chain.slot(
///   "story", width: 3.4cm, height: 3cm,
/// ))
/// #place(bottom + right, chain.slot(
///   "story", width: 3.4cm, height: 2cm,
/// ))
/// ```
///
/// = Limitations <limitations>
/// If the content does not fit into all slots of the chain, the rest of it is
/// not shown and Typst emits a warning. Add another slot or enlarge the
/// existing ones to show all of it.
///
/// Slots may differ in width. A paragraph that continues in a slot of a
/// different width is broken into lines anew for it. A breakable block, like
/// a list, keeps the width of the slot it starts in.
#[elem(scope, since = "unreleased", Locatable, Synthesize)]
pub struct ChainElem {
    /// The name of the chain. Slots refer to the chain by this name, so it
    /// must be unique in the document.
    #[required]
    pub name: Str,

    /// The content that flows through the chain's slots.
    #[required]
    pub body: Content,

    /// The styles active where the chain is written, which the body is laid
    /// out with.
    #[internal]
    #[synthesized]
    pub styles: Styles,
}

#[scope]
impl ChainElem {
    #[elem]
    type ChainSlot;
}

impl Synthesize for Packed<ChainElem> {
    fn synthesize(&mut self, _: &mut Engine, styles: StyleChain) -> SourceResult<()> {
        self.styles = Some(styles.to_map());
        Ok(())
    }
}

/// A fixed-size area that shows part of a @chain[chain's] content.
///
/// The slots of a chain are filled in the order in which they appear in the
/// document: The first slot shows the beginning of the chain's content, the
/// next slot continues where the first one stopped, and so on. A slot is a
/// block with exactly the given size. It is typically positioned with
/// @place, but can be used anywhere a block can.
///
/// ```example
/// #set page(height: 120pt)
/// #set chain.slot(width: 2.5cm)
///
/// #chain("note")[#lorem(18)]
///
/// #grid(
///   columns: 2,
///   gutter: 1cm,
///   chain.slot("note", height: 3.5cm),
///   rect(chain.slot("note", height: 2cm)),
/// )
/// ```
#[elem(name = "slot", title = "Chain Slot", since = "unreleased", Locatable, Synthesize)]
pub struct ChainSlot {
    /// The name of the chain whose content the slot shows.
    #[required]
    pub name: Str,

    /// The width of the slot.
    ///
    /// Slots of the same chain may have different widths. As the width of
    /// one slot affects how the content is distributed across all of them,
    /// it must be an absolute length.
    ///
    /// ```example
    /// #set page(height: 110pt)
    /// #set chain.slot(height: 1.3cm)
    /// #chain("text")[#lorem(16)]
    /// #chain.slot("text", width: 6cm)
    /// #chain.slot("text", width: 3cm)
    /// ```
    pub width: Smart<Length>,

    /// The height of the slot.
    ///
    /// Like the width, the height must be an absolute length. Slots of the
    /// same chain may have different heights.
    ///
    /// ```example
    /// #set page(height: 140pt)
    /// #set chain.slot(width: 2.5cm)
    /// #chain("tall")[#lorem(20)]
    /// #stack(
    ///   dir: ltr,
    ///   spacing: 8pt,
    ///   chain.slot("tall", height: 4cm),
    ///   chain.slot("tall", height: 2cm),
    /// )
    /// ```
    pub height: Smart<Length>,

    /// The resolved size of the slot, which other slots of the chain read to
    /// distribute the content.
    #[internal]
    #[synthesized]
    pub size: Size,
}

impl Synthesize for Packed<ChainSlot> {
    fn synthesize(&mut self, _: &mut Engine, styles: StyleChain) -> SourceResult<()> {
        let span = self.span();
        let resolve = |length: Smart<Length>, what: &str| match length {
            Smart::Custom(length) => Ok(length.resolve(styles)),
            Smart::Auto => bail!(
                span, "chain slot needs a {what}";
                hint: "pass `{what}` to `chain.slot` or set it with `#set chain.slot({what}: ..)`";
            ),
        };
        let width = resolve(self.width.get(styles), "width")?;
        let height = resolve(self.height.get(styles), "height")?;
        self.size = Some(Size::new(width, height));
        Ok(())
    }
}
