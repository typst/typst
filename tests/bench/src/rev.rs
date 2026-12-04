//! Git state, and building and running other revisions in worktrees.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

use crate::cases::{bench_dir, workspace_root};

/// Runs git in the workspace and returns its trimmed stdout.
fn git(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(workspace_root())
        .output()
        .map_err(|err| format!("cannot run git: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {} failed: {}", args.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// The commit of `HEAD` and whether tracked files have uncommitted changes.
pub fn head() -> (String, bool) {
    let commit = git(&["rev-parse", "HEAD"]).unwrap_or_else(|_| "unknown".into());
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"])
        .map(|status| !status.is_empty())
        .unwrap_or(false);
    (commit, dirty)
}

/// Resolves a revision to a full commit hash.
pub fn resolve(rev: &str) -> Result<String, String> {
    git(&["rev-parse", "--verify", &format!("{rev}^{{commit}}")])
        .map_err(|err| format!("cannot resolve `{rev}`: {err}"))
}

/// Checks out `sha` into a detached worktree below `target/bench/rev`, reusing
/// it if it is already there.
fn worktree(sha: &str) -> Result<PathBuf, String> {
    let dir = bench_dir().join("rev").join(sha);
    if !dir.join(".git").exists() {
        let path = dir.to_string_lossy().into_owned();
        git(&["worktree", "add", "--detach", &path, sha])?;
    }
    Ok(dir)
}

fn cargo() -> OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// The target directory shared by all builds of other revisions, so that the
/// binaries of the current revision are left alone.
fn shared_target() -> PathBuf {
    bench_dir().join("target")
}

/// Builds `typst-cli` at `rev` and returns the path of a copy of the binary.
pub fn build_cli(rev: &str) -> Result<(PathBuf, String), String> {
    let sha = resolve(rev)?;
    let dir = worktree(&sha)?;
    eprintln!("building typst-cli at {rev} ({})", &sha[..10]);
    let status = Command::new(cargo())
        .args(["build", "--release", "--quiet", "-p", "typst-cli"])
        .current_dir(&dir)
        .env("CARGO_TARGET_DIR", shared_target())
        .status()
        .map_err(|err| err.to_string())?;
    if !status.success() {
        return Err(format!("building typst-cli at {rev} failed"));
    }
    let exe = format!("typst{}", std::env::consts::EXE_SUFFIX);
    let built = shared_target().join("release").join(&exe);
    let bins = bench_dir().join("bin");
    std::fs::create_dir_all(&bins).map_err(|err| err.to_string())?;
    let kept = bins.join(format!("typst-{}{}", &sha[..10], std::env::consts::EXE_SUFFIX));
    std::fs::copy(&built, &kept)
        .map_err(|err| format!("cannot copy {built:?}: {err}"))?;
    Ok((kept, sha))
}

/// Runs the benchmark of the commit `rev` with the given arguments and
/// returns the commit hash it measured.
///
/// `rev` must contain this crate. The benchmark is built from the worktree of
/// that commit, so the measurement uses the code of that commit.
pub fn run_at(rev: &str, args: &[OsString]) -> Result<String, String> {
    let sha = resolve(rev)?;
    let dir = worktree(&sha)?;
    if !dir.join("tests/bench/Cargo.toml").exists() {
        return Err(format!(
            "`{rev}` has no benchmark harness to build, \
             use `--typst-rev {rev}` to measure its `typst` CLI instead"
        ));
    }
    eprintln!("running the benchmark at {rev} ({})", &sha[..10]);
    let status = Command::new(cargo())
        .args(["run", "--release", "--quiet", "-p", "typst-bench", "--"])
        .args(args)
        .current_dir(&dir)
        .env("CARGO_TARGET_DIR", shared_target())
        .status()
        .map_err(|err| err.to_string())?;
    if !status.success() {
        return Err(format!("the benchmark at {rev} failed"));
    }
    Ok(sha)
}

/// The directory for result files.
pub fn results_dir() -> PathBuf {
    bench_dir().join("results")
}
