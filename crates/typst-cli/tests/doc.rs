use std::path::Path;
use std::process::{Command, Output};

const LIB: &str = r##"/// Signal helpers.

/// The accent color.
#let accent = rgb("#239dad")

/// Computes the cardinal sine.
///
/// ```example
/// #sinc(0)
/// ```
/// -> float
#let sinc(
  /// The argument. -> int | float
  x,
  /// A factor.
  scale is int | float: 1,
) = if x == 0 { 1.0 * scale } else { calc.sin(x) / x * scale }

// Not documented.
#let _private(x) = x
"##;

fn typst_doc(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typst"))
        .arg("doc")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[track_caller]
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn test_doc_html() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lib.typ"), LIB).unwrap();
    let output = typst_doc(dir.path(), &["lib.typ"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");

    let html = std::fs::read_to_string(dir.path().join("lib.html")).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("Signal helpers."));
    assert!(html.contains("The accent color."));
    // Parameter types appear as pills.
    assert!(
        html.contains(r#"<span class="type" style="background:#e7d9ff">float</span>"#)
    );
    assert!(html.contains("A factor."));
    assert!(!html.contains("_private"));
    // The example's output is rendered.
    assert!(html.contains("<svg"));
}

#[test]
fn test_doc_pdf() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lib.typ"), LIB).unwrap();
    let output = typst_doc(dir.path(), &["lib.typ", "docs.pdf"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let pdf = std::fs::read(dir.path().join("docs.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
}

#[test]
fn test_doc_test_reports_failing_example() {
    let dir = tempfile::tempdir().unwrap();
    let lib = "/// Doubles.\n///\n/// ```example\n/// #double(none)\n/// ```\n#let double(x) = x * 2\n";
    std::fs::write(dir.path().join("lib.typ"), lib).unwrap();
    let output = typst_doc(dir.path(), &["--test", "lib.typ"]);
    assert!(!output.status.success());
    let stderr = stderr(&output);
    // The error and its call site point into the library, including the line
    // of the doc comment that holds the failing example.
    assert!(stderr.contains("cannot multiply none with integer"), "{stderr}");
    assert!(stderr.contains("lib.typ:4:5"), "{stderr}");
    assert!(stderr.contains("1 of 1 examples failed"), "{stderr}");
    assert!(!dir.path().join("lib.html").exists());
}

#[test]
fn test_doc_test_passes() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lib.typ"), LIB).unwrap();
    let output = typst_doc(dir.path(), &["--test", "lib.typ"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!dir.path().join("lib.html").exists());
}
