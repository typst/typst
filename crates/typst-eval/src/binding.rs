use ecow::{eco_format, eco_vec};
use rustc_hash::FxHashSet;
use typst_library::diag::{At, SourceDiagnostic, SourceResult, bail, error};
use typst_library::foundations::{Array, Dict, Pattern, Value, ops};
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
            ast::LetBindingKind::Normal(ast::Pattern::Typed(typed)) => {
                let pattern = eval_hint(vm, typed.hint())?;
                let span = self.init().map_or(typed.span(), |init| init.span());
                let value = pattern.cast(value, vm.context.styles().ok()).at(span)?;
                destructure(vm, typed.pattern(), value)?;
            }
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
        let matched = match_pattern(vm, self.pattern(), value, Leaves::Targets)?;
        for (expr, value) in matched.bindings()? {
            *expr.access(vm)? = value;
        }
        Ok(Value::None)
    }
}

/// Evaluates the expression after `is` into a pattern.
fn eval_hint(vm: &mut Vm, hint: ast::Expr) -> SourceResult<Pattern> {
    Pattern::new(hint.eval(vm)?).at(hint.span())
}

/// Destructures a value into a pattern.
pub(crate) fn destructure(
    vm: &mut Vm,
    pattern: ast::Pattern,
    value: Value,
) -> SourceResult<()> {
    let matched = match_pattern(vm, pattern, value, Leaves::Targets)?;
    define(vm, matched.bindings()?)
}

/// Defines the bindings of a matched pattern in the current scope.
pub(crate) fn define(vm: &mut Vm, bindings: Bindings) -> SourceResult<()> {
    for (expr, value) in bindings {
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
    /// The value does not fit the pattern. Holds the error that `let` and
    /// destructuring assignment report for it.
    No(SourceDiagnostic),
}

/// What a pattern leaf other than an identifier stands for.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(crate) enum Leaves {
    /// An expression to bind or assign to, as in `let` and destructuring
    /// assignment.
    Targets,
    /// A literal the value must equal, as in a match arm.
    Literals,
}

/// Whether a value fits a pattern, and if not, the error describing why.
type Fit = Result<(), SourceDiagnostic>;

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
/// mismatch leaves no partial bindings behind. Fails only if evaluating a
/// literal fails.
pub(crate) fn match_pattern<'a>(
    vm: &mut Vm,
    pattern: ast::Pattern<'a>,
    value: Value,
    leaves: Leaves,
) -> SourceResult<Matched<'a>> {
    let mut bindings = Bindings::new();
    Ok(match collect(vm, pattern, value, leaves, &mut bindings)? {
        Ok(()) => Matched::Yes(bindings),
        Err(diag) => Matched::No(diag),
    })
}

/// Collects the bindings of `pattern` into `out`, stopping at the first part
/// of `value` that does not fit.
fn collect<'a>(
    vm: &mut Vm,
    pattern: ast::Pattern<'a>,
    value: Value,
    leaves: Leaves,
    out: &mut Bindings<'a>,
) -> SourceResult<Fit> {
    match pattern {
        ast::Pattern::Normal(ast::Expr::Ident(ident)) => {
            out.push((ast::Expr::Ident(ident), value));
        }
        ast::Pattern::Normal(expr) => match leaves {
            Leaves::Targets => out.push((expr, value)),
            Leaves::Literals => {
                if !ops::equal(&value, &expr.eval(vm)?) {
                    return Ok(Err(error!(expr.span(), "value does not match")));
                }
            }
        },
        ast::Pattern::Placeholder(_) => {}
        ast::Pattern::Parenthesized(parenthesized) => {
            return collect(vm, parenthesized.pattern(), value, leaves, out);
        }
        ast::Pattern::Destructuring(destruct) => {
            return match value {
                Value::Array(value) => collect_array(vm, destruct, value, leaves, out),
                Value::Dict(value) => collect_dict(vm, destruct, value, leaves, out),
                _ => Ok(Err(error!(pattern.span(), "cannot destructure {}", value.ty()))),
            };
        }
        ast::Pattern::Typed(typed) => {
            let pattern = eval_hint(vm, typed.hint())?;
            let styles = vm.context.styles().ok();
            let value = match leaves {
                Leaves::Targets => pattern.cast(value, styles).at(typed.span())?,
                Leaves::Literals if pattern.test(&value, styles) => value,
                Leaves::Literals => {
                    return Ok(Err(error!(typed.span(), "value does not match")));
                }
            };
            return collect(vm, typed.pattern(), value, leaves, out);
        }
        ast::Pattern::Or(or) => {
            let start = out.len();
            let mut fit = Ok(());
            for alternative in or.alternatives() {
                out.truncate(start);
                fit = collect(vm, alternative, value.clone(), leaves, out)?;
                if fit.is_ok() {
                    break;
                }
            }
            return Ok(fit);
        }
    }
    Ok(Ok(()))
}

