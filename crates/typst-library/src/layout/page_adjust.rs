use crate::diag::bail;
use crate::foundations::{Content, Dict, Smart, Value, cast, elem};
use crate::layout::{Length, Rel};
use crate::model::Numbering;
use crate::visualize::Paint;

/// Changes the current page without a page break.
///
/// A @page set rule always starts a new page. To change a single page in the
/// middle of the text, call `page.this` instead. It changes the page on which
/// it is called, while the text flows on without interruption. A typical use
/// is to hide the header on the first page of a chapter.
///
/// Arguments that are not given keep the page's value. Only properties that
/// keep the width of the text area can change this way: the header, the
/// footer, the numbering, the fill, the background, the foreground, and the
/// top and bottom margins.
///
/// ```example
/// >>> #set page(width: 160pt, height: 120pt)
/// #set page(
///   header: [_Typst Academy_],
///   numbering: "1",
/// )
///
/// = Introduction
/// #page.this(header: none, numbering: none)
/// #lorem(30)
/// ```
///
/// The call must be at the top level of the document, not inside a container
/// like @block or @columns. Call it between paragraphs: in the middle of a
/// paragraph, it ends the paragraph. Several calls on the same page apply in
/// the order in which they appear.
///
/// A call that would move itself to another page, for example because a
/// larger top margin pushes it to the next page, has no effect and produces a
/// warning.
#[elem(name = "this", title = "Current Page", since = "unreleased", Locatable)]
pub struct PageThisElem {
    /// The page's header.
    ///
    /// `{auto}` keeps the header of the page and `{none}` removes it.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 60pt)
    /// #set page(header: [Header])
    /// #page.this(header: [Special header])
    /// Some text.
    /// ```
    pub header: Smart<Option<Content>>,

    /// The page's footer.
    ///
    /// `{auto}` keeps the footer of the page and `{none}` removes it.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 60pt)
    /// #set page(numbering: "1")
    /// #page.this(footer: align(right)[Draft])
    /// Some text.
    /// ```
    pub footer: Smart<Option<Content>>,

    /// The page's numbering.
    ///
    /// The page counter keeps counting on a page without numbering.
    /// `{auto}` keeps the numbering of the page.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 60pt)
    /// #set page(numbering: "1")
    /// #page.this(numbering: "i")
    /// Some text.
    /// ```
    pub numbering: Smart<Option<Numbering>>,

    /// The page's fill.
    ///
    /// `{auto}` keeps the fill of the page.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 60pt)
    /// #page.this(fill: aqua.lighten(60%))
    /// Some text.
    /// ```
    pub fill: Smart<Option<Paint>>,

    /// The content behind the page's text.
    ///
    /// `{auto}` keeps the background of the page and `{none}` removes it.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 60pt)
    /// #page.this(background: text(40pt, gray)[Draft])
    /// Some text.
    /// ```
    pub background: Smart<Option<Content>>,

    /// The content in front of the page's text.
    ///
    /// `{auto}` keeps the foreground of the page and `{none}` removes it.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 60pt)
    /// #page.this(foreground: rotate(-10deg, text(red)[Approved]))
    /// Some text.
    /// ```
    pub foreground: Smart<Option<Content>>,

    /// The page's top and bottom margins.
    ///
    /// A dictionary with the keys `top`, `bottom`, and `y`. Margins that are
    /// not given keep their value and `{auto}` restores the default margin.
    /// The left and right margins can only change with a page break, because
    /// they change the width of the text.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 120pt)
    /// = Chapter
    /// #page.this(margin: (top: 50pt))
    /// #lorem(20)
    /// ```
    pub margin: VerticalMargins,
}

/// Changes the following pages without a page break.
///
/// Works like @page.this, but changes all pages after the one on which it is
/// called, up to the next page break. The page with the call stays as it is.
///
/// ```example
/// >>> #set page(width: 160pt, height: 90pt)
/// #set page(header: [Typst Academy])
/// #page.next(header: [_Continued_])
/// #lorem(40)
/// ```
#[elem(name = "next", title = "Next Pages", since = "unreleased", Locatable)]
pub struct PageNextElem {
    /// The header of the following pages.
    ///
    /// `{auto}` keeps the header and `{none}` removes it.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 70pt)
    /// #page.next(header: [Later])
    /// #lorem(20)
    /// ```
    pub header: Smart<Option<Content>>,

    /// The footer of the following pages.
    ///
    /// `{auto}` keeps the footer and `{none}` removes it.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 70pt)
    /// #page.next(footer: [Later])
    /// #lorem(20)
    /// ```
    pub footer: Smart<Option<Content>>,

    /// The numbering of the following pages.
    ///
    /// `{auto}` keeps the numbering.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 70pt)
    /// #page.next(numbering: "1")
    /// #lorem(20)
    /// ```
    pub numbering: Smart<Option<Numbering>>,

    /// The fill of the following pages.
    ///
    /// `{auto}` keeps the fill.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 70pt)
    /// #page.next(fill: aqua.lighten(60%))
    /// #lorem(20)
    /// ```
    pub fill: Smart<Option<Paint>>,

    /// The background of the following pages.
    ///
    /// `{auto}` keeps the background and `{none}` removes it.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 70pt)
    /// #page.next(background: text(40pt, gray)[Draft])
    /// #lorem(20)
    /// ```
    pub background: Smart<Option<Content>>,

    /// The foreground of the following pages.
    ///
    /// `{auto}` keeps the foreground and `{none}` removes it.
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 70pt)
    /// #page.next(foreground: text(red)[Approved])
    /// #lorem(20)
    /// ```
    pub foreground: Smart<Option<Content>>,

    /// The top and bottom margins of the following pages.
    ///
    /// Takes the same values as @page.this.margin[`page.this`].
    ///
    /// ```example
    /// >>> #set page(width: 160pt, height: 70pt)
    /// #page.next(margin: (top: 10pt))
    /// #lorem(20)
    /// ```
    pub margin: VerticalMargins,
}

/// The top and bottom margins that @page.this and @page.next change.
///
/// A margin of `{none}` keeps the page's margin.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VerticalMargins {
    pub top: Option<Smart<Rel<Length>>>,
    pub bottom: Option<Smart<Rel<Length>>>,
}

cast! {
    VerticalMargins,
    self => {
        let mut dict = Dict::new();
        if let Some(top) = self.top {
            dict.insert("top".into(), top.into_value());
        }
        if let Some(bottom) = self.bottom {
            dict.insert("bottom".into(), bottom.into_value());
        }
        dict.into_value()
    },
    v: Dict => {
        let mut dict = v;
        for key in ["left", "right", "x", "inside", "outside", "rest"] {
            if dict.contains(key) {
                bail!(
                    "the `{key}` margin cannot change without a page break";
                    hint: "use a `page` set rule to change it from the next page on";
                );
            }
        }
        let mut take = |key| dict.take(key).ok().map(Value::cast).transpose();
        let y = take("y")?;
        let top = take("top")?.or(y);
        let bottom = take("bottom")?.or(y);
        dict.finish(&["top", "bottom", "y"])?;
        Self { top, bottom }
    },
}
