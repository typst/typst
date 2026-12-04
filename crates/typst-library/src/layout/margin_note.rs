use crate::diag::bail;
use crate::foundations::{Content, Smart, cast, elem};
use crate::layout::{Alignment, Em, Length};

/// A note in the page margin.
///
/// The note appears in the margin next to the line in which `margin-note` is
/// called. In the text itself, the call leaves no trace. When several notes on
/// one side of a page would overlap, the later ones move down. A note that
/// does not fit on its page anymore produces a warning.
///
/// = Example <example>
/// ```example
/// >>> #set page(width: 220pt, height: 120pt)
/// #set page(margin: (right: 80pt))
/// #set par(justify: true)
///
/// Typst is a markup-based typesetting
/// system.#margin-note[Invented in Berlin.]
/// It is designed to be as powerful as
/// LaTeX#margin-note[A typesetting system
/// from 1984.] while being much easier
/// to learn and use.
/// ```
///
/// The note is laid out with the width of its margin, reduced by the
/// @margin-note.gap[`gap`]. Like footnote entries, notes are styled by the
/// styles that apply to the whole page and not by the styles where
/// `margin-note` is called. To style all notes, wrap them in a function:
///
/// ```example
/// >>> #set page(width: 220pt, height: 80pt)
/// #set page(margin: (right: 80pt))
/// #let note(body) = margin-note(
///   text(size: 0.8em, fill: blue, body),
/// )
///
/// A remark in blue.#note[Small and blue.]
/// ```
///
/// Margin notes are only shown in paged export and only for text that flows
/// in the page body.
///
/// = Accessibility <accessibility>
/// Assistive Technology (AT) reads the note at the point in the text where it
/// is called.
#[elem(since = "unreleased", keywords = ["sidenote", "marginalia"], Locatable, Tagged)]
pub struct MarginNoteElem {
    /// The margin in which the note appears.
    ///
    /// With `{auto}`, notes go into the outside margin if the page has
    /// @page.margin[two-sided margins] and into the margin at the end of the
    /// text direction otherwise. That is the right margin for left-to-right
    /// text.
    ///
    /// The values `{"inside"}` and `{"outside"}` follow the page's
    /// @page.binding[binding] and alternate between pages.
    ///
    /// ```example
    /// >>> #set page(width: 220pt, height: 60pt)
    /// #set page(margin: (x: 70pt))
    /// Left#margin-note(side: left)[On the left.]
    /// and right.#margin-note[On the right.]
    /// ```
    pub side: Smart<MarginNoteSide>,

    /// The vertical displacement of the note.
    ///
    /// Without displacement, the first line of the note sits on the baseline
    /// of the line in which the note is called.
    ///
    /// ```example
    /// >>> #set page(width: 220pt, height: 60pt)
    /// #set page(margin: (right: 80pt))
    /// Lower#margin-note(dy: 1em)[One line lower.]
    /// ```
    pub dy: Length,

    /// The space between the note and the text area.
    ///
    /// ```example
    /// >>> #set page(width: 220pt, height: 50pt)
    /// #set page(margin: (right: 80pt))
    /// Far away.#margin-note(gap: 20pt)[A note.]
    /// ```
    #[default(Em::new(1.0).into())]
    pub gap: Length,

    /// The content of the note.
    #[required]
    pub body: Content,
}

/// In which page margin a margin note appears.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MarginNoteSide {
    Left,
    Right,
    Inside,
    Outside,
}

cast! {
    MarginNoteSide,
    self => match self {
        Self::Left => Alignment::LEFT.into_value(),
        Self::Right => Alignment::RIGHT.into_value(),
        Self::Inside => "inside".into_value(),
        Self::Outside => "outside".into_value(),
    },
    v: Alignment => match v {
        Alignment::LEFT => Self::Left,
        Alignment::RIGHT => Self::Right,
        _ => bail!("must be `left`, `right`, `\"inside\"`, or `\"outside\"`"),
    },
    /// The margin at the page's binding.
    "inside" => Self::Inside,
    /// The margin opposite of the page's binding.
    "outside" => Self::Outside,
}

impl MarginNoteSide {
    /// Whether a note on this side is in the left margin of a page.
    ///
    /// `swap` is true when the page's inside margin is on its right.
    pub fn is_left(self, swap: bool) -> bool {
        match self {
            Self::Left => true,
            Self::Right => false,
            Self::Inside => !swap,
            Self::Outside => swap,
        }
    }
}
