//! The `typst doc` command: documentation for a module from its doc comments.

use std::path::PathBuf;
use std::sync::LazyLock;

use ecow::eco_format;
use typst::diag::{FileResult, HintedStrResult, SourceDiagnostic, Warned, bail};
use typst::foundations::{Bytes, Datetime, Duration, IntoValue, Module, Scope};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::{Feature, Library, World};
use typst_doc::model::ModuleDocs;
use typst_html::{HtmlDocument, HtmlOptions};
use typst_kit::diagnostics::DiagnosticWorld;
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;
use typst_utils::LazyHash;

use crate::args::{DocCommand, DocFormat, Input, Output};
use crate::compile::print_diagnostics;
use crate::world::SystemWorld;
use crate::{print_hint, set_failed};

/// Executes `typst doc`.
pub fn doc(command: &'static DocCommand) -> HintedStrResult<()> {
    let format = command.format.unwrap_or_else(|| match &command.output {
        Some(Output::Path(path))
            if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("pdf")) =>
        {
            DocFormat::Pdf
        }
        _ => DocFormat::Html,
    });

    let mut world =
        SystemWorld::new(Some(&command.input), &command.world, &command.process)?;
    world.reset();
    world.source(world.main()).map_err(|err| err.to_string())?;

    let Warned { output, warnings } = typst_doc::eval_main(&world);
    let module = match output {
        Ok(module) => module,
        Err(errors) => return report(&world, command, &errors, &warnings),
    };
    report(&world, command, &[], &warnings)?;

    let docs = typst_doc::model::describe_module(&world, &module);
    let (total, failed) = check_examples(&world, command, &module, &docs)?;
    if failed > 0 {
        bail!("{failed} of {total} examples failed");
    }

    if command.test {
        if total == 0 {
            print_hint("there are no `example` blocks in the doc comments")
                .map_err(|err| eco_format!("failed to print hint ({err})"))?;
        }
        return Ok(());
    }

    let output = match &command.output {
        Some(output) => output.clone(),
        None => match &command.input {
            Input::Path(path) => Output::Path(default_output(path, format)),
            Input::Stdin => Output::Stdout,
        },
    };

    let mut definitions = Scope::new();
    definitions.define("model", docs.into_value());
    definitions.define("module", module);
    let doc_world = DocWorld::new(&world, definitions, typst_doc::TEMPLATE);

    let (result, warnings) = match format {
        DocFormat::Html => {
            let Warned { output, warnings } = typst::compile::<HtmlDocument>(&doc_world);
            let html = output.and_then(|document| {
                typst_html::html(&document, &HtmlOptions::default())
            });
            (html.map(String::into_bytes), warnings)
        }
        DocFormat::Pdf => {
            let Warned { output, mut warnings } =
                typst::compile::<PagedDocument>(&doc_world);
            let pdf = output.and_then(|document| {
                let pdf = typst_pdf::pdf(&document, &PdfOptions::default());
                warnings.extend(pdf.warnings);
                pdf.output
            });
            (pdf, warnings)
        }
    };
    // `typst doc` turns HTML export on by itself, so its warning about the
    // feature flag is not actionable.
    let warnings: Vec<_> = warnings
        .into_iter()
        .filter(|warning| !warning.message.starts_with("html export is under active"))
        .collect();
    let errors = result.as_ref().err().cloned().unwrap_or_default();
    report(&doc_world, command, &errors, &warnings)?;

    let Ok(bytes) = result else { return Ok(()) };
    output
        .write(&bytes)
        .map_err(|err| eco_format!("failed to write documentation ({err})"))?;
    Ok(())
}

/// Compiles every `example` block and reports the failing ones. Returns the
/// number of examples and of failures.
fn check_examples(
    world: &SystemWorld,
    command: &DocCommand,
    module: &Module,
    docs: &ModuleDocs,
) -> HintedStrResult<(usize, usize)> {
    let mut total = 0;
    let mut failed = 0;
    for example in docs.examples() {
        total += 1;
        let Warned { output, mut warnings } =
            typst_doc::eval_example(world, module, example);
        let result = output.and_then(|content| {
            let mut definitions = Scope::new();
            definitions.define("example", content);
            let example_world = DocWorld::new(world, definitions, "#docgen.example");
            let compiled = typst::compile::<PagedDocument>(&example_world);
            warnings.extend(compiled.warnings);
            compiled.output.map(drop)
        });
        let errors = result.err().unwrap_or_default();
        if !errors.is_empty() {
            failed += 1;
        }
        report(world, command, &errors, &warnings)?;
    }
    Ok((total, failed))
}

/// Prints diagnostics and marks the run as failed if there are errors.
fn report(
    world: &dyn DiagnosticWorld,
    command: &DocCommand,
    errors: &[SourceDiagnostic],
    warnings: &[SourceDiagnostic],
) -> HintedStrResult<()> {
    if !errors.is_empty() {
        set_failed();
    }
    print_diagnostics(
        world,
        errors,
        warnings,
        command.process.diagnostic_format,
        command.process.logs,
    )
    .map_err(|err| eco_format!("failed to print diagnostics ({err})").into())
}

/// The input's path with the format's extension.
fn default_output(input: &std::path::Path, format: DocFormat) -> PathBuf {
    input.with_extension(match format {
        DocFormat::Html => "html",
        DocFormat::Pdf => "pdf",
    })
}

/// The id of the generated main file.
static MAIN_ID: LazyLock<FileId> = LazyLock::new(|| {
    FileId::unique(RootedPath::new(
        VirtualRoot::Project,
        VirtualPath::new("<typst-doc>").unwrap(),
    ))
});

/// A world whose main file is generated and whose library has a `docgen`
/// module with extra definitions. Everything else comes from the system world.
struct DocWorld<'a> {
    world: &'a SystemWorld,
    library: LazyHash<Library>,
    main: Source,
}

impl<'a> DocWorld<'a> {
    fn new(world: &'a SystemWorld, definitions: Scope, main: &str) -> Self {
        let mut library = (**world.library()).clone();
        // The documentation is an HTML page, so HTML export is always on.
        library.features = Feature::all()
            .filter(|&feature| {
                feature == Feature::Html || library.features.is_enabled(feature)
            })
            .collect();
        library
            .global
            .scope_mut()
            .define("docgen", Module::new("docgen", definitions));
        Self {
            world,
            library: LazyHash::new(library),
            main: Source::new(*MAIN_ID, main),
        }
    }
}

impl DiagnosticWorld for DocWorld<'_> {
    fn name(&self, id: FileId) -> String {
        if id == *MAIN_ID { "<typst doc>".into() } else { self.world.name(id) }
    }
}

impl World for DocWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.world.book()
    }

    fn main(&self) -> FileId {
        *MAIN_ID
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == *MAIN_ID { Ok(self.main.clone()) } else { self.world.source(id) }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.world.file(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.world.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        self.world.today(offset)
    }
}
