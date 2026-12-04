use std::path::Path;

use ecow::eco_format;
use typst::World;
use typst::diag::{HintedStrResult, Severity, StrResult, Warned};
use typst_bundle::Bundle;
use typst_html::HtmlDocument;
use typst_layout::PagedDocument;
use typst_lint::{Config, Lint, RULES};

use crate::args::{CheckCommand, DiagnosticFormat, Target};
use crate::compile::print_diagnostics;
use crate::world::SystemWorld;
use crate::{set_failed, terminal};

/// Execute a check command.
pub fn check(command: &'static CheckCommand) -> HintedStrResult<()> {
    if command.list_lints {
        list_lints();
        return Ok(());
    }

    let mut world =
        SystemWorld::new(command.input.as_ref(), &command.world, &command.process)?;
    world.source(world.main()).map_err(|err| err.to_string())?;

    let Warned { output, warnings } = match command.target {
        Target::Paged => typst::compile::<PagedDocument>(&world).map(drop),
        Target::Html => typst::compile::<HtmlDocument>(&world).map(drop),
        Target::Bundle => typst::compile::<Bundle>(&world).map(drop),
    };
    let errors = output.err().unwrap_or_default();

    let (lints, warnings) = if command.lint {
        let config = read_config(&world.root().join("typst.toml"))?;
        let sources = world.project_sources();
        let linted = typst_lint::lint_project(&sources, world.main(), &warnings, &config);
        (linted.lints, linted.warnings)
    } else {
        (vec![], warnings.to_vec())
    };

    if !errors.is_empty()
        || lints.iter().any(|lint| lint.diagnostic.severity == Severity::Error)
    {
        set_failed();
    }

    print_diagnostics(
        &world,
        &errors,
        &warnings,
        command.process.diagnostic_format,
        command.process.logs,
    )
    .and_then(|()| print_lints(&world, &lints, command.process.diagnostic_format))
    .map_err(|err| eco_format!("failed to print diagnostics ({err})").into())
}

/// Reads the lint configuration from a `typst.toml`, if there is one.
fn read_config(path: &Path) -> StrResult<Config> {
    match std::fs::read_to_string(path) {
        Ok(text) => Config::from_manifest(&text)
            .map_err(|err| eco_format!("{err} (in {})", path.display())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(err) => Err(eco_format!("failed to read {} ({err})", path.display())),
    }
}

/// Prints lints with their rule ids, as in `warning[if-set]: ..`.
fn print_lints(
    world: &SystemWorld,
    lints: &[Lint],
    format: DiagnosticFormat,
) -> Result<(), codespan_reporting::files::Error> {
    typst_kit::diagnostics::emit_with_codes(
        &mut terminal::out(),
        world,
        lints.iter().map(|lint| (&lint.diagnostic, Some(lint.rule.id))),
        match format {
            DiagnosticFormat::Human => typst_kit::diagnostics::DiagnosticFormat::Human,
            DiagnosticFormat::Short => typst_kit::diagnostics::DiagnosticFormat::Short,
        },
    )
}

/// Prints every lint rule with its default level and summary.
fn list_lints() {
    let width = RULES.iter().map(|rule| rule.id.len()).max().unwrap_or_default();
    for rule in RULES {
        println!("{:width$}  {:5}  {}", rule.id, rule.level.name(), rule.summary());
    }
}
