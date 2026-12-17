use comemo::Track;
use ecow::{EcoString, EcoVec, eco_vec};
use rustc_hash::FxHashSet;
use typst::foundations::{AsOutput, Decimal, Label, Styles, Value, WorldBindingExt};
use typst::model::{BibliographyElem, FigureElem};
use typst::syntax::{LinkedNode, SyntaxKind, ast};
use typst_layout::PagedDocument;

use crate::IdeWorld;

/// Try to determine a set of possible values for an expression.
pub fn analyze_expr(
    world: &dyn IdeWorld,
    node: &LinkedNode,
) -> EcoVec<(Value, Option<Styles>)> {
    let Some(expr) = node.cast::<ast::Expr>() else {
        return eco_vec![];
    };

    if let Some(literal_value) = eval_literal(expr) {
        // Shortcut literal values to avoid doing a full compilation with
        // `typst::trace`.
        eco_vec![(literal_value, None)]
    } else if node.kind() == SyntaxKind::Contextual
        && let Some(child) = node.children().next_back()
    {
        // Analyze the value of a context expression instead of just returning
        // opaque content.
        analyze_expr(world, &child)
    } else if let Some(parent) = node.parent()
        && matches!(parent.kind(), SyntaxKind::FieldAccess | SyntaxKind::MathFieldAccess)
        && node.index() > 0
    {
        // Analyze a whole field access instead of trying to analyze the field
        // itself.
        analyze_expr(world, parent)
    } else {
        typst::trace::<PagedDocument>(world.upcast(), node.span())
    }
}

/// Try to evaluate a literal expression. If a literal is invalid (like an
/// overflowing integer), just returns `None`.
fn eval_literal(expr: ast::Expr) -> Option<Value> {
    Some(match expr {
        // Literals that are always valid.
        ast::Expr::None(_) => Value::None,
        ast::Expr::Auto(_) => Value::Auto,
        ast::Expr::Bool(v) => Value::Bool(v.get()),
        ast::Expr::Float(v) => Value::Float(v.get()),
        ast::Expr::Numeric(v) => Value::numeric(v.get()),
        ast::Expr::Str(v) => Value::Str(v.get().into()),
        // Literals that may be invalid.
        ast::Expr::Int(v) => Value::Int(v.get().ok()?),
        ast::Expr::Decimal(v) => Value::Decimal(v.number_text().parse::<Decimal>().ok()?),
        // Non-literals.
        _ => {
            assert!(!expr.is_literal());
            return None;
        }
    })
}

/// Tries to determine a single value for an expression with tracing, falling
/// back to a standard library definition, if applicable.
///
/// This gives us best-effort results in dead code.
pub fn analyze_expr_with_fallback(
    world: &dyn IdeWorld,
    node: &LinkedNode,
) -> Option<Value> {
    if let Some((value, _)) = analyze_expr(world, node).into_iter().next() {
        return Some(value);
    }

    let globals = crate::utils::globals(world, node);
    let guard = world.silent_binding_guard();
    let value = match node.cast::<ast::Expr>()? {
        ast::Expr::Ident(ident) => globals.get(&ident)?.read(&guard).ok()?,
        ast::Expr::FieldAccess(access) => match access.target() {
            ast::Expr::Ident(target) => globals
                .get(&target)?
                .read(&guard)
                .ok()?
                .scope()?
                .get(&access.field())?
                .read(&guard)
                .ok()?,
            _ => return None,
        },
        _ => return None,
    };

    Some(value.clone())
}

/// Tries to load a module from the given `source` node.
pub fn analyze_import(world: &dyn IdeWorld, source: &LinkedNode) -> Option<Value> {
    // Use span in the node for resolving imports with relative paths.
    let source_span = source.span();
    let (source, _) = analyze_expr(world, source).into_iter().next()?;
    if source.scope().is_some() {
        return Some(source);
    }

    let Value::Str(path) = source else { return None };

    crate::utils::with_engine(world, |engine| {
        typst_eval::import(engine, &path, source_span).ok().map(Value::Module)
    })
}

/// Find all labels and details for them.
///
/// Returns:
/// - All labels and descriptions for them, if available
/// - A split offset: All labels before this offset belong to nodes, all after
///   belong to a bibliography.
///
/// Note: When multiple labels in the document have the same identifier,
/// this only returns the first one.
pub fn analyze_labels(output: impl AsOutput) -> (Vec<(Label, Option<EcoString>)>, usize) {
    let introspector = output.as_output().introspector();

    let mut output = vec![];
    let mut seen_labels = FxHashSet::default();

    // Labels in the document.
    for elem in introspector.query_labelled() {
        let Some(label) = elem.label() else { continue };
        if !seen_labels.insert(label) {
            continue;
        }

        let details = elem
            .to_packed::<FigureElem>()
            .and_then(|figure| match figure.caption.as_option() {
                Some(Some(caption)) => Some(caption.pack_ref()),
                _ => None,
            })
            .unwrap_or(&elem)
            .get_by_name("body")
            .ok()
            .and_then(|field| match field {
                Value::Content(content) => Some(content),
                _ => None,
            })
            .as_ref()
            .unwrap_or(&elem)
            .plain_text();
        output.push((label, Some(details)));
    }

    let split = output.len();

    // Bibliography keys.
    output.extend(BibliographyElem::keys(introspector.track()));

    (output, split)
}
