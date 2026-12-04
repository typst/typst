use std::str::FromStr;

use comemo::{Track, Tracked};
use ecow::eco_format;
use smallvec::{SmallVec, smallvec};
use typst_syntax::Span;

use crate::diag::{SourceDiagnostic, SourceResult, bail, warning};
use crate::engine::Engine;
use crate::foundations::{
    Args, Construct, Content, Context, NativeElement, Packed, Selector, ShowFn, Smart,
    StyleChain, Styles, Synthesize, cast, elem, scope,
};
use crate::introspection::{History, Introspect, Introspector, Location};
use crate::layout::{Alignment, Em, HAlignment, Length};
use crate::model::{
    ListItemLike, ListLike, Numbering, NumberingPattern, Refable, Supplement,
};

/// A numbered list.
///
/// Displays a sequence of items vertically and numbers them consecutively.
///
/// = Example <example>
/// ```example
/// Automatically numbered:
/// + Preparations
/// + Analysis
/// + Conclusions
///
/// Manually numbered:
/// 2. What is the first step?
/// 5. I am confused.
/// +  Moving on ...
///
/// Multiple lines:
/// + This enum item has multiple
///   lines because the next line
///   is indented.
///
/// Function call.
/// #enum[First][Second]
/// ```
///
/// You can easily switch all your enumerations to a different numbering style
/// with a set rule.
///
/// ```example
/// #set enum(numbering: "a)")
///
/// + Starting off ...
/// + Don't forget step two
/// ```
///
/// You can also use @enum.item to programmatically customize the number of each
/// item in the enumeration:
///
/// ```example
/// #enum(
///   enum.item(1)[First step],
///   enum.item(5)[Fifth step],
///   enum.item(10)[Tenth step]
/// )
/// ```
///
/// To continue the numbering of an earlier enumeration after some other
/// content, set @enum.resume[`resume`] to `{true}`.
///
/// = Referencing items <referencing-items>
/// To reference an item, attach a @label[label] to it, for example at the end
/// of its first line. The reference then shows the item's number. For a nested
/// item, it shows the numbers of the parent items, too. With the
/// @enum.supplement[`supplement`], you can put a word in front of the number.
///
/// ```example
/// #set enum(supplement: [Step])
///
/// + Weigh the flour <weigh>
/// + Knead the dough
///   + Fold it in half <fold>
///   + Press it flat
///
/// Repeat @fold until the dough
/// is smooth. You may skip @weigh.
/// ```
///
/// = Syntax <syntax>
/// This functions also has dedicated syntax:
///
/// - Starting a line with a plus sign creates an automatically numbered
///   enumeration item.
/// - Starting a line with a number followed by a dot creates an explicitly
///   numbered enumeration item.
///
/// Enumeration items can contain multiple paragraphs and other block-level
/// content. All content that is indented more than an item's marker becomes
/// part of that item.
#[elem(scope, title = "Numbered List", since = "forever", Locatable, Synthesize, Tagged)]
pub struct EnumElem {
    /// Defines the default @enum.spacing[spacing] of the enumeration. If it is
    /// `{false}`, the items are spaced apart with
    /// @par.spacing[paragraph spacing]. If it is `{true}`, they use
    /// @par.leading[paragraph leading] instead. This makes the list more
    /// compact, which can look better if the items are short.
    ///
    /// In markup mode, the value of this parameter is determined based on
    /// whether items are separated with a blank line. If items directly follow
    /// each other, this is set to `{true}`; if items are separated by a blank
    /// line, this is set to `{false}`. The markup-defined tightness cannot be
    /// overridden with set rules.
    ///
    /// ```example
    /// + If an enum has a lot of text, and
    ///   maybe other inline content, it
    ///   should not be tight anymore.
    ///
    /// + To make an enum wide, simply
    ///   insert a blank line between the
    ///   items.
    /// ```
    #[default(true)]
    pub tight: bool,

