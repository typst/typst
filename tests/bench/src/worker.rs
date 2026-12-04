//! One measured run: the child side that compiles in-process, and the parent
//! side that starts children and turns them into [`Sample`]s.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use typst::diag::{Severity, SourceDiagnostic, SourceResult, Warned};
use typst::engine::Engine;
use typst::foundations::{Content, Output, StyleChain, Target};
use typst::introspection::Introspector;
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

use crate::cases::{self, Case, CaseKind, DocsFormat, Scenario};
use crate::measure;
use crate::report::{Sample, Stat};
use crate::world::{BenchWorld, MAIN};

/// How many times the `edit` scenario recompiles after the cold compile.
const EDITS: usize = 5;

thread_local! {
    /// Layout iterations of the compile running on this thread.
    static ITERATIONS: Cell<u32> = const { Cell::new(0) };
}

/// A paged document that counts how often it is created.
///
/// `typst::compile` creates the output once per layout iteration. Wrapping the
/// output type counts iterations without touching the compiler.
struct Counted(PagedDocument);

impl Output for Counted {
    fn target() -> Target {
        Target::Paged
    }

    fn create(
        engine: &mut Engine,
        content: &Content,
        styles: StyleChain,
    ) -> SourceResult<Self> {
        ITERATIONS.with(|count| count.set(count.get() + 1));
        PagedDocument::create(engine, content, styles).map(Self)
    }

    fn introspector(&self) -> &dyn Introspector {
        Output::introspector(&self.0)
    }
}

/// The result of one in-process run.
pub struct Run {
    pub sample: Sample,
    /// Messages of the warnings of the cold compile.
    pub warnings: Vec<String>,
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn render(diagnostics: &[SourceDiagnostic]) -> String {
    let mut text = String::new();
    for diag in diagnostics.iter().take(8) {
        let kind = match diag.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        text.push_str(&format!("{kind}: {}\n", diag.message));
    }
    text
}

/// Compiles and exports once, timing both steps.
fn compile_and_export(
    world: &BenchWorld,
) -> Result<(Counted, Vec<SourceDiagnostic>, f64, f64), String> {
    ITERATIONS.with(|count| count.set(0));
    let start = Instant::now();
    let Warned { output, warnings } = typst::compile::<Counted>(world);
    let compile = millis(start.elapsed());
    let document =
        output.map_err(|errors| format!("compile failed:\n{}", render(&errors)))?;

    let start = Instant::now();
    let Warned { output, .. } = typst_pdf::pdf(&document.0, &PdfOptions::default());
    let pdf = output.map_err(|errors| format!("export failed:\n{}", render(&errors)))?;
    std::hint::black_box(&pdf);
    let export = millis(start.elapsed());
    Ok((document, warnings.to_vec(), compile, export))
}

/// Runs a scenario in this process. This is what a worker child does.
pub fn run(dir: &Path, scenario: Scenario) -> Result<Run, String> {
    let mut world = BenchWorld::new(dir)?;
    measure::reset_peak();

    let (document, warnings, compile, export) = compile_and_export(&world)?;
    let iterations = ITERATIONS.with(Cell::get);
    let heap_retained = measure::heap_current();
    let pages = document.0.pages().len();
    drop(document);

    let mut sample = Sample {
        wall_ms: compile + export,
        compile_ms: Some(compile),
        export_ms: Some(export),
        iterations: Some(iterations),
        warnings: Some(warnings.len() as u32),
        heap_retained: Some(heap_retained),
        pages: Some(pages as u32),
        ..Sample::default()
    };

    if scenario == Scenario::Edit {
        let base = world.main_text().to_string();
        let mut times = Vec::with_capacity(EDITS);
        comemo::evict(10);
        for index in 0..EDITS {
            let text = cases::apply_edit(&base, index)
                .ok_or_else(|| format!("`{MAIN}` has no edit marker"))?;
            world.edit_main(&text);
            let (_, _, compile, export) = compile_and_export(&world)?;
            times.push(compile + export);
            comemo::evict(10);
        }
        sample.edit_ms = Stat::of(&times).map(|stat| stat.median);
    }

    sample.heap_peak = Some(measure::heap_peak());
    let warnings = warnings.iter().map(|w| w.message.to_string()).collect();
    Ok(Run { sample, warnings })
}

/// Where measured runs happen.
pub enum Backend {
    /// A fresh `typst-bench worker` process per sample.
    InProcess,
    /// An external `typst` binary, e.g. one built from an old release.
    Cli(PathBuf),
}

/// Takes one sample of a case in a fresh child process.
pub fn sample(
    backend: &Backend,
    case: &Case,
    scenario: Scenario,
    dir: &Path,
) -> Result<Sample, String> {
    match (&case.kind, backend) {
        (CaseKind::Generated { .. }, Backend::InProcess) => in_process(dir, scenario),
        (CaseKind::Generated { .. }, Backend::Cli(binary)) => cli(binary, dir),
        (CaseKind::Docs(format), Backend::InProcess) => docs(*format),
        (CaseKind::Docs(_), Backend::Cli(_)) => {
            Err("the docs cases need the in-process backend".into())
        }
    }
}

fn in_process(dir: &Path, scenario: Scenario) -> Result<Sample, String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    let mut command = Command::new(exe);
    command
        .arg("worker")
        .arg("--dir")
        .arg(dir)
        .arg("--scenario")
        .arg(scenario.name());
    let run = measure::run_child(command).map_err(|err| err.to_string())?;
    if !run.status.success() {
        return Err(format!("worker {}:\n{}", run.status, run.stderr.trim_end()));
    }
    let line = String::from_utf8_lossy(&run.stdout);
    let mut sample: Sample = serde_json::from_str(line.trim())
        .map_err(|err| format!("worker returned invalid output ({err}): {line}"))?;
    sample.rss_peak = run.rss_peak;
    Ok(sample)
}

