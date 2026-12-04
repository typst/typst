use typst_library::foundations::{Content, Resolve, Smart, StyleChain};
use typst_library::introspection::Location;
use typst_library::layout::{
    Abs, Axes, Frame, Length, PageNextElem, PageThisElem, Regions, Rel, Sides, Size,
    VerticalMargins,
};
use typst_library::model::Numbering;
use typst_library::routines::Pair;
use typst_library::visualize::Paint;
use typst_syntax::Span;

use crate::find::find_in_frame;

/// The properties of a page that `page.this` and `page.next` can change.
#[derive(Clone)]
pub struct PageProps {
    pub header: Smart<Option<Content>>,
    pub footer: Smart<Option<Content>>,
    pub numbering: Option<Numbering>,
    pub fill: Smart<Option<Paint>>,
    pub background: Option<Content>,
    pub foreground: Option<Content>,
    pub margin: Sides<Abs>,
}

/// A `page.this` or `page.next` call in a page run.
pub struct Adjustment {
    pub location: Location,
    pub span: Span,
    /// Whether the call changes the pages after its own page instead of its
    /// own page.
    next: bool,
    header: Smart<Option<Content>>,
    footer: Smart<Option<Content>>,
    numbering: Smart<Option<Numbering>>,
    fill: Smart<Option<Paint>>,
    background: Smart<Option<Content>>,
    foreground: Smart<Option<Content>>,
    top: Option<Abs>,
    bottom: Option<Abs>,
}

impl Adjustment {
    /// Applies the adjustment to the properties of a page.
    fn apply(&self, props: &mut PageProps) {
        if let Smart::Custom(header) = &self.header {
            props.header = Smart::Custom(header.clone());
        }
        if let Smart::Custom(footer) = &self.footer {
            props.footer = Smart::Custom(footer.clone());
        }
        if let Smart::Custom(numbering) = &self.numbering {
            props.numbering = numbering.clone();
        }
        if let Smart::Custom(fill) = &self.fill {
            props.fill = Smart::Custom(fill.clone());
        }
        if let Smart::Custom(background) = &self.background {
            props.background = background.clone();
        }
        if let Smart::Custom(foreground) = &self.foreground {
            props.foreground = foreground.clone();
        }
        if let Some(top) = self.top {
            props.margin.top = top;
        }
        if let Some(bottom) = self.bottom {
            props.margin.bottom = bottom;
        }
    }
}

/// Collects the `page.this` and `page.next` calls of a page run.
///
/// `default` is the default margin and `height` the height of the page,
/// which relative margins refer to.
pub fn collect_adjustments(
    children: &[Pair],
    default: Rel<Length>,
    height: Abs,
) -> Vec<Adjustment> {
    let margin = |margins: VerticalMargins, styles: StyleChain| {
        let resolve = |side: Option<Smart<Rel<Length>>>| {
            side.map(|side| side.unwrap_or(default).resolve(styles).relative_to(height))
        };
        (resolve(margins.top), resolve(margins.bottom))
    };

    // Both elements have the same fields.
    macro_rules! adjustment {
        ($elem:expr, $styles:expr, $next:expr) => {{
            let (top, bottom) = margin($elem.margin.get($styles), $styles);
            Adjustment {
                location: $elem.location().unwrap(),
                span: $elem.span(),
                next: $next,
                header: $elem.header.get_cloned($styles),
                footer: $elem.footer.get_cloned($styles),
                numbering: $elem.numbering.get_cloned($styles),
                fill: $elem.fill.get_cloned($styles),
                background: $elem.background.get_cloned($styles),
                foreground: $elem.foreground.get_cloned($styles),
                top,
                bottom,
            }
        }};
    }

    children
        .iter()
        .filter_map(|&(child, styles)| {
            if let Some(elem) = child.to_packed::<PageThisElem>() {
                return Some(adjustment!(elem, styles, false));
            }
            let elem = child.to_packed::<PageNextElem>()?;
            Some(adjustment!(elem, styles, true))
        })
        .collect()
}

/// The properties of the pages of a run.
pub struct Plan {
    /// The properties of the first pages.
    pages: Vec<PageProps>,
    /// The properties of all pages after `pages`.
    rest: PageProps,
    /// The heights of the text areas of `pages`.
    heights: Vec<Abs>,
    /// The height of the text areas of all pages after `pages`.
    rest_height: Abs,
}

impl Plan {
    /// Determines the properties of each page, given the index of the page on
    /// which each adjustment's call was found.
    ///
    /// A page takes the `page.next` calls on earlier pages in the order of the
    /// document, then the `page.this` calls on the page itself.
    pub fn new(
        base: &PageProps,
        adjustments: &[Adjustment],
        found: &[Option<usize>],
        page_height: Abs,
    ) -> Self {
        // With `None`, computes the properties of all pages after the last
        // page with a call.
        let props = |index: Option<usize>| {
            let mut props = base.clone();
            for (adjustment, &page) in adjustments.iter().zip(found) {
                let before = page.is_some_and(|page| index.is_none_or(|i| page < i));
                if adjustment.next && before {
                    adjustment.apply(&mut props);
                }
            }
            for (adjustment, &page) in adjustments.iter().zip(found) {
                if !adjustment.next && page.is_some() && page == index {
                    adjustment.apply(&mut props);
                }
            }
            props
        };

        let height = |props: &PageProps| page_height - props.margin.sum_by_axis().y;
        let count = found.iter().flatten().max().map_or(0, |&max| max + 2);
        let pages: Vec<_> = (0..count).map(|i| props(Some(i))).collect();
        let rest = props(None);
        let rest_height = height(&rest);

        // The flow fills every region of the backlog, so it must not end with
        // pages that do not differ from the rest.
        let mut heights: Vec<_> = pages.iter().map(height).collect();
        while heights.last() == Some(&rest_height) {
            heights.pop();
        }

        Self { pages, rest, heights, rest_height }
    }

    /// The properties of the page with the given index.
    pub fn page(&self, index: usize) -> &PageProps {
        self.pages.get(index).unwrap_or(&self.rest)
    }

    /// The regions for the text areas of the pages.
    pub fn regions(&self, width: Abs, expand: Axes<bool>) -> Regions<'_> {
        let first = self.heights.first().copied().unwrap_or(self.rest_height);
        Regions {
            size: Size::new(width, first),
            full: first,
            backlog: self.heights.get(1..).unwrap_or(&[]),
            last: Some(self.rest_height),
            expand,
        }
    }
}

/// Finds the index of the page on which each adjustment's call is.
pub fn locate(adjustments: &[Adjustment], pages: &[Frame]) -> Vec<Option<usize>> {
    let mut found = vec![None; adjustments.len()];
    for (index, frame) in pages.iter().enumerate() {
        let this = find_in_frame::<PageThisElem>(frame)
            .into_iter()
            .map(|(_, e)| e.location());
        let next = find_in_frame::<PageNextElem>(frame)
            .into_iter()
            .map(|(_, e)| e.location());
        for location in this.chain(next).flatten() {
            if let Some(i) = adjustments.iter().position(|a| a.location == location) {
                found[i] = Some(index);
            }
        }
    }
    found
}