    /// How to number the enumeration. Accepts a
    /// @numbering[numbering pattern or function].
    ///
    /// If the numbering pattern contains multiple counting symbols, they apply
    /// to nested enums. If given a function, the function receives one argument
    /// if `full` is `{false}` and multiple arguments if `full` is `{true}`.
    ///
    /// Unless `full` is `{true}`, every level of a pattern ends with the
    /// pattern's suffix. In a pattern with braced counting symbols, each level
    /// instead ends with the text up to the next counting symbol. With
    /// `{"{1}.{a})"}`, top-level items are numbered `1.` and nested items `a)`.
    ///
    /// ```example
    /// #set enum(numbering: "{1}.{a})")
    /// + Braced
    ///   + Nested
    ///   + Items
    /// + Pattern
    /// ```
    ///
    /// ```example
    /// #set enum(numbering: "1.a)")
    /// + Different
    /// + Numbering
    ///   + Nested
    ///   + Items
    /// + Style
    ///
    /// #set enum(numbering: n => super[#n])
    /// + Superscript
    /// + Numbering!
    /// ```
    #[default(Numbering::Pattern(NumberingPattern::from_str("1.").unwrap()))]
    pub numbering: Numbering,

    /// Which number to start the enumeration with.
    ///
    /// ```example
    /// #enum(
    ///   start: 3,
    ///   [Skipping],
    ///   [Ahead],
    /// )
    /// ```
    pub start: Smart<u64>,

    /// Whether to continue the numbering of the previous enumeration.
    ///
    /// When enabled, the enumeration picks up where the closest preceding
    /// enumeration on the same nesting level left off, even if other content
    /// comes in between. An explicit @enum.start[`start`] takes precedence. If
    /// there is no preceding enumeration, numbering starts as usual.
    ///
    /// ```example
    /// + Preheat the oven
    /// + Grease the pan
    ///
    /// While the oven heats up,
    /// prepare the batter.
    ///
    /// #set enum(resume: true)
    /// + Pour in the batter
    /// + Bake for 30 minutes
    /// ```
    #[default(false)]
    pub resume: bool,

    /// Whether to display the full numbering, including the numbers of all
    /// parent enumerations.
    ///
    /// ```example
    /// #set enum(numbering: "1.a)", full: true)
    /// + Cook
    ///   + Heat water
    ///   + Add ingredients
    /// + Eat
    /// ```
    #[default(false)]
    pub full: bool,

    /// Whether to reverse the numbering for this enumeration.
    ///
    /// ```example
    /// #set enum(reversed: true)
    /// + Coffee
    /// + Tea
    /// + Milk
    /// ```
    #[default(false)]
    pub reversed: bool,

    /// A supplement for references to the enumeration's items.
    ///
    /// When an item is referenced, this is added before its number. If a
    /// function is specified, it is passed the referenced item, whose
    /// `number` is set, and should return content.
    ///
    /// ```example
    /// #set enum(supplement: [Step])
    ///
    /// + Mix the ingredients <mix>
    /// + Let the dough rest
    ///
    /// Do not skip @mix.
    /// ```
    pub supplement: Option<Supplement>,

    /// The indentation of each item.
    pub indent: Length,

    /// The space between the numbering and the body of each item.
    #[default(Em::new(0.5).into())]
    pub body_indent: Length,

    /// The spacing between the items of the enumeration.
    ///
    /// If set to `{auto}`, uses paragraph @par.leading[`leading`] for tight
    /// enumerations and paragraph @par.spacing[`spacing`] for wide (non-tight)
    /// enumerations.
    pub spacing: Smart<Length>,

    /// The alignment that enum numbers should have.
    ///
    /// By default, this is set to `{end}`, which aligns enum numbers
    /// horizontally towards the end of the current text direction (in a
    /// left-to-right script, for example, this is the same as `{right}`). In
    /// addition, the lack of a vertical alignment places each number vertically
    /// just above the baseline of the item, as if it were part of its first
    /// line of text.
    ///
    /// The choice of `{end}` for horizontal alignment of enum numbers is
    /// usually preferred over `{start}`, as numbers then grow away from the
    /// text instead of towards it. This option lets you override this
    /// behaviour, however.
    ///
    /// As for vertical alignment, it can be overridden if baseline alignment is
    /// not desired. For example, an alignment of `{end + top}` would always
    /// place the marker vertically near the top of the item, whereas `{end +
    /// bottom}` would move it near the bottom.
    ///
    /// Also to note is that the @list[unordered list] possesses a similar
    /// option named `marker-align` instead, which also controls both axes of
    /// marker alignment in the exact same way as `enum` numbers.
    ///
    /// ```example
    /// #set enum(number-align: start + bottom)
    ///
    /// Here are some powers of two:
    /// 1. One
    /// 2. Two
    /// 4. Four
    /// 8. Eight
    /// 16. Sixteen
    /// 32. Thirty two
    /// ```
    #[default(Alignment::H(HAlignment::End))]
    pub number_align: Alignment,

