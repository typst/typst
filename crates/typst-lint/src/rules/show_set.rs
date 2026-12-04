use ecow::{EcoString, eco_format};
use typst_library::diag::SourceDiagnostic;
use typst_syntax::ast::AstNode;
use typst_syntax::{LinkedNode, ast};

use super::block_exprs;
use crate::{File, walk};

pub const DOCS: &str = "\
A show rule whose function only applies set rules, which a show-set rule does.

`show heading: it => { set text(red); it }` is better written as \
`show heading: set text(red)`. Show-set rules are shorter and also style the \
fields of the shown element itself.";

pub fn check(file: &File, sink: &mut Vec<SourceDiagnostic>) {
    walk(&LinkedNode::new(file.source.root()), &mut |node| {
        let Some(rule) = node.cast::<ast::ShowRule>() else { return };
        let Some(sets) = only_sets(rule.transform()) else { return };
        let replacements: Vec<EcoString> = sets
            .iter()
            .map(|set| {
                let set = set.to_untyped().full_text();
                match rule.selector() {
                    Some(selector) => {
                        eco_format!("show {}: {set}", selector.to_untyped().full_text())
                    }
                    None => set,
                }
            })
            .collect();
        let hint = match replacements.as_slice() {
            [single] => eco_format!("use `{single}`"),
            _ => eco_format!(
                "use one show-set rule per set rule: `{}`",
                replacements.join("`, `")
            ),
        };
        sink.push(
            SourceDiagnostic::warning(
                rule.transform().span(),
                "this show rule can be a show-set rule",
            )
            .with_hint(hint),
        );
    });
}

/// The set rules of a transform like `it => { set text(red); it }` that
/// applies set rules and then returns its parameter unchanged.
fn only_sets(transform: ast::Expr) -> Option<Vec<ast::SetRule>> {
    let ast::Expr::Closure(closure) = transform else { return None };
    let mut params = closure.params().children();
    let (Some(ast::Param::Pos(ast::Pattern::Normal(ast::Expr::Ident(param)))), None) =
        (params.next(), params.next())
    else {
        return None;
    };
    let exprs = block_exprs(closure.body())?;
    let [sets @ .., ast::Expr::Ident(last)] = exprs.as_slice() else { return None };
    if sets.is_empty() || last.get() != param.get() {
        return None;
    }
    sets.iter()
        .map(|expr| match expr {
            ast::Expr::SetRule(set) => Some(*set),
            _ => None,
        })
        .collect()
}
