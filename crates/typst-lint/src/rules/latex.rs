use ecow::eco_format;
use typst_library::diag::SourceDiagnostic;

use super::scope::resolve;
use crate::File;

pub const DOCS: &str = "\
A LaTeX command name in math that Typst does not define.

Typst names many symbols differently than LaTeX does, so `$a cdot b$` fails \
with an unknown variable. This rule suggests the Typst name.";

/// LaTeX command names that are no Typst math symbols, with the Typst symbol
/// that replaces each.
pub const COMMANDS: &[(&str, &str)] = &[
    ("cdot", "dot.op"),
    ("cdots", "dots.h.c"),
    ("ldots", "dots.h"),
    ("vdots", "dots.v"),
    ("ddots", "dots.down"),
    ("infty", "infinity"),
    ("leq", "lt.eq"),
    ("geq", "gt.eq"),
    ("neq", "eq.not"),
    ("pm", "plus.minus"),
    ("mp", "minus.plus"),
    ("rightarrow", "arrow.r"),
    ("leftarrow", "arrow.l"),
    ("Rightarrow", "arrow.r.double"),
    ("Leftarrow", "arrow.l.double"),
    ("leftrightarrow", "arrow.l.r"),
    ("subseteq", "subset.eq"),
    ("supseteq", "supset.eq"),
    ("notin", "in.not"),
    ("cup", "union"),
    ("varepsilon", "epsilon.alt"),
    ("varphi", "phi.alt"),
    ("mathbb", "bb"),
    ("mathcal", "cal"),
    ("mathbf", "bold"),
    ("mathrm", "upright"),
];

pub fn check(file: &File, sink: &mut Vec<SourceDiagnostic>) {
    for (name, span) in resolve(file.source.root(), file.is_main).free_math {
        let Some((_, typst)) = COMMANDS.iter().find(|(latex, _)| *latex == name) else {
            continue;
        };
        sink.push(
            SourceDiagnostic::warning(
                span,
                eco_format!("`{name}` is a LaTeX command, not a Typst symbol"),
            )
            .with_hint(eco_format!("use `{typst}` instead")),
        );
    }
}
