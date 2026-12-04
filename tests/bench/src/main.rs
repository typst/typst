//! A reproducible benchmark for the Typst compiler: wall time, peak heap, peak
//! RSS and layout iterations over a deterministic corpus.
//!
//! Run it with `cargo benchit`. See `tests/bench/README.md`.

mod cases;
mod measure;
mod report;
mod rev;
mod worker;
mod world;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, thread};

use clap::{Args, Parser, Subcommand};

use crate::cases::{Case, CaseKind, Scenario, Size};
use crate::report::{Entry, Host, Results, SCHEMA};
use crate::worker::Backend;

#[global_allocator]
static ALLOCATOR: measure::CountingAlloc = measure::CountingAlloc;

/// Benchmarks the Typst compiler.
#[derive(Debug, Parser)]
#[command(name = "typst-bench", bin_name = "cargo benchit")]
struct Cli {
    #[command(subcommand)]
    command: Command_,
}

#[derive(Debug, Subcommand)]
enum Command_ {
    /// Measures cases and prints a table.
    Run(RunArgs),
    /// Compares two result files.
    Compare(CompareArgs),
    /// Writes the input of a case to a directory.
    Gen(GenArgs),
    /// Lists the cases.
    List,
    /// Takes one in-process sample. Used by `run`, not meant to be called.
    #[command(hide = true)]
    Worker(WorkerArgs),
}

#[derive(Debug, Args)]
struct RunArgs {
    /// The cases to run. Without any, all generated cases run; the docs cases
    /// only run when named.
    cases: Vec<String>,
    /// Only run this scenario: `cold` or `edit`.
    #[arg(long)]
    scenario: Option<Scenario>,
    /// How many fresh processes to measure per case and scenario.
    #[arg(long, default_value_t = 5)]
    runs: usize,
    /// `small`, `full` or a factor of the full size.
    #[arg(long, default_value = "small")]
    size: Size,
    /// Where to write the results. Defaults to `target/bench/results`.
    #[arg(long)]
    json: Option<PathBuf>,
    /// Where to write a markdown report.
    #[arg(long)]
    markdown: Option<PathBuf>,
    /// After the run, measure this git revision too and compare. The revision
    /// must contain this benchmark.
    #[arg(long, value_name = "REV", conflicts_with_all = ["typst", "typst_rev"])]
    compare: Option<String>,
    /// Measure this `typst` binary instead of compiling in-process.
    #[arg(long, value_name = "BIN", conflicts_with = "typst_rev")]
    typst: Option<PathBuf>,
    /// Build `typst-cli` at this git revision and measure it instead of
    /// compiling in-process.
    #[arg(long, value_name = "REV")]
    typst_rev: Option<String>,
}

