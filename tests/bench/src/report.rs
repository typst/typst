//! Results, aggregation, rendering and comparison.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// The version of the results file format.
pub const SCHEMA: u32 = 1;

/// One measured run.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Sample {
    /// Compile and export, in milliseconds. For the CLI and docs backends this
    /// is the whole process, including startup and file output.
    pub wall_ms: f64,
    /// Evaluation and layout iterations.
    pub compile_ms: Option<f64>,
    /// PDF export.
    pub export_ms: Option<f64>,
    /// The `edit` scenario: median time of one recompile with export.
    pub edit_ms: Option<f64>,
    /// Layout iterations of the cold compile.
    pub iterations: Option<u32>,
    /// Warnings emitted by the cold compile.
    pub warnings: Option<u32>,
    /// Maximum live heap bytes over the whole run, as seen by the counting
    /// allocator. Includes the world (library and fonts).
    pub heap_peak: Option<u64>,
    /// Live heap bytes after the cold compile while the document is held.
    /// Includes the world and the memoization caches.
    pub heap_retained: Option<u64>,
    /// Peak resident set size of the measured process in bytes.
    pub rss_peak: Option<u64>,
    /// Pages of the document.
    pub pages: Option<u32>,
}

/// How a metric is named, extracted, shown and compared.
pub struct Metric {
    /// The key in the results file.
    pub key: &'static str,
    /// The column heading.
    pub title: &'static str,
    pub get: fn(&Sample) -> Option<f64>,
    pub unit: Unit,
    /// Whether run-to-run noise is expected. Deltas of noisy metrics are
    /// marked when the ranges of both results overlap.
    pub noisy: bool,
    /// Whether the run table shows the min-max range next to the median.
    pub range: bool,
}

#[derive(Clone, Copy)]
pub enum Unit {
    Millis,
    Mebibytes,
    Count,
}

/// All metrics, in column order.
pub const METRICS: &[Metric] = &[
    Metric {
        key: "wall_ms",
        title: "wall",
        get: |s| Some(s.wall_ms),
        unit: Unit::Millis,
        noisy: true,
        range: true,
    },
    Metric {
        key: "compile_ms",
        title: "compile",
        get: |s| s.compile_ms,
        unit: Unit::Millis,
        noisy: true,
        range: false,
    },
    Metric {
        key: "export_ms",
        title: "export",
        get: |s| s.export_ms,
        unit: Unit::Millis,
        noisy: true,
        range: false,
    },
    Metric {
        key: "edit_ms",
        title: "edit",
        get: |s| s.edit_ms,
        unit: Unit::Millis,
        noisy: true,
        range: false,
    },
    Metric {
        key: "iterations",
        title: "iters",
        get: |s| s.iterations.map(f64::from),
        unit: Unit::Count,
        noisy: false,
        range: false,
    },
    Metric {
        key: "warnings",
        title: "warns",
        get: |s| s.warnings.map(f64::from),
        unit: Unit::Count,
        noisy: false,
        range: false,
    },
    Metric {
        key: "heap_peak",
        title: "heap peak",
        get: |s| s.heap_peak.map(bytes_to_f64),
        unit: Unit::Mebibytes,
        noisy: false,
        range: false,
    },
    Metric {
        key: "heap_retained",
        title: "heap kept",
        get: |s| s.heap_retained.map(bytes_to_f64),
        unit: Unit::Mebibytes,
        noisy: false,
        range: false,
    },
    Metric {
        key: "rss_peak",
        title: "rss peak",
        get: |s| s.rss_peak.map(bytes_to_f64),
        unit: Unit::Mebibytes,
        noisy: true,
        range: false,
    },
    Metric {
        key: "pages",
        title: "pages",
        get: |s| s.pages.map(f64::from),
        unit: Unit::Count,
        noisy: false,
        range: false,
    },
];

/// The metrics shown in the run table.
const RUN_COLUMNS: &[&str] =
    &["wall", "compile", "export", "edit", "iters", "heap peak", "rss peak"];

/// The metrics shown in the comparison table.
const COMPARE_COLUMNS: &[&str] =
    &["wall", "compile", "edit", "iters", "heap peak", "heap kept", "rss peak"];

