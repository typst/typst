use ecow::{EcoString, eco_format};
use rustc_hash::FxHashSet;
use typst_library::diag::SourceDiagnostic;
use typst_syntax::ast::AstNode;
use typst_syntax::{LinkedNode, Source, Span, SyntaxKind, ast};

use crate::walk;

pub const DOCS: &str = "\
A label that no reference, query, or show rule in the project uses.

Labels on content only matter when something refers to them, so an unused \
label may point to a reference with a typo. This rule is off by default, as \
labels are also used by templates and packages the linter does not see.";

pub fn check(sources: &[Source], sink: &mut Vec<SourceDiagnostic>) {
    let mut attached: Vec<(EcoString, Span)> = vec![];
    let mut used: FxHashSet<EcoString> = FxHashSet::default();

    for source in sources {
        walk(&LinkedNode::new(source.root()), &mut |node| {
            if let Some(label) = node.cast::<ast::Label>() {
                let name = EcoString::from(label.get());
                if node.parent_kind() == Some(SyntaxKind::Markup) {
                    attached.push((name, label.span()));
                } else {
                    used.insert(name);
                }
            } else if let Some(reference) = node.cast::<ast::Ref>() {
                used.insert(reference.target().into());
            } else if let Some(name) = label_call(node) {
                used.insert(name);
            }
        });
    }

    for (name, span) in attached {
        if !used.contains(&name) {
            sink.push(
                SourceDiagnostic::warning(
                    span,
                    eco_format!("label `<{name}>` is never used"),
                )
                .with_hint(eco_format!("refer to it with `@{name}` or remove it")),
            );
        }
    }
}

/// The name in a `label("name")` call.
fn label_call(node: &LinkedNode) -> Option<EcoString> {
    let call = node.cast::<ast::FuncCall>()?;
    let ast::Expr::Ident(callee) = call.callee() else { return None };
    if callee.get() != "label" {
        return None;
    }
    match call.args().items().next()? {
        ast::Arg::Pos(ast::Expr::Str(name)) => Some(name.get()),
        _ => None,
    }
}