fn collect_array<'a>(
    vm: &mut Vm,
    destruct: ast::Destructuring<'a>,
    value: Array,
    leaves: Leaves,
    out: &mut Bindings<'a>,
) -> SourceResult<Fit> {
    let len = value.as_slice().len();
    let mut i = 0;

    for p in destruct.items() {
        match p {
            ast::DestructuringItem::Pattern(pattern) => {
                let Ok(v) = value.at(i as i64, None) else {
                    return Ok(Err(wrong_number_of_elements(destruct, len)));
                };
                if let Err(diag) = collect(vm, pattern, v, leaves, out)? {
                    return Ok(Err(diag));
                }
                i += 1;
            }
            ast::DestructuringItem::Spread(spread) => {
                let sink_size = (1 + len).checked_sub(destruct.items().count());
                let sink = sink_size.and_then(|s| value.as_slice().get(i..i + s));
                let (Some(sink_size), Some(sink)) = (sink_size, sink) else {
                    return Ok(Err(wrong_number_of_elements(destruct, len)));
                };
                if let Some(expr) = spread.sink_expr() {
                    out.push((expr, Value::Array(sink.into())));
                }
                i += sink_size;
            }
            ast::DestructuringItem::Named(named) => {
                return Ok(Err(error!(
                    named.span(),
                    "cannot destructure named pattern from an array"
                )));
            }
        }
    }

    if i < len {
        return Ok(Err(wrong_number_of_elements(destruct, len)));
    }

    Ok(Ok(()))
}

fn collect_dict<'a>(
    vm: &mut Vm,
    destruct: ast::Destructuring<'a>,
    dict: Dict,
    leaves: Leaves,
    out: &mut Bindings<'a>,
) -> SourceResult<Fit> {
    let mut sink = None;
    let mut used = FxHashSet::default();

    for p in destruct.items() {
        match p {
            // Shorthand for a direct identifier, maybe with a type hint.
            ast::DestructuringItem::Pattern(pattern) => {
                let Some(ident) = shorthand(pattern) else {
                    return Ok(Err(error!(
                        pattern.span(),
                        "cannot destructure unnamed pattern from dictionary"
                    )));
                };
                let v = match dict.get(&ident) {
                    Ok(v) => v.clone(),
                    Err(message) => {
                        return Ok(Err(SourceDiagnostic::error(ident.span(), message)));
                    }
                };
                if let Err(diag) = collect(vm, pattern, v, leaves, out)? {
                    return Ok(Err(diag));
                }
                used.insert(ident.get().clone());
            }
            ast::DestructuringItem::Named(named) => {
                let name = named.name();
                let v = match dict.get(&name) {
                    Ok(v) => v.clone(),
                    Err(message) => {
                        return Ok(Err(SourceDiagnostic::error(name.span(), message)));
                    }
                };
                if let Err(diag) = collect(vm, named.pattern(), v, leaves, out)? {
                    return Ok(Err(diag));
                }
                used.insert(name.get().clone());
            }
            ast::DestructuringItem::Spread(spread) => sink = spread.sink_expr(),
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

    Ok(Ok(()))
}

/// The key that a shorthand item in a dictionary destructuring binds: `a`
/// or `a is int`.
fn shorthand(pattern: ast::Pattern) -> Option<ast::Ident> {
    match pattern {
        ast::Pattern::Normal(ast::Expr::Ident(ident)) => Some(ident),
        ast::Pattern::Typed(typed) => shorthand(typed.pattern()),
        _ => None,
    }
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
