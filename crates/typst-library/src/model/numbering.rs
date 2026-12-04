use std::fmt::{Display, Write};
use std::str::FromStr;

use codex::numeral_systems::{NamedNumeralSystem, RepresentationError};
use comemo::Tracked;
use ecow::{EcoString, EcoVec, eco_format};
use typst_syntax::Span;

use crate::diag::{At, HintedString, SourceResult, StrResult, bail, warning};
use crate::engine::Engine;
use crate::foundations::{Context, Func, Str, Value, cast, func};

/// Applies a numbering to a sequence of numbers.
///
/// A numbering defines how a sequence of numbers should be displayed as
/// content. It is defined either through a pattern string or an arbitrary
/// function.
///
/// A numbering pattern consists of counting symbols, for which the actual
/// number is substituted, their prefixes, and one suffix. The prefixes and the
/// suffix are displayed as-is.
///
/// = Example <example>
/// ```example
/// #numbering("1.1)", 1, 2, 3) \
/// #numbering("1.a.i", 1, 2) \
/// #numbering("I – 1", 12, 2) \
/// #numbering(
///   (..nums) => nums
///     .pos()
///     .map(str)
///     .join(".") + ")",
///   1, 2, 3,
/// )
/// ```
///
/// = Numbering patterns and numbering functions <patterns-and-functions>
/// There are multiple instances where you can provide a numbering pattern or
/// function in Typst. For example, when defining how to number
/// @heading[headings] or @figure[figures]. Every time, the expected format is
/// the same as the one described below for the
/// @numbering.numbering[`numbering`] parameter.
///
/// The following example illustrates that a numbering function is just a
/// regular @function[function] that accepts numbers and returns @content.
///
/// ```example
/// #let unary(.., last) = "|" * last
/// #set heading(numbering: unary)
/// = First heading
/// = Second heading
/// = Third heading
/// ```
#[func(since = "forever")]
pub fn numbering(
    engine: &mut Engine,
    context: Tracked<Context>,
    span: Span,
    /// Defines how the numbering works.
    ///
    /// *Counting symbols* are `1`, `a`, `A`, `i`, `I`, `α`, `Α`, `ա`, `Ա`,
    /// `א`, `一`, `壹`, `あ`, `い`, `ア`, `イ`, `ㄱ`, `가`, `١`, `أ`, `۱`, `१`,
    /// `\u{9E7}`, `\u{995}`, `\u{F21}`, `①`, `⓵`, and `*`. They are replaced
    /// by the number in the sequence, preserving the original case.
    ///
    /// A counting symbol or the name of a numeral system in braces also counts,
    /// so `{"1"}`, `{"{1}"}`, and `{"{arabic}"}` are the same pattern. As soon
    /// as a pattern contains such a braced counting symbol, _only_ braced
    /// counting symbols count and all other characters are displayed as-is. In
    /// such a pattern, `{{` and `}}` stand for literal braces. Braces let a
    /// pattern contain letters that would otherwise count, and they reach
    /// numeral systems that have no counting symbol, such as
    /// `{"{chinese.trad}"}`.
    ///
    /// ```example
    /// #numbering("Part {I}", 4) \
    /// #numbering("Index {a}", 2) \
    /// #numbering("{{{roman}}}", 5)
    /// ```
    ///
    /// The names of the numeral systems, with their counting symbol if they
    /// have one, are:
    /// - `arabic` (`1`), `arabic.o` (`①`), `arabic.oo` (`⓵`), `latin` (`a`),
    ///   `Latin` (`A`), `roman` (`i`), `Roman` (`I`), `symbol` (`*`)
    /// - `greek` (`α`), `Greek` (`Α`), `armenian` (`ա`), `Armenian` (`Ա`),
    ///   `hebrew` (`א`)
    /// - `arabic.eastern` (`١`), `arabic.abjad` (`أ`), `persian` (`۱`)
    /// - `devanagari` (`१`), `bengali` (`\u{9E7}`),
    ///   `bengali.letter` (`\u{995}`), `tibetan` (`\u{F21}`)
    /// - `chinese.simple` (`一`), `Chinese.simple` (`壹`), `chinese.trad`,
    ///   `Chinese.trad`, `hiragana.aiueo` (`あ`), `hiragana.iroha` (`い`),
    ///   `katakana.aiueo` (`ア`), `katakana.iroha` (`イ`), `korean.jamo`
    ///   (`ㄱ`), `korean.syllable` (`가`)
    ///
    /// The `*` character means that symbols should be used to count, in the
    /// order of `*`, `†`, `‡`, `§`, `¶`, `‖`. If there are more than six items,
    /// the number is represented using repeated symbols.
    ///
    /// *Suffixes* are all characters after the last counting symbol. They are
    /// displayed as-is at the end of any rendered number.
    ///
    /// *Prefixes* are all characters that are neither counting symbols nor
    /// suffixes. They are displayed as-is at in front of their rendered
    /// equivalent of their counting symbol.
    ///
    /// This parameter can also be an arbitrary function that gets each number
    /// as an individual argument. When given a function, the `numbering`
    /// function just forwards the arguments to that function. While this is not
    /// particularly useful in itself, it means that you can just give arbitrary
    /// numberings to the `numbering` function without caring whether they are
    /// defined as a pattern or function.
    numbering: Numbering,
    /// The numbers to apply the numbering to. Must be non-negative.
    ///
    /// In general, numbers are counted from one. A number of zero indicates
    /// that the first element has not yet appeared.
    ///
    /// If `numbering` is a pattern and more numbers than counting symbols are
    /// given, the last counting symbol with its prefix is repeated.
    #[variadic]
    numbers: Vec<u64>,
) -> SourceResult<Value> {
    numbering.apply(engine, context, span, &numbers)
}

