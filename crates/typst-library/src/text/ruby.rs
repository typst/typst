use ecow::EcoVec;

use crate::diag::{HintedStrResult, bail};
use crate::foundations::{Array, Content, Value, cast, elem};
use crate::layout::{Em, OuterVAlignment};
use crate::text::TextSize;

/// Annotates text with small reading aids, such as Japanese furigana.
///
/// Ruby places an annotation in smaller type above (or below) its base text.
/// The wider of the two sets the width of the annotated text. The narrower one
/// is centered, or, if it consists only of Chinese or Japanese characters,
/// spread out evenly with half-width gaps at both ends (the 1:2:1 rule of JIS X
/// 4051). Lines containing ruby grow to make room for the annotation.
///
/// = Example <example>
/// ```example
/// #set text(font: "Noto Serif CJK JP", lang: "ja")
/// #ruby[漢字][かんじ]を読む。
/// ```
///
/// = Group ruby and mono ruby <group-and-mono>
/// When base and annotation are given as content, the annotation applies to
/// the base as a whole (_group ruby_) and the two stay on the same line. When
/// both are given as arrays of the same length, each annotation belongs to one
/// base segment (_mono ruby_). A line may break between segments.
///
/// ```example
/// #set text(font: "Noto Serif CJK JP", lang: "ja")
/// #ruby[東京][とうきょう] \
/// #ruby(("東", "京"), ("とう", "きょう"))
/// ```
///
/// = HTML export <html>
/// In HTML export, ruby becomes a `<ruby>` element with one `<rt>` per
/// annotation, so mono ruby keeps its segment structure.
#[elem(since = "unreleased", keywords = ["furigana", "rt", "pinyin"])]
pub struct RubyElem {
    /// On which side of the base the annotation is placed.
    ///
    /// ```example
    /// #set text(font: "Noto Serif CJK SC", lang: "zh")
    /// #ruby(position: bottom)[汉字][hànzì]
    /// ```
    #[default(OuterVAlignment::Top)]
    pub position: OuterVAlignment,

    /// The size of the annotation text.
    ///
    /// Relative sizes are resolved against the surrounding text size.
    ///
    /// ```example
    /// #set text(font: "Noto Serif CJK JP", lang: "ja")
    /// #ruby(size: 0.4em)[漢字][かんじ]
    /// #ruby(size: 0.6em)[漢字][かんじ]
    /// ```
    #[default(TextSize(Em::new(0.5).into()))]
    pub size: TextSize,

    /// The base text: either content for group ruby or an array of segments
    /// for mono ruby.
    #[required]
    pub base: RubyText,

    /// The annotation: content if the base is content, and an array with one
    /// entry per base segment if the base is an array.
    #[required]
    pub annotation: RubyText,
}

impl RubyElem {
    /// Pairs each base segment with its annotation.
    pub fn segments(&self) -> HintedStrResult<EcoVec<(&Content, &Content)>> {
        Ok(match (&self.base, &self.annotation) {
            (RubyText::Group(base), RubyText::Group(annotation)) => {
                EcoVec::from([(base, annotation)])
            }
            (RubyText::Mono(bases), RubyText::Mono(annotations))
                if bases.len() == annotations.len() =>
            {
                bases.iter().zip(annotations).collect()
            }
            (RubyText::Mono(bases), RubyText::Mono(annotations)) => bail!(
                "base has {} segments, but annotation has {}",
                bases.len(),
                annotations.len();
                hint: "mono ruby needs one annotation per base segment";
            ),
            (RubyText::Group(_), RubyText::Mono(_))
            | (RubyText::Mono(_), RubyText::Group(_)) => bail!(
                "base and annotation must both be content or both be arrays";
                hint: "use arrays for mono ruby and content for group ruby";
            ),
        })
    }
}

/// The base or annotation of a ruby.
#[derive(Debug, Clone, PartialEq, Hash)]
pub enum RubyText {
    /// A single run of text, annotated as a whole.
    Group(Content),
    /// Text split into segments that are annotated individually.
    Mono(Vec<Content>),
}

cast! {
    RubyText,
    self => match self {
        Self::Group(content) => content.into_value(),
        Self::Mono(segments) => segments.into_value(),
    },
    v: Array => Self::Mono(v.into_iter().map(Value::cast).collect::<HintedStrResult<_>>()?),
    v: Content => Self::Group(v),
}
