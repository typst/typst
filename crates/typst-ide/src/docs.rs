use ecow::{EcoString, eco_format};
use typst::foundations::{ParamInfo, Value};
use typst_doc::comment::{CommentStyle, DocComment};
use typst_doc::model::{describe_func, describe_param};

use crate::IdeWorld;

/// Tries to find documentation for an arbitrary value.
pub fn find_value_docs(world: &dyn IdeWorld, value: &Value) -> Option<Docs> {
    if let Some(docs) = value.docs() {
        return Some(Docs::Native(docs));
    }

    // Try to find doc comment before a function definition.
    let Value::Func(func) = value else { return None };
    let docs = describe_func(world.upcast(), func, CommentStyle::Any)?;
    let signature = func.name().and_then(|name| docs.signature(name));
    Docs::comment(docs.docs, signature)
}

/// Tries to determine documentation for a parameter.
pub fn find_param_docs(world: &dyn IdeWorld, param: &ParamInfo) -> Option<Docs> {
    match param {
        ParamInfo::Native(param) => Some(Docs::Native(param.docs)),
        ParamInfo::Closure(param) => {
            let docs = describe_param(
                world.upcast(),
                param.v.clone(),
                param.span,
                CommentStyle::Any,
            );
            let signature = (!docs.types.is_empty()).then(|| docs.signature());
            Docs::comment(docs.docs, signature)
        }
        ParamInfo::Plugin => None,
    }
}

/// Documentation for something.
pub enum Docs {
    /// The documentation of a built-in definition.
    Native(&'static str),
    /// A doc comment, with the signature of the function or parameter it
    /// documents if that has types: `sinc(x: int | float) -> float` or
    /// `x: int | float`.
    Comment { body: EcoString, signature: Option<EcoString> },
}

impl Docs {
    /// Documentation from a doc comment and a signature, if there is either.
    fn comment(docs: Option<DocComment>, signature: Option<EcoString>) -> Option<Self> {
        if docs.is_none() && signature.is_none() {
            return None;
        }
        let body = docs.map(|docs| docs.body).unwrap_or_default();
        Some(Self::Comment { body, signature })
    }

    /// The full text of the documentation.
    pub fn text(&self) -> &str {
        match self {
            Self::Native(text) => text,
            Self::Comment { body, .. } => body,
        }
    }

    /// The summary for a hover tooltip, followed by the signature with types
    /// if there is one.
    pub fn tooltip(&self) -> EcoString {
        let summary = self.summary();
        match self {
            Self::Comment { signature: Some(signature), .. } if summary.is_empty() => {
                eco_format!("`{signature}`")
            }
            Self::Comment { signature: Some(signature), .. } => {
                eco_format!("{summary}\n\n`{signature}`")
            }
            _ => summary,
        }
    }

    /// Extract the first sentence of plain text of a piece of documentation,
    /// removing Markdown formatting.
    ///
    /// For doc comments, it's unclear whether they contain plain text,
    /// Markdown, or Typst, but this is okay-ish for now.
    pub fn summary(&self) -> EcoString {
        let paragraph = self.text().split("\n\n").next().unwrap_or_default();
        let mut s = unscanny::Scanner::new(paragraph);
        let mut output = EcoString::new();
        let mut link = false;
        while let Some(c) = s.eat() {
            match c {
                '`' => {
                    let mut raw = s.eat_until('`');
                    if (raw.starts_with('{') && raw.ends_with('}'))
                        || (raw.starts_with('[') && raw.ends_with(']'))
                    {
                        raw = &raw[1..raw.len() - 1];
                    }

                    s.eat();
                    output.push('`');
                    output.push_str(raw);
                    output.push('`');
                }
                '[' => link = true,
                ']' if link => {
                    if s.eat_if('(') {
                        s.eat_until(')');
                        s.eat();
                    } else if s.eat_if('[') {
                        s.eat_until(']');
                        s.eat();
                    }
                    link = false;
                }
                '*' | '_' => {}
                '.' => {
                    output.push('.');
                    // Avoid stopping on things like `See foo.bar.` or `e.g.`.
                    if (s.done() || s.at(char::is_whitespace)) && s.scout(-3) != Some('.')
                    {
                        break;
                    }
                }
                _ => output.push(c),
            }
        }

        output
    }
}