/// How to number a sequence of things.
#[derive(Debug, Clone, PartialEq, Hash)]
pub enum Numbering {
    /// A pattern with prefix, numbering, lower / upper case and suffix.
    Pattern(NumberingPattern),
    /// A closure mapping from an item's number to content.
    Func(Func),
}

impl Numbering {
    /// Apply the pattern to the given numbers.
    pub fn apply(
        &self,
        engine: &mut Engine,
        context: Tracked<Context>,
        span: Span,
        numbers: &[u64],
    ) -> SourceResult<Value> {
        Ok(match self {
            Self::Pattern(pattern) => {
                Value::Str(pattern.apply(Some((engine, span)), numbers).at(span)?.into())
            }
            Self::Func(func) => {
                func.call(engine, context, numbers.iter().copied(), span)?
            }
        })
    }

    /// Trim the prefix suffix if this is a pattern.
    pub fn trimmed(mut self) -> Self {
        if let Self::Pattern(pattern) = &mut self {
            pattern.trimmed = true;
        }
        self
    }
}

impl From<NumberingPattern> for Numbering {
    fn from(pattern: NumberingPattern) -> Self {
        Self::Pattern(pattern)
    }
}

cast! {
    Numbering,
    self => match self {
        Self::Pattern(pattern) => pattern.into_value(),
        Self::Func(func) => func.into_value(),
    },
    v: NumberingPattern => Self::Pattern(v),
    v: Func => Self::Func(v),
}

/// How to turn a number into text.
///
/// A pattern consists of counting symbols with their prefixes, and then a
/// suffix (see [`numbering()`] docs).
///
/// Examples of valid patterns:
/// - `1)`
/// - `a.`
/// - `(I)`
/// - `Part {1}`
/// - `{chinese.trad}`
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct NumberingPattern {
    /// Never empty.
    pieces: EcoVec<(EcoString, NamedNumeralSystem)>,
    suffix: EcoString,
    syntax: PatternSyntax,
    trimmed: bool,
}

/// The syntax a numbering pattern was written in.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
enum PatternSyntax {
    /// Every character that is the shorthand of a numeral system counts. All
    /// systems in such a pattern have a shorthand.
    Legacy,
    /// Only braced shorthands and names like `{1}` or `{arabic}` count, and
    /// `{{` and `}}` are literal braces. The text after a counting symbol up to
    /// the next one is that level's separator when the level is displayed on
    /// its own, so `{1}.{a})` displays `1.` and `a)`.
    Braced,
}

impl PatternSyntax {
    /// Writes literal text such that it parses back in this syntax.
    fn write_text(self, out: &mut EcoString, text: &str) {
        match self {
            Self::Legacy => out.push_str(text),
            Self::Braced => out.push_str(&text.replace('{', "{{").replace('}', "}}")),
        }
    }

    /// Writes a counting symbol such that it parses back in this syntax.
    fn write_system(self, out: &mut EcoString, system: NamedNumeralSystem) {
        match self {
            Self::Legacy => out.push_str(
                system.shorthand().expect("legacy patterns only contain shorthands"),
            ),
            Self::Braced => {
                let name = system.shorthand().unwrap_or(system.name());
                write!(out, "{{{name}}}").unwrap();
            }
        }
    }
}

