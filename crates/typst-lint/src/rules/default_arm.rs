use typst_library::diag::SourceDiagnostic;
use typst_syntax::ast::AstNode;
use typst_syntax::{LinkedNode, SyntaxKind, ast};

use crate::{File, walk};

pub const DOCS: &str = "\
A `match` without an arm that matches every value.

When no arm matches, a `match` silently returns `none`. An explicit \
`_ => ..` arm documents what should happen with other values.";

pub fn check(file: &File, sink: &mut Vec<SourceDiagnostic>) {
    walk(&LinkedNode::new(file.source.root()), &mut |node| {
        let Some(expr) = node.cast::<ast::MatchExpr>() else { return };
        let arms: Vec<ast::MatchArm> =
            expr.arms().filter(|arm| arm.guard().is_none()).collect();
        if arms.iter().any(|arm| catches_all(arm.pattern())) || covers_bools(&arms) {
            return;
        }
        let span = node
            .children()
            .find(|child| child.kind() == SyntaxKind::Match)
            .map_or(expr.span(), |keyword| keyword.span());
        sink.push(
            SourceDiagnostic::warning(span, "`match` has no `_` arm")
                .with_hint("if no arm matches, the result is `none`")
                .with_hint("add a `_ => ..` arm to handle all other values"),
        );
    });
}

/// Whether a pattern matches every value.
fn catches_all(pattern: ast::Pattern) -> bool {
    match pattern {
        ast::Pattern::Placeholder(_) | ast::Pattern::Normal(ast::Expr::Ident(_)) => true,
        ast::Pattern::Parenthesized(parenthesized) => {
            catches_all(parenthesized.pattern())
        }
        ast::Pattern::Or(or) => or.alternatives().any(catches_all),
        _ => false,
    }
}

/// Whether unguarded arms match both `true` and `false`.
fn covers_bools(arms: &[ast::MatchArm]) -> bool {
    let mut seen = [false; 2];
    for arm in arms {
        mark_bools(arm.pattern(), &mut seen);
    }
    seen == [true; 2]
}

fn mark_bools(pattern: ast::Pattern, seen: &mut [bool; 2]) {
    match pattern {
        ast::Pattern::Normal(ast::Expr::Bool(value)) => seen[value.get() as usize] = true,
        ast::Pattern::Parenthesized(parenthesized) => {
            mark_bools(parenthesized.pattern(), seen);
        }
        ast::Pattern::Or(or) => or.alternatives().for_each(|alt| mark_bools(alt, seen)),
        _ => {}
    }
}