#[derive(Debug, Args)]
struct CompareArgs {
    old: PathBuf,
    new: PathBuf,
    /// Where to write a markdown report.
    #[arg(long)]
    markdown: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct GenArgs {
    case: String,
    #[arg(long, default_value = "small")]
    size: Size,
    /// Where to write the files. Defaults to the corpus directory.
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct WorkerArgs {
    #[arg(long)]
    dir: PathBuf,
    #[arg(long)]
    scenario: Scenario,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command_::Run(args) => run(&args),
        Command_::Compare(args) => compare(&args),
        Command_::Gen(args) => gen_case(&args),
        Command_::List => Ok(list()),
        Command_::Worker(args) => work(&args),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

type Outcome = Result<ExitCode, String>;

fn work(args: &WorkerArgs) -> Outcome {
    let run = worker::run(&args.dir, args.scenario)?;
    for warning in &run.warnings {
        eprintln!("warning: {warning}");
    }
    let json = serde_json::to_string(&run.sample).map_err(|err| err.to_string())?;
    println!("{json}");
    Ok(ExitCode::SUCCESS)
}

fn list() -> ExitCode {
    for case in cases::CASES {
        let scenarios: Vec<_> = case.scenarios.iter().map(|s| s.name()).collect();
        let kind = match case.kind {
            CaseKind::Generated { .. } => "generated",
            CaseKind::Docs(_) => "typst-docs",
        };
        println!(
            "{:<18} {:<6} {:<11} {}",
            case.name,
            case.issue.unwrap_or("-"),
            kind,
            scenarios.join(", ")
        );
    }
    ExitCode::SUCCESS
}

fn gen_case(args: &GenArgs) -> Outcome {
    let case = find_case(&args.case)?;
    if !matches!(case.kind, CaseKind::Generated { .. }) {
        return Err(format!("`{}` has no generated input", case.name));
    }
    let dir = args.out.clone().unwrap_or_else(|| cases::corpus_dir(case, args.size));
    cases::ensure(case, args.size, &dir).map_err(|err| err.to_string())?;
    println!("{}", dir.display());
    Ok(ExitCode::SUCCESS)
}

fn find_case(name: &str) -> Result<&'static Case, String> {
    cases::find(name).ok_or_else(|| {
        let known: Vec<_> = cases::CASES.iter().map(|case| case.name).collect();
        format!("unknown case `{name}`, known cases: {}", known.join(", "))
    })
}

fn run(args: &RunArgs) -> Outcome {
    let selected: Vec<&Case> = if args.cases.is_empty() {
        // The docs take minutes and gigabytes per run, so they only run when
        // named explicitly.
        cases::CASES
            .iter()
            .filter(|case| matches!(case.kind, CaseKind::Generated { .. }))
            .collect()
    } else {
        args.cases
            .iter()
            .map(|name| find_case(name))
            .collect::<Result<_, _>>()?
    };

    let (backend, backend_name) = match (&args.typst, &args.typst_rev) {
        (Some(binary), _) => {
            let binary =
                binary.canonicalize().map_err(|err| format!("{binary:?}: {err}"))?;
            let name = describe_cli(&binary, &binary.to_string_lossy());
            (Backend::Cli(binary), name)
        }
        (None, Some(rev)) => {
            let (binary, sha) = rev::build_cli(rev)?;
            let name = describe_cli(&binary, &format!("{rev}@{}", &sha[..10]));
            (Backend::Cli(binary), name)
        }
        (None, None) => (Backend::InProcess, "in-process".to_string()),
    };

    let mut plan = Vec::new();
    for case in selected {
        for &scenario in case.scenarios {
            if args.scenario.is_some_and(|only| only != scenario) {
                continue;
            }
            match unsupported(&backend, case, scenario) {
                Some(reason) if !args.cases.is_empty() || args.scenario.is_some() => {
                    eprintln!("skipping {} {}: {reason}", case.name, scenario.name());
                }
                Some(_) => {}
                None => plan.push((case, scenario)),
            }
        }
    }
    if plan.is_empty() {
        return Err("nothing to run".into());
    }
    if matches!(backend, Backend::InProcess)
        && plan.iter().any(|(case, _)| matches!(case.kind, CaseKind::Docs(_)))
    {
        worker::build_docs()?;
    }

    let mut entries = Vec::new();
    let mut failures = 0;
    for (i, (case, scenario)) in plan.iter().enumerate() {
        let label =
            format!("[{}/{}] {} {}", i + 1, plan.len(), case.name, scenario.name());
        match measure_case(&backend, case, *scenario, args, &label) {
            Ok(entry) => entries.push(entry),
            Err(message) => {
                eprintln!("{label}: FAILED\n{message}");
                failures += 1;
            }
        }
    }

    let (commit, dirty) = rev::head();
    let results = Results {
        schema: SCHEMA,
        commit,
        dirty,
        date: now(),
        host: Host {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            cpus: thread::available_parallelism().map_or(1, |n| n.get()),
        },
        size: args.size.tag(),
        runs: args.runs,
        backend: backend_name,
        entries,
    };

    println!("\n{}", report::render_run(&results));
    let json_path = args
        .json
        .clone()
        .unwrap_or_else(|| default_json_path(&results, &backend));
    write_json(&json_path, &results)?;
    println!("results: {}", json_path.display());

    let mut markdown = report::render_run_markdown(&results);
    if let Some(rev) = &args.compare {
        let other = compare_with_rev(rev, args, &results)?;
        println!("\n{}", report::render_compare(&other, &results));
        markdown = format!(
            "{}\n<details><summary>This run</summary>\n\n{markdown}\n</details>\n",
            report::render_compare_markdown(&other, &results),
        );
    }
    if let Some(path) = &args.markdown {
        write_file(path, &markdown)?;
    }

    Ok(if failures > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

/// Why a case and scenario cannot run on a backend, if so.
fn unsupported(
    backend: &Backend,
    case: &Case,
    scenario: Scenario,
) -> Option<&'static str> {
    match (backend, &case.kind, scenario) {
        (Backend::Cli(_), CaseKind::Docs(_), _) => {
            Some("the docs need the in-process backend")
        }
        (Backend::Cli(_), _, Scenario::Edit) => {
            Some("a CLI process cannot be edited incrementally")
        }
        _ => None,
    }
}

fn measure_case(
    backend: &Backend,
    case: &Case,
    scenario: Scenario,
    args: &RunArgs,
    label: &str,
) -> Result<Entry, String> {
    let dir = match case.kind {
        CaseKind::Generated { .. } => {
            let dir = cases::corpus_dir(case, args.size);
            eprintln!("{label}: preparing {}", dir.display());
            cases::ensure(case, args.size, &dir).map_err(|err| err.to_string())?;
            dir
        }
        CaseKind::Docs(_) => PathBuf::new(),
    };
    let mut samples = Vec::new();
    for run in 1..=args.runs {
        eprintln!("{label}: run {run}/{}", args.runs);
        samples.push(worker::sample(backend, case, scenario, &dir)?);
    }
    Ok(Entry::new(case.name, scenario.name(), samples))
}

fn compare_with_rev(
    rev: &str,
    args: &RunArgs,
    current: &Results,
) -> Result<Results, String> {
    let sha = rev::resolve(rev)?;
    let json = rev::results_dir().join(format!("{}-{}.json", &sha[..10], current.size));
    let mut forwarded: Vec<OsString> = vec!["run".into()];
    forwarded.extend(args.cases.iter().map(OsString::from));
    if let Some(scenario) = args.scenario {
        forwarded.extend(["--scenario".into(), scenario.name().into()]);
    }
    forwarded.extend([
        "--runs".into(),
        args.runs.to_string().into(),
        "--size".into(),
        args.size.tag().trim_start_matches('x').into(),
        "--json".into(),
        json.clone().into_os_string(),
    ]);
    fs::create_dir_all(rev::results_dir()).map_err(|err| err.to_string())?;
    rev::run_at(rev, &forwarded)?;
    load(&json)
}

fn compare(args: &CompareArgs) -> Outcome {
    let (old, new) = (load(&args.old)?, load(&args.new)?);
    println!("{}", report::render_compare(&old, &new));
    if let Some(path) = &args.markdown {
        write_file(path, &report::render_compare_markdown(&old, &new))?;
    }
    Ok(ExitCode::SUCCESS)
}

fn load(path: &Path) -> Result<Results, String> {
    let text =
        fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let results: Results = serde_json::from_str(&text)
        .map_err(|err| format!("{}: not a results file: {err}", path.display()))?;
    if results.schema != SCHEMA {
        return Err(format!(
            "{}: schema {} is not supported, expected {SCHEMA}",
            path.display(),
            results.schema
        ));
    }
    Ok(results)
}

fn default_json_path(results: &Results, backend: &Backend) -> PathBuf {
    let short = results.commit.get(..10).unwrap_or(&results.commit);
    let dirty = if results.dirty { "-dirty" } else { "" };
    let cli = if matches!(backend, Backend::Cli(_)) { "-cli" } else { "" };
    rev::results_dir().join(format!("{short}{dirty}-{}{cli}.json", results.size))
}

fn write_json(path: &Path, results: &Results) -> Result<(), String> {
    let text = serde_json::to_string_pretty(results).map_err(|err| err.to_string())?;
    write_file(path, &text)
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    fs::write(path, text).map_err(|err| format!("{}: {err}", path.display()))
}

/// The version line of a `typst` binary, for the results file.
fn describe_cli(binary: &Path, label: &str) -> String {
    let version = Command::new(binary)
        .arg("--version")
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default();
    format!("cli {label} ({version})")
}

/// The current UTC time as an ISO 8601 string.
fn now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (days, rest) = ((seconds / 86_400) as i64, seconds % 86_400);
    // Civil date from days since the epoch (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests;
