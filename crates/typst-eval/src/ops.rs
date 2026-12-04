use ecow::eco_format;
use typst_library::diag::{At, HintedStrResult, SourceResult, bail, error};
use typst_library::foundations::{IntoValue, NormalBindingGuard, Pattern, Value, ops};
use typst_syntax::Span;
use typst_syntax::ast::{self, AstNode};

use crate::{Access, Eval, Vm, access_dict};

impl Eval for ast::Unary<'_> {
    type Output = Value;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let expr = self.expr();
        let value = expr.eval(vm).map_err(|err| {
            overflowing_int_negation_error(self, expr).err().unwrap_or(err)
        })?;
        let result = match self.op() {
            ast::UnOp::Pos => ops::pos(value),
            ast::UnOp::Neg => ops::neg(value),
            ast::UnOp::Not => ops::not(value),
        };
        result.at(self.span())
    }
}

impl Eval for ast::Binary<'_> {
    type Output = Value;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        match self.op() {
            ast::BinOp::Add => apply_binary(self, vm, ops::add),
            ast::BinOp::Sub => apply_binary(self, vm, ops::sub),
            ast::BinOp::Mul => apply_binary(self, vm, ops::mul),
            ast::BinOp::Div => apply_binary(self, vm, ops::div),
            ast::BinOp::And => apply_binary(self, vm, ops::and),
            ast::BinOp::Or => apply_binary(self, vm, ops::or),
            ast::BinOp::Eq => apply_binary(self, vm, ops::eq),
            ast::BinOp::Neq => apply_binary(self, vm, ops::neq),
            ast::BinOp::Lt => apply_binary(self, vm, ops::lt),
            ast::BinOp::Leq => apply_binary(self, vm, ops::leq),
            ast::BinOp::Gt => apply_binary(self, vm, ops::gt),
            ast::BinOp::Geq => apply_binary(self, vm, ops::geq),
            ast::BinOp::In => {
                apply_binary_with(self, vm, |guard, a, b| ops::in_(guard, a, b))
            }
            ast::BinOp::NotIn => {
                apply_binary_with(self, vm, |guard, a, b| ops::not_in(guard, a, b))
            }
            ast::BinOp::Is => apply_is(self, vm, true),
            ast::BinOp::IsNot => apply_is(self, vm, false),
            ast::BinOp::Union => apply_binary(self, vm, ops::union),
            ast::BinOp::Assign => apply_assignment(self, vm, |_, b| Ok(b)),
            ast::BinOp::AddAssign => apply_assignment(self, vm, ops::add),
            ast::BinOp::SubAssign => apply_assignment(self, vm, ops::sub),
            ast::BinOp::MulAssign => apply_assignment(self, vm, ops::mul),
            ast::BinOp::DivAssign => apply_assignment(self, vm, ops::div),
        }
    }
}

/// Apply a basic binary operation.
fn apply_binary(
    binary: ast::Binary,
    vm: &mut Vm,
    op: fn(Value, Value) -> HintedStrResult<Value>,
) -> SourceResult<Value> {
    let lhs = binary.lhs().eval(vm)?;

    // Short-circuit boolean operations.
    if (binary.op() == ast::BinOp::And && lhs == false.into_value())
        || (binary.op() == ast::BinOp::Or && lhs == true.into_value())
    {
        return Ok(lhs);
    }

    let rhs = binary.rhs().eval(vm)?;
    op(lhs, rhs).at(binary.span())
}

/// Apply a basic binary operation with a [`BindingGuard`].
///
/// [`BindingGuard`]: typst_library::foundations::BindingGuard
fn apply_binary_with(
    binary: ast::Binary,
    vm: &mut Vm,
    op: fn(NormalBindingGuard, Value, Value) -> HintedStrResult<Value>,
) -> SourceResult<Value> {
    let lhs = binary.lhs().eval(vm)?;
    let rhs = binary.rhs().eval(vm)?;
    op(vm.engine.binding_guard(Span::detached()), lhs, rhs).at(binary.span())
}

/// Test a value against a pattern with `is` or `is not`.
fn apply_is(binary: ast::Binary, vm: &mut Vm, expected: bool) -> SourceResult<Value> {
    let lhs = binary.lhs().eval(vm)?;
    let rhs = binary.rhs();
    let pattern = Pattern::new(rhs.eval(vm)?).at(rhs.span())?;
    Ok(Value::Bool(pattern.test(&lhs, vm.context.styles().ok()) == expected))
}

/// Apply an assignment operation.
fn apply_assignment(
    binary: ast::Binary,
    vm: &mut Vm,
    op: fn(Value, Value) -> HintedStrResult<Value>,
) -> SourceResult<Value> {
    let rhs = binary.rhs().eval(vm)?;
    let lhs = binary.lhs();

    // An assignment to a dictionary field is different from a normal access
    // since it can create the field instead of just modifying it.
    if binary.op() == ast::BinOp::Assign
        && let ast::Expr::FieldAccess(access) = lhs
    {
        let dict = access_dict(vm, access)?;
        dict.insert(access.field().get().clone().into(), rhs);
        return Ok(Value::None);
    }

    let location = binary.lhs().access(vm)?;
    let lhs = std::mem::take(&mut *location);
    *location = op(lhs, rhs).at(binary.span())?;
    Ok(Value::None)
}

/// Error for an overflowing positive integer that was negated.
#[cold]
fn overflowing_int_negation_error(
    unary: ast::Unary,
    expr: ast::Expr,
) -> SourceResult<()> {
    if let ast::Expr::Int(int) = expr
        && unary.op() == ast::UnOp::Neg
        && let Err(ast::IntLiteralError::PosOverflow { base, max_plus_one }) = int.get()
    {
        if max_plus_one {
            bail!(
                unary.span(),
                "cannot write minimum integer manually";
                hint: "Typst integers are always initially positive";
                hint: "2^63 does not fit into a signed 64-bit integer";
                hint: "try writing `int.min`";
            );
        } else {
            let mut error = error!(
                unary.span(),
                "integer value is too small";
                hint: "value does not fit into a signed 64-bit integer";
            );
            if base.is_none() {
                error.hint(
                    "a floating point number could approximately represent this value",
                );
                error.hint(eco_format!(
                    "you can use a floating point number by appending a dot: `{}.`",
                    expr.to_untyped().leaf_text()
                ));
            }
            bail!(error);
        }
    }
    Ok(())
}
