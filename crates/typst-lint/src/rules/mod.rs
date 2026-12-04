mod default_arm;
mod if_set;
mod labels;
mod latex;
mod scope;
mod show_set;
mod unused;

#[cfg(test)]
pub use self::latex::COMMANDS as LATEX_COMMANDS;

use typst_syntax::ast;

use crate::{Check, Level, Rule};

/// All lint rules.
pub static RULES: &[Rule] = &[
    Rule {
        id: "if-set",
        level: Level::Warn,
        docs: if_set::DOCS,
        check: Check::File(if_set::check),
    },
    Rule {
        id: "show-set",
        level: Level::Warn,
        docs: show_set::DOCS,
        check: Check::File(show_set::check),
    },
    Rule {
        id: "unused-binding",
        level: Level::Warn,
        docs: unused::BINDING_DOCS,
        check: Check::File(unused::check_bindings),
    },
    Rule {
        id: "unused-import",
        level: Level::Warn,
        docs: unused::IMPORT_DOCS,
        check: Check::File(unused::check_imports),
    },
    Rule {
        id: "latex-command",
        level: Level::Warn,
        docs: latex::DOCS,
        check: Check::File(latex::check),
    },
    Rule {
        id: "missing-default-arm",
        level: Level::Warn,
        docs: default_arm::DOCS,
        check: Check::File(default_arm::check),
    },
    Rule {
        id: "unreferenced-label",
        level: Level::Allow,
        docs: labels::DOCS,
        check: Check::Project(labels::check),
    },
    Rule {
        id: "unknown-font",
        level: Level::Warn,
        docs: "\
A font family that is not installed.

The compiler falls back to another font, so the document may look different \
on another machine. Make the font available with `--font-path`.",
        check: Check::Compiler("unknown font family:"),
    },
    Rule {
        id: "missing-glyph",
        level: Level::Warn,
        docs: "\
Text that no available font can render.

The text shows up as boxes or blank space. Add a font that covers these \
characters to the font fallback list.",
        check: Check::Compiler("no font could render"),
    },
    Rule {
        id: "non-math-font",
        level: Level::Warn,
        docs: "\
A math font family that lacks the tables math layout needs.

Equations lay out poorly with such a font. Use a math font like \
`New Computer Modern Math`.",
        check: Check::Compiler("font family is not designed for math:"),
    },
];

/// The expressions of a code or content block, without the spaces between
/// markup expressions.
fn block_exprs(body: ast::Expr) -> Option<Vec<ast::Expr>> {
    match body {
        ast::Expr::CodeBlock(block) => Some(block.body().exprs().collect()),
        ast::Expr::ContentBlock(block) => Some(
            block
                .body()
                .exprs()
                .filter(|expr| {
                    !matches!(expr, ast::Expr::Space(_) | ast::Expr::Parbreak(_))
                })
                .collect(),
        ),
        _ => None,
    }
}