fn cli(binary: &Path, dir: &Path) -> Result<Sample, String> {
    let out = tempfile::tempdir().map_err(|err| err.to_string())?;
    let mut command = Command::new(binary);
    command
        .arg("compile")
        .arg("--root")
        .arg(dir)
        .arg("--ignore-system-fonts")
        .arg(dir.join(MAIN))
        .arg(out.path().join("out.pdf"));
    process_sample(command)
}

fn docs(format: DocsFormat) -> Result<Sample, String> {
    let workspace = cases::workspace_root();
    let binary = docs_binary()?;
    let (name, output) = match format {
        DocsFormat::Pdf => ("pdf", "docs.pdf"),
        DocsFormat::Website => ("website", "site"),
    };
    let out = tempfile::tempdir().map_err(|err| err.to_string())?;
    let mut command = Command::new(binary);
    command
        .args(["compile", "--release", "--format", name, "--workspace"])
        .arg(&workspace)
        .arg(workspace.join("docs/main.typ"))
        .arg(out.path().join(output));
    process_sample(command)
}

fn process_sample(command: Command) -> Result<Sample, String> {
    let run = measure::run_child(command).map_err(|err| err.to_string())?;
    if !run.status.success() {
        return Err(format!("{}:\n{}", run.status, run.stderr.trim_end()));
    }
    Ok(Sample {
        wall_ms: millis(run.wall),
        rss_peak: run.rss_peak,
        ..Sample::default()
    })
}

/// The `typst-docs` binary next to this executable.
fn docs_binary() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    let dir = exe.parent().ok_or("executable has no directory")?;
    Ok(dir.join(format!("typst-docs{}", std::env::consts::EXE_SUFFIX)))
}

/// Builds `typst-docs` into the target directory of this executable.
pub fn build_docs() -> Result<(), String> {
    let binary = docs_binary()?;
    let target = binary
        .parent()
        .filter(|dir| dir.file_name().is_some_and(|name| name == "release"))
        .and_then(Path::parent)
        .ok_or("the docs cases need a release build, run via `cargo benchit`")?;
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "--release", "--quiet", "-p", "typst-docs", "--target-dir"])
        .arg(target)
        .current_dir(cases::workspace_root())
        .status()
        .map_err(|err| err.to_string())?;
    if status.success() { Ok(()) } else { Err("building typst-docs failed".into()) }
}