fn bytes_to_f64(bytes: u64) -> f64 {
    bytes as f64
}

/// Median and range of one metric over all runs.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Stat {
    pub median: f64,
    pub min: f64,
    pub max: f64,
}

impl Stat {
    /// Aggregates values. Returns `None` for an empty slice.
    pub fn of(values: &[f64]) -> Option<Self> {
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let (&min, &max) = (sorted.first()?, sorted.last()?);
        let mid = sorted.len() / 2;
        let median = if sorted.len() % 2 == 1 {
            sorted[mid]
        } else {
            (sorted[mid - 1] + sorted[mid]) / 2.0
        };
        Some(Self { median, min, max })
    }

    /// Whether the ranges of two stats overlap.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.min <= other.max && other.min <= self.max
    }
}

/// All samples of one case and scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub case: String,
    pub scenario: String,
    pub samples: Vec<Sample>,
    /// Per-metric aggregates, keyed by [`Metric::key`]. Metrics without any
    /// value are absent.
    pub summary: BTreeMap<String, Stat>,
}

impl Entry {
    pub fn new(case: &str, scenario: &str, samples: Vec<Sample>) -> Self {
        let summary = METRICS
            .iter()
            .filter_map(|metric| {
                let values: Vec<f64> = samples.iter().filter_map(metric.get).collect();
                Some((metric.key.to_string(), Stat::of(&values)?))
            })
            .collect();
        Self {
            case: case.into(),
            scenario: scenario.into(),
            samples,
            summary,
        }
    }
}

/// The machine a result was measured on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Host {
    pub os: String,
    pub arch: String,
    pub cpus: usize,
}

/// The results file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Results {
    pub schema: u32,
    pub commit: String,
    pub dirty: bool,
    pub date: String,
    pub host: Host,
    pub size: String,
    pub runs: usize,
    pub backend: String,
    pub entries: Vec<Entry>,
}

/// The unit suffix and divisor for showing `value`.
fn scale(value: f64, unit: Unit) -> (f64, &'static str) {
    match unit {
        Unit::Millis if value >= 1000.0 => (1000.0, "s"),
        Unit::Millis => (1.0, "ms"),
        Unit::Mebibytes => (1_048_576.0, "MiB"),
        Unit::Count => (1.0, ""),
    }
}

fn number(value: f64, divisor: f64, unit: Unit) -> String {
    match unit {
        Unit::Count => format!("{value}"),
        _ if divisor == 1000.0 => format!("{:.2}", value / divisor),
        _ => format!("{:.1}", value / divisor),
    }
}

fn format_value(value: f64, unit: Unit) -> String {
    let (divisor, suffix) = scale(value, unit);
    format!("{} {suffix}", number(value, divisor, unit))
        .trim_end()
        .to_string()
}

fn format_stat(stat: Option<&Stat>, metric: &Metric) -> String {
    let Some(stat) = stat else { return "-".into() };
    let median = format_value(stat.median, metric.unit);
    if !metric.range || stat.min == stat.max {
        return median;
    }
    let (divisor, suffix) = scale(stat.median, metric.unit);
    let range = format!(
        "{}-{}",
        number(stat.min, divisor, metric.unit),
        number(stat.max, divisor, metric.unit)
    );
    let space = if suffix.is_empty() { "" } else { " " };
    format!("{median} ({range}{space}{suffix})")
}

fn metric(title: &str) -> &'static Metric {
    METRICS.iter().find(|m| m.title == title).expect("known metric")
}

