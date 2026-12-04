use ecow::eco_format;
use typst_library::diag::{At, SourceResult, warning};
use typst_library::foundations::{Content, NativeElement, Symbol, SymbolElem, Value};
use typst_library::math::{
    AlignPointElem, AttachElem, EquationElem, FracElem, LrElem, PrimesElem, RootElem,
};
use typst_library::text::TextElem;
use typst_syntax::SyntaxKind;
use typst_syntax::ast::{self, AstNode};

use crate::{Eval, Vm};

impl Eval for ast::Equation<'_> {
    type Output = Content;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let body = self.body().eval(vm)?;
        let block = self.block();
        if self.has_inconsistent_spacing() {
            vm.engine.sink.warn(warning!(
                self.span(),
                "inconsistent spacing next to opening and closing dollar signs";
                hint: "a block-level equation requires whitespace both after the \
                       opening dollar sign and before the closing dollar sign";
                hint: "an inline equation should not have whitespace on either side";
                hint: "this is being treated as an inline equation";
            ));
        }
        Ok(EquationElem::new(body).with_block(block).pack())
    }
}

impl Eval for ast::Math<'_> {
    type Output = Content;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        Ok(Content::sequence(
            self.exprs()
                .map(|expr| expr.eval_display(vm))
                .collect::<SourceResult<Vec<_>>>()?,
        ))
    }
}

impl Eval for ast::MathLetter<'_> {
    type Output = Content;

    fn eval(self, _: &mut Vm) -> SourceResult<Self::Output> {
        Ok(SymbolElem::packed(self.get().clone()))
    }
}

impl Eval for ast::MathSymbol<'_> {
    type Output = Content;

    fn eval(self, _: &mut Vm) -> SourceResult<Self::Output> {
        Ok(SymbolElem::packed(self.get().clone()))
    }
}

impl Eval for ast::MathNumber<'_> {
    type Output = Content;

    fn eval(self, _: &mut Vm) -> SourceResult<Self::Output> {
        Ok(TextElem::packed(self.get().clone()))
    }
}

impl Eval for ast::MathIdent<'_> {
    type Output = Value;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let span = self.span();
        Ok(vm
            .scopes
            .get_in_math(&self, vm.engine.binding_guard(span))
            .at(span)?
            .clone())
    }
}

impl Eval for ast::MathFieldAccess<'_> {
    type Output = Value;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let target = self.target().eval(vm)?;
        let field = self.field();
        crate::code::access_field(vm, target, field.as_str(), field.span())
    }
}

impl Eval for ast::MathAccess<'_> {
    type Output = Value;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let value = match self {
            ast::MathAccess::MathIdent(ident) => ident.eval(vm)?,
            ast::MathAccess::MathFieldAccess(access) => access.eval(vm)?,
        };
        // We need to call `trace_at` for the value because we did not evaluate
        // via `ast::Expr::eval()`.
        vm.trace_at(self.span(), &value);
        Ok(value)
    }
}

impl Eval for ast::MathShorthand<'_> {
    type Output = Value;

    fn eval(self, _: &mut Vm) -> SourceResult<Self::Output> {
        Ok(Value::Symbol(Symbol::runtime_char(self.get())))
    }
}

impl Eval for ast::MathAlignPoint<'_> {
    type Output = Content;

    fn eval(self, _: &mut Vm) -> SourceResult<Self::Output> {
        Ok(AlignPointElem::shared().clone())
    }
}

impl Eval for ast::MathOpening<'_> {
    type Output = Content;

    fn eval(self, _: &mut Vm) -> SourceResult<Self::Output> {
        // This is mainly used for an unpaired delimiter like `$ ( $`.
        Ok(SymbolElem::packed(self.get()))
    }
}

impl Eval for ast::MathClosing<'_> {
    type Output = Content;

    fn eval(self, _: &mut Vm) -> SourceResult<Self::Output> {
        // This is mainly used for an unpaired delimiter like `$ ) $`.
        Ok(SymbolElem::packed(self.get()))
    }
}

