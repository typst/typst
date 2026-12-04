use ecow::{eco_format, eco_vec};
use rustc_hash::FxHashSet;
use typst_library::diag::{SourceDiagnostic, SourceResult, bail, error};
use typst_library::foundations::{Array, Dict, Value};
use typst_syntax::ast::{self, AstNode};

use crate::{Access, Eval, Vm};

impl Eval for ast::LetBinding<'_> {
    type Output = Value;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let value = match self.init() {
            Some(expr) => expr.eval(vm)?,
            None => Value::None,
        };
        if vm.flow.is_some() {
            return Ok(Value::None);
        }

        match self.kind() {
            ast::LetBindingKind::Normal(pattern) => destructure(vm, pattern, value)?,
            ast::LetBindingKind::Closure(ident) => vm.define(ident, value),
        }

        Ok(Value::None)
    }
}

impl Eval for ast::DestructAssignment<'_> {
    type Output = Value;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let value = self.value().eval(vm)?;
        for (expr, value) in match_pattern(self.pattern(), value).bindings()? {
            *expr.access(vm)? = value;
        }
        Ok(Value::None)
    }
}

/// Destructures a value into a pattern.
pub(crate) fn destructure(
    vm: &mut Vm,
    pattern: ast::Pattern,
    value: Value,
) -> SourceResult<()> {
    for (expr, value) in match_pattern(pattern, value).bindings()? {
        match expr {
            ast::Expr::Ident(ident) => vm.define(ident, value),
            _ => bail!(expr.span(), "cannot assign to this expression"),
        }
    }
    Ok(())
}

/// The targets a matched pattern assigns to, in pattern order.
pub(crate) type Bindings<'a> = Vec<(ast::Expr<'a>, Value)>;

/// The outcome of matching a value against a pattern.
pub(crate) enum Matched<'a> {
    Yes(Bindings<'a>),
    /// The value does not fit the pattern. Holds the error that destructuring
    /// it with `let` reports.
    No(SourceDiagnostic),
}

impl<'a> Matched<'a> {
    /// The bindings, or the mismatch as an error.
    fn bindings(self) -> SourceResult<Bindings<'a>> {
        match self {
            Self::Yes(bindings) => Ok(bindings),
            Self::No(diag) => Err(eco_vec![diag]),
        }
    }
}

/// Matches a value against a pattern without binding anything, so that a
/// mismatch leaves no partial bindings behind.
pub(crate) fn match_pattern<'a>(pattern: ast::Pattern<'a>, value: Value) -> Matched<'a> {
    let mut bindings = Bindings::new();
    match collect(pattern, value, &mut bindings) {
        Ok(()) => Matched::Yes(bindings),
        Err(diag) => Matched::No(diag),
    }
}

/// Collects the bindings of `pattern` into `out`, stopping at the first part
/// of `value` that does not fit.
fn collect<'a>(
    pattern: ast::Pattern<'a>,
    value: Value,
    out: &mut Bindings<'a>,
) -> Result<(), SourceDiagnostic> {
    match pattern {
        ast::Pattern::Normal(expr) => out.push((expr, value)),
        ast::Pattern::Placeholder(_) => {}
        ast::Pattern::Parenthesized(parenthesized) => {
            collect(parenthesized.pattern(), value, out)?;
        }
        ast::Pattern::Destructuring(destruct) => match value {
            Value::Array(value) => collect_array(destruct, value, out)?,
            Value::Dict(value) => collect_dict(destruct, value, out)?,
            _ => return Err(error!(pattern.span(), "cannot destructure {}", value.ty())),
        },
    }
    Ok(())
}

fn collect_array<'a>(
    destruct: ast::Destructuring<'a>,
    value: Array,
    out: &mut Bindings<'a>,
) -> Result<(), SourceDiagnostic> {
    let len = value.as_slice().len();
    let mut i = 0;

    for p in destruct.items() {
        match p {
            ast::DestructuringItem::Pattern(pattern) => {
                let Ok(v) = value.at(i as i64, None) else {
                    return Err(wrong_number_of_elements(destruct, len));
                };
                collect(pattern, v, out)?;
                i += 1;
            }
            ast::DestructuringItem::Spread(spread) => {
                let sink_size = (1 + len).checked_sub(destruct.items().count());
                let sink = sink_size.and_then(|s| value.as_slice().get(i..i + s));
                let (Some(sink_size), Some(sink)) = (sink_size, sink) else {
                    return Err(wrong_number_of_elements(destruct, len));
                };
                if let Some(expr) = spread.sink_expr() {
                    out.push((expr, Value::Array(sink.into())));
                }
                i += sink_size;
            }
            ast::DestructuringItem::Named(named) => {
                return Err(error!(
                    named.span(),
                    "cannot destructure named pattern from an array"
                ));
            }
        }
    }

    if i < len {
        return Err(wrong_number_of_elements(destruct, len));
    }

    Ok(())
}

fn collect_dict<'a>(
    destruct: ast::Destructuring<'a>,
    dict: Dict,
    out: &mut Bindings<'a>,
) -> Result<(), SourceDiagnostic> {
    let mut sink = None;
    let mut used = FxHashSet::default();

    for p in destruct.items() {
        match p {
            // Shorthand for a direct identifier.
            ast::DestructuringItem::Pattern(ast::Pattern::Normal(ast::Expr::Ident(
                ident,
            ))) => {
                let v = dict
                    .get(&ident)
                    .map_err(|message| SourceDiagnostic::error(ident.span(), message))?;
                out.push((ast::Expr::Ident(ident), v.clone()));
                used.insert(ident.get().clone());
            }
            ast::DestructuringItem::Named(named) => {
                let name = named.name();
                let v = dict
                    .get(&name)
                    .map_err(|message| SourceDiagnostic::error(name.span(), message))?;
                collect(named.pattern(), v.clone(), out)?;
                used.insert(name.get().clone());
            }
            ast::DestructuringItem::Spread(spread) => sink = spread.sink_expr(),
            ast::DestructuringItem::Pattern(expr) => {
                return Err(error!(
                    expr.span(),
                    "cannot destructure unnamed pattern from dictionary"
                ));
            }
        }
    }

    if let Some(expr) = sink {
        let mut sink = Dict::new();
        for (key, value) in dict {
            if !used.contains(key.as_str()) {
                sink.insert(key, value);
            }
        }
        out.push((expr, Value::Dict(sink)));
    }

    Ok(())
}

/// The error message when the number of elements of the destructuring and the
/// array is mismatched.
#[cold]
fn wrong_number_of_elements(
    destruct: ast::Destructuring,
    len: usize,
) -> SourceDiagnostic {
    let mut count = 0;
    let mut spread = false;

    for p in destruct.items() {
        match p {
            ast::DestructuringItem::Pattern(_) => count += 1,
            ast::DestructuringItem::Spread(_) => spread = true,
            ast::DestructuringItem::Named(_) => {}
        }
    }

    let quantifier = if len > count { "too many" } else { "not enough" };
    let expected = match (spread, count) {
        (true, 1) => "at least 1 element".into(),
        (true, c) => eco_format!("at least {c} elements"),
        (false, 0) => "an empty array".into(),
        (false, 1) => "a single element".into(),
        (false, c) => eco_format!("{c} elements",),
    };

    error!(
        destruct.span(), "{quantifier} elements to destructure";
        hint: "the provided array has a length of {len}, \
               but the pattern expects {expected}";
    )
}
