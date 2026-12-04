//! End-to-end test of the command line: a run measures fresh child processes,
//! writes results, and `compare` reads them back.

use std::process::Command;

fn bench() -> Command {
    Command::new(env!("CARGO_BIN_EXE_typst-bench"))
}

#[test]
fn run_writes_results_that_compare_reads() {
    let dir = tempfile::tempdir().unwrap();
    let json = dir.path().join("results.json");
    let markdown = dir.path().join("report.md");

    let output = bench()
        .args(["run", "prose", "--runs", "2", "--size", "0.004", "--json"])
        .arg(&json)
        .arg("--markdown")
        .arg(&markdown)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("prose") && stdout.contains("edit"), "{stdout}");

    let results: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    assert_eq!(results["schema"], 1);
    let entries = results["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2, "cold and edit");
    for entry in entries {
        assert_eq!(entry["samples"].as_array().unwrap().len(), 2);
        for key in ["heap_peak", "heap_retained", "iterations", "pages"] {
            assert!(entry["summary"][key]["median"].as_f64().unwrap() > 0.0, "{key}");
        }
        #[cfg(unix)]
        assert!(entry["summary"]["rss_peak"]["median"].as_f64().unwrap() > 0.0);
    }
    assert!(std::fs::read_to_string(&markdown).unwrap().contains("| prose |"));

    let output = bench().arg("compare").arg(&json).arg(&json).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("prose") && stdout.contains("heap peak"), "{stdout}");
}

#[test]
fn unknown_cases_are_rejected() {
    let output = bench().args(["run", "nope"]).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown case"));
}