impl Eval for ast::MathDelimited<'_> {
    type Output = Content;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let open = {
            let delim = self.open();
            delim.eval(vm)?.spanned(delim.span())
        };
        let body = self.body().eval(vm)?;
        let close = {
            let delim = self.close();
            delim.eval(vm)?.spanned(delim.span())
        };

        Ok(LrElem::new(open + body + close).pack())
    }
}

impl Eval for ast::MathAttach<'_> {
    type Output = Content;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let base = self.base().eval_display(vm)?;
        let mut elem = AttachElem::new(base);
        warn_missing_attachments(vm, self);

        if let Some(expr) = self.top() {
            elem.t.set(Some(expr.eval_display(vm)?));
        }

        // Always attach primes in scripts style (not limits style),
        // i.e. at the top-right corner.
        if let Some(primes) = self.primes() {
            elem.tr.set(Some(primes.eval(vm)?));
        }

        if let Some(expr) = self.bottom() {
            elem.b.set(Some(expr.eval_display(vm)?));
        }

        Ok(elem.pack())
    }
}

/// Warns about attachment operators without an operand. The parser leaves a
/// line break or alignment point after an attachment operator alone instead of
/// attaching it: `$a_ \ b$`.
fn warn_missing_attachments(vm: &mut Vm, attach: ast::MathAttach) {
    // Embedded code expressions start with a hash outside of the expression.
    let mut children = attach
        .to_untyped()
        .children()
        .filter(|n| !n.kind().is_trivia() && n.kind() != SyntaxKind::Hash);
    while let Some(child) = children.next() {
        let script = match child.kind() {
            SyntaxKind::Underscore => "subscript",
            SyntaxKind::Hat => "superscript",
            _ => continue,
        };
        if children
            .clone()
            .next()
            .is_none_or(|next| next.cast::<ast::Expr>().is_none())
        {
            vm.engine.sink.warn(warning!(
                child.span(),
                "missing {script}";
                hint: "line breaks and alignment points are not attached";
                hint: "to display the operator as text, escape it: `\\{}`",
                    child.leaf_text();
            ));
        }
    }
}

impl Eval for ast::MathPrimes<'_> {
    type Output = Content;

    fn eval(self, _: &mut Vm) -> SourceResult<Self::Output> {
        Ok(PrimesElem::new(self.count()).pack())
    }
}

impl Eval for ast::MathFrac<'_> {
    type Output = Content;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        let num_expr = self.num();
        let num = num_expr.eval_display(vm)?;
        let denom_expr = self.denom();
        let denom = denom_expr.eval_display(vm)?;

        let num_depar =
            matches!(num_expr, ast::Expr::Math(math) if math.was_deparenthesized());
        let denom_depar =
            matches!(denom_expr, ast::Expr::Math(math) if math.was_deparenthesized());

        Ok(FracElem::new(num, denom)
            .with_num_deparenthesized(num_depar)
            .with_denom_deparenthesized(denom_depar)
            .pack())
    }
}

impl Eval for ast::MathRoot<'_> {
    type Output = Content;

    fn eval(self, vm: &mut Vm) -> SourceResult<Self::Output> {
        // Use `TextElem` to match `MathNumber` above.
        let index = self.index().map(|i| TextElem::packed(eco_format!("{i}")));
        let radicand = self.radicand().eval_display(vm)?;
        Ok(RootElem::new(radicand).with_index(index).pack())
    }
}

trait ExprExt {
    fn eval_display(&self, vm: &mut Vm) -> SourceResult<Content>;
}

impl ExprExt for ast::Expr<'_> {
    fn eval_display(&self, vm: &mut Vm) -> SourceResult<Content> {
        Ok(self.eval(vm)?.display().spanned(self.span()))
    }
}
