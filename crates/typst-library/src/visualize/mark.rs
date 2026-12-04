use typst_macros::Cast;

use crate::diag::bail;
use crate::foundations::{Dict, NoneValue, Value, cast, dict};
use crate::layout::Ratio;

/// Marks drawn at the start and end of an open stroke.
#[derive(Debug, Default, Copy, Clone, PartialEq, Hash)]
pub struct Marks {
    /// The mark at the start of the stroke, pointing backwards.
    pub start: Option<Mark>,
    /// The mark at the end of the stroke, pointing forwards.
    pub end: Option<Mark>,
}

impl Marks {
    /// Whether neither end has a mark.
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.end.is_none()
    }
}

cast! {
    Marks,
    self => dict! { "start" => self.start, "end" => self.end }.into_value(),
    _: NoneValue => Self::default(),
    mut dict: Dict => {
        let start = dict.take("start").ok().map(Value::cast).transpose()?.flatten();
        let end = dict.take("end").ok().map(Value::cast).transpose()?.flatten();
        dict.finish(&["start", "end"])?;
        Self { start, end }
    },
}

/// A mark at one end of a stroke, such as an arrow head.
#[derive(Debug, Copy, Clone, PartialEq, Hash)]
pub struct Mark {
    /// The mark's shape.
    pub kind: MarkKind,
    /// The mark's size relative to its default size for the stroke.
    pub scale: Ratio,
}

impl From<MarkKind> for Mark {
    fn from(kind: MarkKind) -> Self {
        Self { kind, scale: Ratio::one() }
    }
}

cast! {
    Mark,
    self => if self.scale.is_one() {
        self.kind.into_value()
    } else {
        dict! { "kind" => self.kind, "scale" => self.scale }.into_value()
    },
    kind: MarkKind => kind.into(),
    mut dict: Dict => {
        let kind = dict.take("kind")?.cast()?;
        let scale: Ratio = dict
            .take("scale")
            .ok()
            .map(Value::cast)
            .transpose()?
            .unwrap_or(Ratio::one());
        dict.finish(&["kind", "scale"])?;
        if scale.get() <= 0.0 || !scale.get().is_finite() {
            bail!("mark scale must be positive");
        }
        Self { kind, scale }
    },
}

/// The shape of a mark.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Cast)]
pub enum MarkKind {
    /// An open arrow head drawn with the stroke's thickness.
    Arrow,
    /// A filled arrow head with a notched back.
    Stealth,
    /// A filled triangular arrow head.
    Triangle,
    /// A bar across the stroke, centered on the end point.
    Bar,
    /// A filled circle, centered on the end point.
    Circle,
}