/// A rendered table: a header row and body rows.
struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    /// Aligned plain text.
    fn plain(&self) -> String {
        let columns = self.header.len();
        let widths: Vec<usize> = (0..columns)
            .map(|c| {
                std::iter::once(&self.header)
                    .chain(&self.rows)
                    .map(|row| row[c].chars().count())
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        let mut out = String::new();
        for (i, row) in std::iter::once(&self.header).chain(&self.rows).enumerate() {
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(c, cell)| format!("{cell:<width$}", width = widths[c]))
                .collect();
            writeln!(out, "{}", cells.join("  ").trim_end()).unwrap();
            if i == 0 {
                let rule: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
                writeln!(out, "{}", rule.join("  ")).unwrap();
            }
        }
        out
    }

    /// A GitHub-flavored markdown table.
    fn markdown(&self) -> String {
        let mut out = String::new();
        writeln!(out, "| {} |", self.header.join(" | ")).unwrap();
        writeln!(out, "|{}|", vec!["---"; self.header.len()].join("|")).unwrap();
        for row in &self.rows {
            writeln!(out, "| {} |", row.join(" | ")).unwrap();
        }
        out
    }
}

fn run_table(results: &Results) -> Table {
    let mut header = vec!["case".to_string(), "scenario".to_string()];
    header.extend(RUN_COLUMNS.iter().map(|c| c.to_string()));
    let rows = results
        .entries
        .iter()
        .map(|entry| {
            let mut row = vec![entry.case.clone(), entry.scenario.clone()];
            for title in RUN_COLUMNS {
                let metric = metric(title);
                row.push(format_stat(entry.summary.get(metric.key), metric));
            }
            row
        })
        .collect();
    Table { header, rows }
}

/// The run summary as aligned text.
pub fn render_run(results: &Results) -> String {
    run_table(results).plain()
}

/// The run summary as markdown, with a heading describing the setup.
pub fn render_run_markdown(results: &Results) -> String {
    format!("{}\n{}", describe(results), run_table(results).markdown())
}

fn describe(results: &Results) -> String {
    format!(
        "`{}{}` on {}/{} with {} cpus, size `{}`, {} runs, backend `{}`.\n",
        results.commit.get(..10).unwrap_or(&results.commit),
        if results.dirty { "-dirty" } else { "" },
        results.host.os,
        results.host.arch,
        results.host.cpus,
        results.size,
        results.runs,
        results.backend,
    )
}

/// How one metric changed between two results.
pub struct Delta {
    pub old: f64,
    pub new: f64,
    /// Relative change in percent. `None` if the old value is zero.
    pub percent: Option<f64>,
    /// Whether the change is within the noise of the measurement.
    pub noise: bool,
}

/// Compares one metric of two stats.
pub fn delta(old: &Stat, new: &Stat, noisy: bool) -> Delta {
    let percent = (old.median != 0.0).then(|| (new.median / old.median - 1.0) * 100.0);
    Delta {
        old: old.median,
        new: new.median,
        percent,
        noise: noisy && old.overlaps(new),
    }
}

fn format_delta(old: Option<&Stat>, new: Option<&Stat>, metric: &Metric) -> String {
    let (Some(old), Some(new)) = (old, new) else {
        return match (old, new) {
            (None, None) => "-".into(),
            (Some(old), None) => {
                format!("{} -> -", format_value(old.median, metric.unit))
            }
            _ => format!("- -> {}", format_value(new.expect("some").median, metric.unit)),
        };
    };
    if old.median == new.median {
        return format_value(old.median, metric.unit);
    }
    let delta = delta(old, new, metric.noisy);
    let change = match delta.percent {
        Some(p) if delta.noise => format!("~{p:+.1}%"),
        Some(p) => format!("{p:+.1}%"),
        None if delta.old == delta.new => "0%".into(),
        None => "new".into(),
    };
    format!(
        "{} -> {} ({change})",
        format_value(delta.old, metric.unit),
        format_value(delta.new, metric.unit)
    )
}

fn compare_table(old: &Results, new: &Results) -> Table {
    let mut header = vec!["case".to_string(), "scenario".to_string()];
    header.extend(COMPARE_COLUMNS.iter().map(|c| c.to_string()));
    let mut rows = Vec::new();
    for entry in &new.entries {
        let Some(base) = old
            .entries
            .iter()
            .find(|e| e.case == entry.case && e.scenario == entry.scenario)
        else {
            continue;
        };
        let mut row = vec![entry.case.clone(), entry.scenario.clone()];
        for title in COMPARE_COLUMNS {
            let metric = metric(title);
            row.push(format_delta(
                base.summary.get(metric.key),
                entry.summary.get(metric.key),
                metric,
            ));
        }
        rows.push(row);
    }
    Table { header, rows }
}

