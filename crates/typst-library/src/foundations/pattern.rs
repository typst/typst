use ecow::{EcoString, EcoVec};

use crate::diag::{HintedStrResult, bail};
use crate::foundations::{
    CastInfo, Content, FromValue, Func, IntoValue, NativeType, Regex, Repr, Selector,
    Str, StyleChain, Type, Value, ops, ty,
};
use crate::layout::{Length, Rel};

/// A description of values, as written after `is`.
///
/// A pattern is created from the value after `is` in a type hint or test, and
/// by joining alternatives with `|`:
///
/// - A type matches values of that type.
/// - An element function, a matchable selector or a label matches content.
/// - Any other value matches values equal to it.
/// - Alternatives match a value if any of them does.
#[ty]
#[derive(Debug, Clone, PartialEq, Hash)]
pub enum Pattern {
    /// Matches values of this type.
    Type(Type),
    /// Matches content this selector matches.
    Selector(Selector),
    /// Matches values equal to this one.
    Value(Value),
    /// Matches values any of these alternatives match. Never nested.
    Union(EcoVec<Pattern>),
}

impl Pattern {
    /// Interprets a value as a pattern.
    ///
    /// Fails for selectors that need the document to decide whether they
    /// match.
    pub fn new(value: Value) -> HintedStrResult<Self> {
        Ok(match value {
            Value::Type(ty) => Self::Type(ty),
            Value::Label(label) => Self::Selector(Selector::Label(label)),
            Value::Func(func) => match func.to_element() {
                Some(elem) => Self::Selector(elem.select()),
                None => Self::Value(Value::Func(func)),
            },
            Value::Dyn(ref dynamic) => {
                if let Some(pattern) = dynamic.downcast::<Self>() {
                    pattern.clone()
                } else if let Some(selector) = dynamic.downcast::<Selector>() {
                    Self::from_selector(selector)?
                } else if dynamic.is::<Regex>() {
                    bail!(
                        "regular expressions cannot be used as patterns";
                        hint: "use a string to match a string literally"
                    );
                } else {
                    Self::Value(value)
                }
            }
            value => Self::Value(value),
        })
    }

    /// Interprets a selector as a pattern, splitting its alternatives so that
    /// error messages can list them.
    fn from_selector(selector: &Selector) -> HintedStrResult<Self> {
        if let Selector::Or(alternatives) = selector {
            let mut union = EcoVec::new();
            for alternative in alternatives {
                union.extend(Self::from_selector(alternative)?.into_alternatives());
            }
            return Ok(Self::Union(union));
        }

        check_matchable(selector)?;
        Ok(Self::Selector(selector.clone()))
    }

    /// Joins two patterns into one that matches values either matches.
    pub fn union(self, other: Self) -> Self {
        let mut alternatives = self.into_alternatives();
        alternatives.extend(other.into_alternatives());
        Self::Union(alternatives)
    }

    /// The alternatives of this pattern, which is just the pattern itself
    /// unless it is a union.
    fn alternatives(&self) -> &[Self] {
        match self {
            Self::Union(alternatives) => alternatives,
            other => std::slice::from_ref(other),
        }
    }

    /// Like [`Self::alternatives`], but owned.
    fn into_alternatives(self) -> EcoVec<Self> {
        match self {
            Self::Union(alternatives) => alternatives,
            other => EcoVec::from([other]),
        }
    }

    /// Whether the value matches the pattern exactly, without any conversion.
    ///
    /// The style chain is used to resolve fields of selectors with `where`.
    pub fn test(&self, value: &Value, styles: Option<StyleChain>) -> bool {
        match self {
            Self::Type(ty) => value.ty() == *ty,
            Self::Selector(selector) => {
                matches!(value, Value::Content(content) if selector.matches(content, styles))
            }
            Self::Value(expected) => ops::equal(value, expected),
            Self::Union(alternatives) => {
                alternatives.iter().any(|pattern| pattern.test(value, styles))
            }
        }
    }

    /// Casts the value as a native parameter described by the pattern would.
    ///
    /// A value the pattern matches is returned unchanged. Otherwise, the first
    /// type alternative that a native parameter would convert the value to
    /// wins, like `{float}` for an integer. The error is the one a native
    /// parameter would report.
    pub fn cast(
        &self,
        value: Value,
        styles: Option<StyleChain>,
    ) -> HintedStrResult<Value> {
        if self.test(&value, styles) {
            return Ok(value);
        }

        for pattern in self.alternatives() {
            if let Self::Type(ty) = pattern
                && let Some(converted) = convert(*ty, &value)
            {
                return Ok(converted);
            }
        }

        Err(self.cast_info().error(&value))
    }

    /// Describes the pattern for error messages and autocompletion.
    pub fn cast_info(&self) -> CastInfo {
        match self {
            Self::Type(ty) => CastInfo::Type(*ty),
            Self::Selector(selector) => {
                CastInfo::Value(selector.clone().into_value(), "")
            }
            Self::Value(value) => CastInfo::Value(value.clone(), ""),
            Self::Union(alternatives) => {
                CastInfo::Union(alternatives.iter().map(Self::cast_info).collect())
            }
        }
    }
}