impl NumberingPattern {
    /// Apply the pattern to the given number.
    ///
    /// If `warning_context` is not [`None`], when an error would normally be
    /// returned, a warning is emitted instead and the returned value uses
    /// Arabic numerals in place of the numeral system that caused the error.
    pub fn apply(
        &self,
        warning_context: Option<(&mut Engine, Span)>,
        numbers: &[u64],
    ) -> StrResult<EcoString> {
        if let Some((engine, span)) = warning_context {
            self.apply_with(numbers, |system, n| {
                Ok(apply_system_with_fallback(engine, span, system, n))
            })
        } else {
            self.apply_with(numbers, apply_system)
        }
    }

    /// Auxiliary method for [`NumberingPattern::apply`].
    ///
    /// Can be removed when the deprecation warnings are turned into hard
    /// errors.
    fn apply_with<D: Display>(
        &self,
        numbers: &[u64],
        mut apply_system: impl FnMut(NamedNumeralSystem, u64) -> StrResult<D>,
    ) -> StrResult<EcoString> {
        let mut fmt = EcoString::new();
        let mut numbers = numbers.iter();

        for (i, ((prefix, system), &n)) in
            self.pieces.iter().zip(&mut numbers).enumerate()
        {
            if i > 0 || !self.trimmed {
                fmt.push_str(prefix);
            }
            write!(fmt, "{}", apply_system(*system, n)?).unwrap();
        }

        for ((prefix, system), &n) in self.pieces.last().into_iter().cycle().zip(numbers)
        {
            if prefix.is_empty() {
                fmt.push_str(&self.suffix);
            } else {
                fmt.push_str(prefix);
            }
            write!(fmt, "{}", apply_system(*system, n)?).unwrap();
        }

        if !self.trimmed {
            fmt.push_str(&self.suffix);
        }

        Ok(fmt)
    }

    /// Apply only the k-th segment of the pattern to a number.
    pub fn apply_kth(
        &self,
        engine: &mut Engine,
        span: Span,
        k: usize,
        number: u64,
    ) -> EcoString {
        let mut fmt = EcoString::new();
        if let Some((prefix, _)) = self.pieces.first() {
            fmt.push_str(prefix);
        }
        if let Some((_, system)) = self
            .pieces
            .iter()
            .chain(self.pieces.last().into_iter().cycle())
            .nth(k)
        {
            let represented_number =
                apply_system_with_fallback(engine, span, *system, number);
            write!(fmt, "{represented_number}").unwrap();
        }
        fmt.push_str(self.kth_separator(k));
        fmt
    }

    /// The text that follows the k-th counting symbol when it is displayed on
    /// its own.
    fn kth_separator(&self, k: usize) -> &str {
        match self.syntax {
            PatternSyntax::Legacy => &self.suffix,
            PatternSyntax::Braced => {
                self.pieces.get(k + 1).map_or(&self.suffix, |(prefix, _)| prefix)
            }
        }
    }

    /// How many counting symbols this pattern has.
    pub fn pieces(&self) -> usize {
        self.pieces.len()
    }

    /// The first counting symbol's prefix and numeral system.
    pub fn first(&self) -> (&EcoString, NamedNumeralSystem) {
        let (prefix, system) = &self.pieces[0];
        (prefix, *system)
    }

    /// The text after the last counting symbol.
    pub fn suffix(&self) -> &EcoString {
        &self.suffix
    }
}

fn apply_system(system: NamedNumeralSystem, number: u64) -> StrResult<impl Display> {
    match system.system().represent(number) {
        Ok(represented) => Ok(represented),
        Err(RepresentationError::Zero) => {
            bail!("the numeral system `{}` cannot represent zero", system.name())
        }
        Err(RepresentationError::TooLarge) => {
            bail!(
                "the number {} is too large to be represented with the `{}` numeral system",
                number,
                system.name(),
            )
        }
    }
}

/// Applies a numeral system to a number. In case of an error, fall back to
/// Arabic numerals.
///
/// This is a temporary function that should be replaced by [`apply_system`]
/// when the deprecation warning is turned into a hard error.
fn apply_system_with_fallback(
    engine: &mut Engine,
    span: Span,
    system: NamedNumeralSystem,
    number: u64,
) -> impl Display + use<> {
    apply_system(system, number).unwrap_or_else(|err| {
        engine.sink.warn(warning!(
            span,
            "{err}";
            hint: "this will become a hard error in the future";
        ));
        apply_system(NamedNumeralSystem::Arabic, number)
            .unwrap_or_else(|_| panic!("`arabic` should be able to represent {number}"))
    })
}

impl FromStr for NumberingPattern {
    type Err = HintedString;

