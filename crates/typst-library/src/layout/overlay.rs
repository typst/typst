use crate::foundations::{Content, elem};

/// Layers content on top of each other.
///
/// All children are laid out into the same area, starting at its top left
/// corner. The overlay is as large as its largest child, so unlike content
/// positioned with @place, every layer contributes to the size of the
/// container. Later children are drawn on top of earlier ones.
///
/// Each child is laid out with the full size of the overlay. You can thus
/// position a layer with @align or with a @place call relative to the
/// combined area.
///
/// = Example <example>
/// ```example
/// #overlay(
///   rect(width: 4cm, height: 2cm, fill: aqua),
///   align(center + horizon)[Centered],
///   place(bottom + right, dx: -4pt, dy: -4pt, circle(
///     radius: 5pt,
///     fill: red,
///   )),
/// )
/// ```
///
/// = Accessibility <accessibility>
/// Overlays do not carry any special semantics. The layers are read by
/// Assistive Technology (AT) in the order in which they have been passed to
/// this function, which is also the order in which they are drawn.
#[elem(since = "unreleased", keywords = ["layer", "z-stack", "z-order"])]
pub struct OverlayElem {
    /// The layers, from bottom to top.
    ///
    /// ```example
    /// #overlay(
    ///   square(size: 30pt, fill: green),
    ///   pad(left: 10pt, top: 10pt, square(size: 30pt, fill: blue)),
    /// )
    /// #overlay(
    ///   pad(left: 10pt, top: 10pt, square(size: 30pt, fill: blue)),
    ///   square(size: 30pt, fill: green),
    /// )
    /// ```
    #[variadic]
    pub children: Vec<Content>,
}
