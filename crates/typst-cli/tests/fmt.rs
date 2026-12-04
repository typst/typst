//! Tests for `typst fmt`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const UNFORMATTED: &str = "#let f(x)=match x{0=>\"zero\",_=>\"many\"}\n";
const FORMATTED: &str = "#let f(x) = match x { 0 => \"zero\", _ => \"many\" }\n";

#[test]
fn test_fmt_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let file = write(dir.path(), "main.typ", UNFORMATTED);
    let nested = write(dir.path(), "chapters/one.typ", UNFORMATTED);
    let hidden = write(dir.path(), ".hidden/two.typ", UNFORMATTED);
    let other = write(dir.path(), "notes.txt", UNFORMATTED);

    let output = typst().arg("fmt").arg(dir.path()).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(read(&file), FORMATTED);
    assert_eq!(read(&nested), FORMATTED);
    assert_eq!(read(&hidden), UNFORMATTED);
    assert_eq!(read(&other), UNFORMATTED);
}

#[test]
fn test_fmt_check() {
    let dir = tempfile::tempdir().unwrap();
    let bad = write(dir.path(), "bad.typ", UNFORMATTED);
    let good = write(dir.path(), "good.typ", FORMATTED);

    let output = typst()
        .arg("fmt")
        .arg("--check")
        .arg(&bad)
        .arg(&good)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("bad.typ is not formatted"), "{stdout}");
    assert!(!stdout.contains("good.typ"), "{stdout}");
    assert!(stderr(&output).contains("1 of 2 files are not formatted"));
    assert_eq!(read(&bad), UNFORMATTED);

    let output = typst().arg("fmt").arg("--check").arg(&good).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn test_fmt_diff() {
    let dir = tempfile::tempdir().unwrap();
    let file = write(dir.path(), "main.typ", UNFORMATTED);
    let output = typst().arg("fmt").arg("--diff").arg(&file).output().unwrap();
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&format!("-{UNFORMATTED}")), "{stdout}");
    assert!(stdout.contains(&format!("+{FORMATTED}")), "{stdout}");
    assert_eq!(read(&file), UNFORMATTED);
}

#[test]
fn test_fmt_stdin() {
    let output = fmt_stdin(UNFORMATTED);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout), FORMATTED);
}

#[test]
fn test_fmt_syntax_error() {
    let dir = tempfile::tempdir().unwrap();
    let text = "#let x = (1,\n";
    let file = write(dir.path(), "main.typ", text);
    let output = typst().arg("fmt").arg(&file).output().unwrap();
    assert!(!output.status.success());
    let stderr = stderr(&output);
    assert!(stderr.contains("main.typ:1:"), "{stderr}");
    assert!(stderr.contains("so it was not formatted"), "{stderr}");
    assert_eq!(read(&file), text);
}

#[test]
fn test_fmt_config() {
    let input = "#let x = (aaaa, bbbb, cccc)\n";
    let broken = "#let x = (\n    aaaa,\n    bbbb,\n    cccc,\n)\n";

    // The closest `typstyle.toml` or `typst.toml` sets the style.
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "typst.toml",
        "[tool.typstyle]\nline-width = 20\nindent-width = 4\n",
    );
    let file = write(dir.path(), "src/main.typ", input);
    let output = typst().arg("fmt").arg(&file).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(read(&file), broken);

    write(dir.path(), "src/typstyle.toml", "line-width = 80\n");
    let file = write(dir.path(), "src/main.typ", input);
    let output = typst().arg("fmt").arg(&file).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(read(&file), input);

    // Options on the command line take precedence.
    let output = typst()
        .args(["fmt", "--line-width", "20", "--indent-width", "4"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(read(&file), broken);

    // Unknown keys are an error rather than silently ignored.
    write(dir.path(), "src/typstyle.toml", "line-length = 80\n");
    let output = typst().arg("fmt").arg(&file).output().unwrap();
    assert!(!output.status.success());
    assert!(stderr(&output).contains("typstyle.toml"));
}

#[test]
fn test_fmt_missing_path() {
    let dir = tempfile::tempdir().unwrap();
    let output = typst().arg("fmt").arg(dir.path().join("nope.typ")).output().unwrap();
    assert!(!output.status.success());
    assert!(stderr(&output).contains("does not exist"));
}

fn typst() -> Command {
    Command::new(env!("CARGO_BIN_EXE_typst"))
}

fn fmt_stdin(input: &str) -> Output {
    let mut child = typst()
        .arg("fmt")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn write(dir: &Path, path: &str, text: &str) -> std::path::PathBuf {
    let path = dir.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    path
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