    /// Parses a braced pattern if it contains a braced shorthand or name, and a
    /// legacy pattern otherwise.
    fn from_str(pattern: &str) -> Result<Self, Self::Err> {
        let tokens = BraceToken::lex(pattern);
        let is_braced = tokens.iter().any(|token| {
            matches!(token, BraceToken::Group(name) if system_by_name(name).is_some())
        });
        if is_braced { Self::parse_braced(&tokens) } else { Self::parse_legacy(pattern) }
    }
}

impl NumberingPattern {
    fn parse_legacy(pattern: &str) -> Result<Self, HintedString> {
        let mut pieces = EcoVec::new();
        let mut handled = 0;

        for (i, c) in pattern.char_indices() {
            let Some(kind) =
                NamedNumeralSystem::from_shorthand(c.encode_utf8(&mut [0; 4]))
            else {
                continue;
            };

            let prefix = pattern[handled..i].into();
            pieces.push((prefix, kind));
            handled = c.len_utf8() + i;
        }

        let suffix = pattern[handled..].into();
        if pieces.is_empty() {
            bail!("invalid numbering pattern");
        }

        Ok(Self {
            pieces,
            suffix,
            syntax: PatternSyntax::Legacy,
            trimmed: false,
        })
    }

    fn parse_braced(tokens: &[BraceToken]) -> Result<Self, HintedString> {
        let mut pieces = EcoVec::new();
        let mut text = EcoString::new();

        for token in tokens {
            match *token {
                BraceToken::Text(literal) => text.push_str(literal),
                BraceToken::Group("") => bail!(
                    "empty braces in numbering pattern";
                    hint: "write `{{{{}}}}` for literal braces";
                ),
                BraceToken::Group(name) => {
                    let Some(system) = system_by_name(name) else {
                        let names = NamedNumeralSystem::iter()
                            .map(|system| eco_format!("`{}`", system.name()))
                            .collect::<Vec<_>>();
                        bail!(
                            "unknown numeral system `{name}`";
                            hint: "valid names are {}", names.join(", ");
                            hint: "write `{{{{` and `}}}}` for literal braces";
                        );
                    };
                    pieces.push((std::mem::take(&mut text), system));
                }
                BraceToken::Stray(brace) => bail!(
                    "unmatched `{brace}` in numbering pattern";
                    hint: "write `{brace}{brace}` for a literal `{brace}`";
                ),
            }
        }

        Ok(Self {
            pieces,
            suffix: text,
            syntax: PatternSyntax::Braced,
            trimmed: false,
        })
    }
}

/// Resolves the shorthand or name of a numeral system.
fn system_by_name(name: &str) -> Option<NamedNumeralSystem> {
    NamedNumeralSystem::from_name(name)
        .or_else(|| NamedNumeralSystem::from_shorthand(name))
}

/// A part of a pattern, split at braces.
enum BraceToken<'a> {
    /// Literal text, where `{{` and `}}` are already unescaped.
    Text(&'a str),
    /// The text between a `{` and the next `}`.
    Group(&'a str),
    /// A `{` or `}` that neither escapes nor encloses a group.
    Stray(char),
}

impl<'a> BraceToken<'a> {
    fn lex(mut rest: &'a str) -> Vec<Self> {
        let mut tokens = vec![];
        while !rest.is_empty() {
            let (token, tail) = if let Some(tail) = rest.strip_prefix("{{") {
                (Self::Text("{"), tail)
            } else if let Some(tail) = rest.strip_prefix("}}") {
                (Self::Text("}"), tail)
            } else if let Some(tail) = rest.strip_prefix('{') {
                match tail.find(['{', '}']) {
                    Some(end) if tail[end..].starts_with('}') => {
                        (Self::Group(&tail[..end]), &tail[end + 1..])
                    }
                    _ => (Self::Stray('{'), tail),
                }
            } else if let Some(tail) = rest.strip_prefix('}') {
                (Self::Stray('}'), tail)
            } else {
                let end = rest.find(['{', '}']).unwrap_or(rest.len());
                (Self::Text(&rest[..end]), &rest[end..])
            };
            tokens.push(token);
            rest = tail;
        }
        tokens
    }
}

cast! {
    NumberingPattern,
    self => {
        let mut pat = EcoString::new();
        for (prefix, system) in &self.pieces {
            self.syntax.write_text(&mut pat, prefix);
            self.syntax.write_system(&mut pat, *system);
        }
        self.syntax.write_text(&mut pat, &self.suffix);
        pat.into_value()
    },
    v: Str => v.parse()?,
}
