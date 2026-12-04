use ecow::eco_format;
use typst_library::diag::SourceDiagnostic;

use super::scope::{Kind, resolve};
use crate::File;

pub const BINDING_DOCS: &str = "\
A `let` binding that nothing uses.

Unused bindings are often left over from an edit or hint at a typo in a later \
use. Top-level bindings are only reported in the entry point, as other files \
may import the top-level bindings of the files they import. Prefix a name \
with an underscore to keep it anyway.";

pub const IMPORT_DOCS: &str = "\
An imported module or item that nothing uses.

Top-level imports are only reported in the entry point, as other files may \
import the names that a file imports.";

pub fn check_bindings(file: &File, sink: &mut Vec<SourceDiagnostic>) {
    check(file, Kind::Let, sink);
}

pub fn check_imports(file: &File, sink: &mut Vec<SourceDiagnostic>) {
    check(file, Kind::Import, sink);
}

fn check(file: &File, kind: Kind, sink: &mut Vec<SourceDiagnostic>) {
    let resolution = resolve(file.source.root(), file.is_main);
    for def in resolution.unused {
        if def.kind != kind || def.name.starts_with('_') {
            continue;
        }
        sink.push(match kind {
            Kind::Import => SourceDiagnostic::warning(
                def.span,
                eco_format!("unused import `{}`", def.name),
            )
            .with_hint("remove it if it is not needed"),
            _ => SourceDiagnostic::warning(
                def.span,
                eco_format!("unused binding `{}`", def.name),
            )
            .with_hint(eco_format!(
                "if this is intentional, prefix it with an underscore: `_{}`",
                def.name
            )),
        });
    }
}