    /// The numbered list's items.
    ///
    /// When using the enum syntax, adjacent items are automatically collected
    /// into enumerations, even through constructs like for loops.
    ///
    /// ```example
    /// #for phase in (
    ///    "Launch",
    ///    "Orbit",
    ///    "Descent",
    /// ) [+ #phase]
    /// ```
    #[variadic]
    pub children: Vec<Packed<EnumItem>>,

    /// The numbers of parent items.
    #[internal]
    #[fold]
    #[ghost]
    pub parents: SmallVec<[u64; 4]>,

    /// How many enumerations this one is nested in.
    ///
    /// Internal fields are not materialized, so located enumerations carry
    /// their nesting depth in this field for [`EnumResumeIntrospection`].
    #[internal]
    #[synthesized]
    pub depth: usize,
}

impl Synthesize for Packed<EnumElem> {
    fn synthesize(&mut self, _: &mut Engine, styles: StyleChain) -> SourceResult<()> {
        self.depth = Some(styles.get_cloned(EnumElem::parents).len());
        Ok(())
    }
}

impl EnumElem {
    /// The number of the first item if neither `start` nor `resume` apply.
    pub fn default_start(&self, reversed: bool) -> u64 {
        if reversed { self.children.len() as u64 } else { 1 }
    }

    /// The number of each item, given the number of the first one.
    ///
    /// An item with an explicit number continues counting from that number.
    pub fn numbers<'a>(
        &'a self,
        start: u64,
        reversed: bool,
        styles: StyleChain<'a>,
    ) -> impl Iterator<Item = u64> + 'a {
        let mut next = start;
        self.children.iter().map(move |item| {
            let number = item.number.get(styles).unwrap_or(next);
            next = step(number, reversed);
            number
        })
    }

    /// The number that would come after the last item.
    fn next_number(&self, start: u64, reversed: bool, styles: StyleChain) -> u64 {
        self.numbers(start, reversed, styles)
            .last()
            .map_or(start, |last| step(last, reversed))
    }
}

impl Packed<EnumElem> {
    /// The number of the first item as determined by `start` and `resume`.
    ///
    /// Is `auto` if neither applies, in which case the enumeration starts at
    /// its [default start](EnumElem::default_start).
    pub fn resolve_start(&self, engine: &mut Engine, styles: StyleChain) -> Smart<u64> {
        let start = self.start.get(styles);
        if start.is_custom() || !self.resume.get(styles) {
            return start;
        }

        self.location()
            .and_then(|loc| engine.introspect(EnumResumeIntrospection(loc, self.span())))
            .map_or(Smart::Auto, Smart::Custom)
    }

    /// Prepares the body of an item for realization: Nested enumerations learn
    /// the item's number and references can find the item and display its
    /// number.
    pub fn item_body(
        &self,
        engine: &mut Engine,
        styles: StyleChain,
        item: &Packed<EnumItem>,
        parents: &[u64],
        number: u64,
        body: Content,
    ) -> SourceResult<Content> {
        let numbering = self.numbering.get_cloned(styles);

        // A numbering function written for a non-full enumeration only expects
        // the item's own number.
        let numbers = match numbering {
            Numbering::Func(_) if !self.full.get(styles) => smallvec![number],
            _ => parents.iter().copied().chain([number]).collect(),
        };

        let supplement = match self.supplement.get_ref(styles) {
            Some(supplement) => {
                let mut item = item.clone();
                item.number.set(Smart::Custom(number));
                supplement.resolve(engine, styles, [item.pack()], self.span())?
            }
            None => Content::empty(),
        };

        let body = body.set(EnumElem::parents, smallvec![number]);
        Ok(EnumItemBody::new(item.location(), numbers, numbering, supplement, body)
            .pack()
            .spanned(item.span()))
    }
}

/// Advances an item number by one in counting direction.
fn step(number: u64, reversed: bool) -> u64 {
    if reversed { number.saturating_sub(1) } else { number.saturating_add(1) }
}

#[scope]
impl EnumElem {
    #[elem]
    type EnumItem;
}

/// An enumeration item.
#[elem(name = "item", title = "Numbered List Item", since = "0.4.0", Tagged)]
pub struct EnumItem {
    /// The item's number.
    #[positional]
    pub number: Smart<u64>,

    /// The item's body.
    #[required]
    pub body: Content,
}