impl Repr for Pattern {
    fn repr(&self) -> EcoString {
        match self {
            Self::Type(ty) => ty.repr(),
            Self::Selector(selector) => selector.repr(),
            Self::Value(value) => value.repr(),
            Self::Union(alternatives) => {
                let pieces: Vec<_> = alternatives.iter().map(Repr::repr).collect();
                pieces.join(" | ").into()
            }
        }
    }
}

/// Fails for selectors that can't decide whether a single piece of content
/// matches.
fn check_matchable(selector: &Selector) -> HintedStrResult<()> {
    match selector {
        Selector::Elem(..)
        | Selector::Label(_)
        | Selector::Location(_)
        | Selector::Can(_) => Ok(()),
        Selector::Or(list) | Selector::And(list) => {
            list.iter().try_for_each(check_matchable)
        }
        Selector::Regex(_) => bail!(
            "text selectors cannot be used as patterns";
            hint: "use a string to match a string literally"
        ),
        Selector::Before { .. } | Selector::After { .. } | Selector::Within { .. } => {
            bail!(
                "this selector cannot be used as a pattern";
                hint: "whether content matches it depends on its place in the document"
            )
        }
    }
}

/// Converts a value to the given type the way a native parameter of that type
/// would, for the types whose native parameters accept other types.
///
/// These are the conversions of the `primitive!` casts in `value.rs`.
fn convert(ty: Type, value: &Value) -> Option<Value> {
    fn via<T: NativeType + FromValue + IntoValue>(value: &Value) -> Option<Value> {
        T::from_value(value.clone()).ok().map(IntoValue::into_value)
    }

    let via = if ty == Type::of::<f64>() {
        via::<f64>
    } else if ty == Type::of::<Rel<Length>>() {
        via::<Rel<Length>>
    } else if ty == Type::of::<Str>() {
        via::<Str>
    } else if ty == Type::of::<Content>() {
        via::<Content>
    } else if ty == Type::of::<Func>() {
        via::<Func>
    } else {
        return None;
    };

    via(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundations::{
        Args, Array, AutoValue, Bytes, Datetime, Decimal, Dict, Duration, Label, Module,
        NoneValue, Scope, Styles, Symbol, Version,
    };
    use crate::layout::{Angle, Fr, Ratio};
    use crate::visualize::{Color, Gradient, Tiling};
    use typst_syntax::Span;

    /// A sample value of each kind of value, except for gradients and tilings,
    /// which no native parameter converts from.
    fn samples() -> Vec<Value> {
        vec![
            Value::None,
            Value::Auto,
            Value::Bool(true),
            Value::Int(5),
            Value::Float(1.5),
            Value::Length(Length::zero()),
            Value::Angle(Angle::zero()),
            Value::Ratio(Ratio::one()),
            Value::Relative(Rel::one()),
            Value::Fraction(Fr::one()),
            Value::Color(Color::BLACK),
            Value::Symbol(Symbol::single("a")),
            Value::Version(Version::from_iter([1, 2])),
            Value::Str("a".into()),
            Value::Bytes(Bytes::new(vec![1])),
            Value::Label(Label::new(typst_utils::PicoStr::intern("a")).unwrap()),
            Value::Datetime(Datetime::from_ymd(2024, 1, 1).unwrap()),
            Value::Decimal(Decimal::ZERO),
            Value::Duration(Duration::from(time::Duration::ZERO)),
            Value::Content(Content::empty()),
            Value::Styles(Styles::new()),
            Value::Array(Array::new()),
            Value::Dict(Dict::new()),
            Value::Func(Type::of::<i64>().constructor().unwrap().clone()),
            Value::Args(Args::new(Span::detached(), [Value::Int(1)])),
            Value::Type(Type::of::<i64>()),
            Value::Module(Module::new("m", Scope::new())),
            Value::dynamic(Regex::new("a").unwrap()),
        ]
    }

    /// Guards the conversion table against drift: a type pattern must accept
    /// exactly what a native parameter of that type accepts.
    #[test]
    fn test_type_patterns_cast_like_native_parameters() {
        fn check<T: NativeType + FromValue>() {
            let pattern = Pattern::Type(Type::of::<T>());
            for value in samples() {
                assert_eq!(
                    pattern.cast(value.clone(), None).is_ok(),
                    T::from_value(value.clone()).is_ok(),
                    "{} as {}",
                    value.repr(),
                    Type::of::<T>().repr(),
                );
            }
        }

        // One line per `primitive!` cast in `value.rs`.
        check::<bool>();
        check::<i64>();
        check::<f64>();
        check::<Length>();
        check::<Angle>();
        check::<Ratio>();
        check::<Rel<Length>>();
        check::<Fr>();
        check::<Color>();
        check::<Gradient>();
        check::<Tiling>();
        check::<Symbol>();
        check::<Version>();
        check::<Str>();
        check::<Bytes>();
        check::<Label>();
        check::<Datetime>();
        check::<Decimal>();
        check::<Duration>();
        check::<Content>();
        check::<Styles>();
        check::<Array>();
        check::<Dict>();
        check::<Func>();
        check::<Args>();
        check::<Type>();
        check::<Module>();
        check::<NoneValue>();
        check::<AutoValue>();

        let source = include_str!("value.rs");
        let casts = source.matches("\nprimitive! {").count();
        assert_eq!(casts, 27, "update the checks above for new `primitive!` casts");
    }
}
