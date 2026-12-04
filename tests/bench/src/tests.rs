//! Tests of the corpus: every case compiles, and the glossary cases show the
//! layout behavior they exist for.

use std::path::{Path, PathBuf};

use crate::cases::{CASES, Case, CaseKind, Scenario, Size};
use crate::worker::{self, Run};

/// Small enough to compile within a second or two of an unoptimized build.
const TINY: Size = Size::Factor(0.004);

fn generated() -> impl Iterator<Item = &'static Case> {
    CASES
        .iter()
        .filter(|case| matches!(case.kind, CaseKind::Generated { .. }))
}

fn generate(case: &Case, dir: &Path) {
    let CaseKind::Generated { generate } = case.kind else { unreachable!() };
    generate(dir, TINY).unwrap();
}

fn compile(name: &str, scenario: Scenario) -> Run {
    let case = crate::cases::find(name).unwrap();
    let dir = tempfile::tempdir().unwrap();
    generate(case, dir.path());
    match worker::run(dir.path(), scenario) {
        Ok(run) => run,
        Err(message) => panic!("{name} failed: {message}"),
    }
}

fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = PathBuf::from(path.file_name().unwrap());
            (name, std::fs::read(path).unwrap())
        })
        .collect();
    files.sort();
    files
}

#[test]
fn every_generated_case_compiles_and_reports_its_metrics() {
    for case in generated() {
        let run = compile(case.name, Scenario::Cold);
        let sample = &run.sample;
        assert!(sample.iterations.is_some_and(|n| n >= 1), "{}: iterations", case.name);
        assert!(sample.pages.is_some_and(|n| n >= 1), "{}: pages", case.name);
        assert!(sample.heap_peak.is_some_and(|n| n > 0), "{}: heap peak", case.name);
        assert!(sample.heap_retained.is_some_and(|n| n > 0), "{}: retained", case.name);
        assert!(sample.wall_ms > 0.0, "{}: wall time", case.name);
    }
}

#[test]
fn generators_are_deterministic() {
    for case in generated() {
        let (first, second) =
            (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        generate(case, first.path());
        generate(case, second.path());
        assert!(files(first.path()) == files(second.path()), "{} differs", case.name);
    }
}

#[test]
fn glossary_converges_in_a_few_iterations() {
    let run = compile("glossary", Scenario::Cold);
    let iterations = run.sample.iterations.unwrap();
    assert!((2..5).contains(&iterations), "took {iterations} iterations");
    assert!(run.warnings.is_empty(), "unexpected warnings: {:?}", run.warnings);
}

#[test]
fn unstable_glossary_hits_the_limit_and_warns() {
    let run = compile("glossary-unstable", Scenario::Cold);
    assert_eq!(run.sample.iterations, Some(5));
    assert!(
        run.warnings.iter().any(|message| message.contains("converge")),
        "no convergence warning in {:?}",
        run.warnings
    );
}

#[test]
fn a_trivial_document_needs_one_iteration() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.typ"), "Hello.\n").unwrap();
    let run = worker::run(dir.path(), Scenario::Cold).unwrap();
    assert_eq!(run.sample.iterations, Some(1));
    assert_eq!(run.sample.pages, Some(1));
}

#[test]
fn a_document_depending_on_its_page_count_needs_more_iterations() {
    let dir = tempfile::tempdir().unwrap();
    let source = "#context counter(page).final().first()\n";
    std::fs::write(dir.path().join("main.typ"), source).unwrap();
    let run = worker::run(dir.path(), Scenario::Cold).unwrap();
    assert!(run.sample.iterations.unwrap() >= 2);
}

#[test]
fn a_compile_error_fails_the_run() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.typ"), "#undefined-function()\n").unwrap();
    let message = worker::run(dir.path(), Scenario::Cold).err().unwrap();
    assert!(message.contains("unknown variable"), "{message}");
}

#[test]
fn the_edit_scenario_measures_recompiles() {
    let run = compile("prose", Scenario::Edit);
    assert!(run.sample.edit_ms.is_some_and(|ms| ms > 0.0));
    let cold = compile("prose", Scenario::Cold);
    assert!(cold.sample.edit_ms.is_none());
}

#[test]
fn the_edit_scenario_needs_an_edit_marker() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.typ"), "Hello.\n").unwrap();
    let message = worker::run(dir.path(), Scenario::Edit).err().unwrap();
    assert!(message.contains("edit marker"), "{message}");
}