cast! {
    EnumItem,
    v: Content => v.unpack::<Self>().unwrap_or_else(Self::new),
}

impl ListLike for EnumElem {
    type Item = EnumItem;

    fn create(children: Vec<Packed<Self::Item>>, tight: bool) -> Self {
        Self::new(children).with_tight(tight)
    }
}

impl ListItemLike for EnumItem {
    fn styled(mut item: Packed<Self>, styles: Styles) -> Packed<Self> {
        item.body.style_in_place(styles);
        item
    }
}

/// The body of an enumeration item, as produced during realization of the
/// enumeration.
///
/// Located so that references to the item, or to labelled content within it,
/// can find the item and display its number.
#[elem(Construct, Unqueriable, Locatable, Refable)]
pub struct EnumItemBody {
    /// The location of the item whose body this is.
    #[internal]
    #[required]
    pub item: Option<Location>,

    /// The numbers to display in a reference to the item. These include the
    /// numbers of parent items unless the numbering is a function that only
    /// expects the item's own number.
    #[internal]
    #[required]
    pub numbers: SmallVec<[u64; 4]>,

    /// The numbering of the enumeration.
    #[internal]
    #[required]
    pub numbering: Numbering,

    /// The resolved supplement of the enumeration.
    #[internal]
    #[required]
    pub supplement: Content,

    /// The item's body.
    #[internal]
    #[required]
    pub body: Content,
}

impl Construct for EnumItemBody {
    fn construct(_: &mut Engine, args: &mut Args) -> SourceResult<Content> {
        bail!(args.span, "cannot be constructed manually");
    }
}

impl Refable for Packed<EnumItemBody> {
    fn supplement(&self) -> Content {
        self.supplement.clone()
    }

    fn numbering(&self) -> Option<&Numbering> {
        Some(&self.numbering)
    }

    fn display_number(
        &self,
        engine: &mut Engine,
        loc: Location,
        styles: StyleChain,
        numbering: &Numbering,
        span: Span,
    ) -> SourceResult<Content> {
        let context = Context::new(Some(loc), Some(styles));
        Ok(numbering
            .apply(engine, context.track(), span, &self.numbers)?
            .display())
    }
}

/// Item bodies are only there for introspection and show their body.
pub const ENUM_ITEM_BODY_RULE: ShowFn<EnumItemBody> = |elem, _, _| Ok(elem.body.clone());

/// Determines where a resumed enumeration starts: after the last item of the
/// closest preceding enumeration on the same nesting level.
///
/// Yields `None` if there is no such enumeration.
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct EnumResumeIntrospection(pub Location, pub Span);

impl Introspect for EnumResumeIntrospection {
    type Output = Option<u64>;

    fn introspect(
        &self,
        _: &mut Engine,
        introspector: Tracked<dyn Introspector + '_>,
    ) -> Self::Output {
        let selector = Selector::Elem(EnumElem::ELEM, None);
        let count = introspector.query_count_before(&selector, self.0);
        let enums = introspector.query(&selector);
        let (current, before) = enums.get(..count)?.split_last()?;
        if current.location() != Some(self.0) {
            return None;
        }

        // Located enumerations are materialized, so their fields can be read
        // without the styles they were realized with.
        let styles = StyleChain::default();
        let current = current.to_packed::<EnumElem>()?;

        // Collect the preceding enumerations that continue each other, up to
        // the first one whose start is known without looking further back.
        let mut chain = vec![];
        for prev in before.iter().rev() {
            let prev = prev.to_packed::<EnumElem>()?;
            if prev.depth != current.depth {
                continue;
            }
            chain.push(prev);
            if prev.start.get(styles).is_custom() || !prev.resume.get(styles) {
                break;
            }
        }

        let mut next = None;
        for prev in chain.into_iter().rev() {
            let reversed = prev.reversed.get(styles);
            let start = prev
                .start
                .get(styles)
                .custom()
                .or(next)
                .unwrap_or_else(|| prev.default_start(reversed));
            next = Some(prev.next_number(start, reversed, styles));
        }

        next
    }

    fn diagnose(&self, history: &History<Self::Output>) -> SourceDiagnostic {
        warning!(self.1, "numbering of resumed enumeration did not stabilize").with_hint(
            history.hint("starting numbers", |start| match start {
                Some(start) => eco_format!("{start}"),
                None => "(no preceding enumeration)".into(),
            }),
        )
    }
}
