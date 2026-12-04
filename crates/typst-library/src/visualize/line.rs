use crate::foundations::elem;
use crate::layout::{Abs, Angle, Axes, Length, Rel};
use crate::visualize::{Marks, Stroke};

/// A line from one point to another.
///
/// = Example <example>
/// ```example
/// #set page(height: 100pt)
///
/// #line(length: 100%)
/// #line(end: (50%, 50%))
/// #line(
///   length: 4cm,
///   stroke: 2pt + maroon,
/// )
/// ```
#[elem(since = "forever")]
pub struct LineElem {
    /// The start point of the line.
    ///
    /// Must be an array of exactly two relative lengths.
    pub start: Axes<Rel<Length>>,

    /// The point where the line ends.
    pub end: Option<Axes<Rel<Length>>>,

    /// The line's length. This is only respected if `end` is `{none}`.
    #[default(Abs::pt(30.0).into())]
    pub length: Rel<Length>,

    /// The angle at which the line points away from the origin. This is only
    /// respected if `end` is `{none}`.
    pub angle: Angle,

    /// How to @stroke[stroke] the line.
    ///
    /// ```example
    /// #set line(length: 100%)
    /// #stack(
    ///   spacing: 1em,
    ///   line(stroke: 2pt + red),
    ///   line(stroke: (paint: blue, thickness: 4pt, cap: "round")),
    ///   line(stroke: (paint: blue, thickness: 1pt, dash: "dashed")),
    ///   line(stroke: (paint: blue, thickness: 1pt, dash: ("dot", 2pt, 4pt, 2pt))),
    /// )
    /// ```
    #[fold]
    pub stroke: Stroke,

    /// Marks, such as arrow heads, to draw at the ends of the line.
    ///
    /// Takes a dictionary with the keys `start` and `end`, each of which is
    /// optional. A mark is either `{none}`, the name of a mark, or a dictionary
    /// with the mark's name as `kind` and a ratio as `scale` to make the mark
    /// larger or smaller.
    ///
    /// These marks are available:
    /// - `{"arrow"}`: An open arrow head.
    /// - `{"stealth"}`: A filled arrow head with a notched back.
    /// - `{"triangle"}`: A filled triangular arrow head.
    /// - `{"bar"}`: A bar across the line, centered on the end point.
    /// - `{"circle"}`: A filled circle, centered on the end point.
    ///
    /// Arrow heads point away from the line and end exactly at its end point,
    /// so the line is shortened to not poke through them. Marks take the
    /// paint of the stroke and grow with its thickness. They are always drawn
    /// solid, even when the stroke is dashed. Like the stroke itself, marks do
    /// not take up space in the layout.
    ///
    /// ```example
    /// #set line(length: 100%)
    /// #stack(
    ///   spacing: 1em,
    ///   line(marks: (end: "arrow")),
    ///   line(marks: (start: "bar", end: "stealth")),
    ///   line(
    ///     stroke: (paint: blue, thickness: 1pt, dash: "dashed"),
    ///     marks: (start: "circle", end: "triangle"),
    ///   ),
    ///   line(
    ///     stroke: 2pt + gradient.linear(red, blue),
    ///     marks: (end: (kind: "stealth", scale: 70%)),
    ///   ),
    /// )
    /// ```
    pub marks: Marks,
}
