use std::num::NonZeroUsize;

use crate::foundations::{Content, elem};
use crate::layout::{Em, Length};

/// A large initial letter that sinks into the first lines of its paragraph.
///
/// The drop cap is scaled so that its top lines up with the top edge of the
/// paragraph's first line and its bottom with the baseline of the line given
/// by `lines`. These lines are indented to make room for it. The scale is
/// computed from the paragraph's text edges and its
/// @par.leading[leading], so lines that are taller than plain text (for
/// example, because they contain an inline equation) do not move the drop
/// cap's bottom.
///
/// = Example <example>
/// ```example
/// #set par(justify: true)
/// #drop-cap[O]nce upon a time, there
/// was a paragraph that started with
/// a large initial letter. It sank
/// three lines deep into the text,
/// and the text made room for it.
/// ```
///
/// = Styling <styling>
/// The drop cap's body keeps the styles of its surroundings, so you can style
/// it like any other text. A show-set rule styles all drop caps at once.
///
/// ```example
/// #show drop-cap: set text(
///   fill: eastern,
///   weight: "bold",
/// )
///
/// #drop-cap(lines: 2)[W]hen the
/// drop cap spans just two lines,
/// it is smaller, but the text
/// still flows around it.
/// ```
///
/// = Placement <placement>
/// A drop cap must be the first thing in its paragraph. Anywhere else, it is
/// laid out like normal text and Typst emits a warning. The same happens when
/// the drop cap appears in inline content that is not a paragraph, such as
/// the body of a @box[box].
///
/// If the paragraph has fewer lines than the drop cap spans, the drop cap
/// extends below the paragraph and the content that follows makes room for
/// it, just like the paragraph's own lines.
///
/// ```example
/// #drop-cap[A] short paragraph.
///
/// The next paragraph flows
/// around the rest of the drop cap.
/// ```
///
/// The drop cap replaces the paragraph's
/// @par.first-line-indent[first-line indent], while a
/// @par.hanging-indent[hanging indent] applies to the lines after the drop
/// cap.
///
/// = HTML export <html>
/// In HTML export, a drop cap becomes a `<span>` with the CSS property
/// `initial-letter`. Browsers that support this property render it much like
/// Typst does.
#[elem(since = "unreleased", keywords = ["initial", "lettrine", "versal"])]
pub struct DropCapElem {
    /// How many lines the drop cap spans.
    ///
    /// ```example
    /// #drop-cap(lines: 4)[T]he initial
    /// letter now reaches down to the
    /// baseline of the fourth line,
    /// and the first four lines leave
    /// room for it. The fifth line
    /// starts at the left edge again.
    /// ```
    #[default(NonZeroUsize::new(3).unwrap())]
    pub lines: NonZeroUsize,

    /// The space between the drop cap and the text next to it.
    ///
    /// ```example
    /// #drop-cap(gap: 0pt)[A]ll lines
    /// next to the drop cap start right
    /// after it. A larger gap moves
    /// them further away.
    /// ```
    #[default(Em::new(0.3).into())]
    pub gap: Length,

    /// The initial letter or letters.
    #[required]
    pub body: Content,
}