fn compare_legend(old: &Results, new: &Results) -> String {
    format!(
        "- old: {}\n- new: {}\n- `~` marks a change within the run-to-run range of both results.\n",
        describe(old).trim_end(),
        describe(new).trim_end(),
    )
}

/// The comparison as aligned text.
pub fn render_compare(old: &Results, new: &Results) -> String {
    format!("{}\n{}", compare_legend(old, new), compare_table(old, new).plain())
}

/// The comparison as markdown.
pub fn render_compare_markdown(old: &Results, new: &Results) -> String {
    format!("{}\n{}", compare_legend(old, new), compare_table(old, new).markdown())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(wall: f64, heap: u64) -> Sample {
        Sample {
            wall_ms: wall,
            heap_peak: Some(heap),
            ..Sample::default()
        }
    }

    fn results(entries: Vec<Entry>) -> Results {
        Results {
            schema: SCHEMA,
            commit: "0123456789abcdef".into(),
            dirty: false,
            date: "2025-01-01T00:00:00Z".into(),
            host: Host { os: "linux".into(), arch: "x86_64".into(), cpus: 4 },
            size: "small".into(),
            runs: 3,
            backend: "in-process".into(),
            entries,
        }
    }

    fn entry(wall: &[f64], heap: u64) -> Entry {
        let samples = wall.iter().map(|w| sample(*w, heap)).collect();
        Entry::new("prose", "cold", samples)
    }

    #[test]
    fn stats_use_the_median_of_the_runs() {
        let stat = Stat::of(&[5.0, 1.0, 3.0]).unwrap();
        assert_eq!((stat.median, stat.min, stat.max), (3.0, 1.0, 5.0));
        let stat = Stat::of(&[4.0, 1.0, 2.0, 3.0]).unwrap();
        assert_eq!(stat.median, 2.5);
        assert!(Stat::of(&[]).is_none());
    }

    #[test]
    fn time_deltas_are_noise_when_ranges_overlap() {
        let old = Stat::of(&[100.0, 110.0, 120.0]).unwrap();
        let overlapping = Stat::of(&[115.0, 125.0, 135.0]).unwrap();
        let separate = Stat::of(&[200.0, 210.0, 220.0]).unwrap();
        assert!(delta(&old, &overlapping, true).noise);
        assert!(!delta(&old, &separate, true).noise);
        assert!(!delta(&old, &overlapping, false).noise, "exact metrics are never noise");
    }

    #[test]
    fn compare_marks_noise_but_not_exact_metrics() {
        let old = results(vec![entry(&[100.0, 110.0, 120.0], 1 << 20)]);
        let new = results(vec![entry(&[115.0, 125.0, 135.0], 2 << 20)]);
        let text = render_compare(&old, &new);
        let row = text.lines().find(|l| l.starts_with("prose")).unwrap();
        assert!(row.contains("~+"), "wall delta is noise: {row}");
        assert!(row.contains("1.0 MiB -> 2.0 MiB (+100.0%)"), "heap is exact: {row}");
    }

    #[test]
    fn compare_shows_unchanged_metrics_as_one_value() {
        let old = results(vec![entry(&[100.0, 110.0, 120.0], 1 << 20)]);
        let text = render_compare(&old, &old);
        let row = text.lines().find(|l| l.starts_with("prose")).unwrap();
        assert!(row.contains("1.0 MiB") && !row.contains("->"), "{row}");
    }

    #[test]
    fn compare_skips_entries_missing_on_one_side() {
        let old = results(vec![entry(&[1.0], 1)]);
        let mut other = entry(&[1.0], 1);
        other.case = "table".into();
        let new = results(vec![other]);
        let text = render_compare_markdown(&old, &new);
        assert!(!text.contains("table |"));
    }

    #[test]
    fn markdown_has_a_header_separator() {
        let text = render_run_markdown(&results(vec![entry(&[1.0, 2.0], 1 << 20)]));
        assert!(text.contains("| case | scenario |"));
        assert!(text.contains("|---|"));
    }
}
