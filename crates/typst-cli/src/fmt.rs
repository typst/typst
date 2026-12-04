use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use ecow::eco_format;
use serde::Deserialize;
use typst::diag::{HintedStrResult, StrResult, bail};
use typst::syntax::DiagSpanKind;
use typstyle_core::{Config, LineEnding, Typstyle, WrapMode};

use crate::args::{FmtCommand, FmtLineEnding, FmtWrapText};

/// Execute a formatting command.
pub fn fmt(command: &FmtCommand) -> HintedStrResult<()> {
    let mut files = vec![];
    for path in &command.paths {
        if path.as_os_str() == "-" || path.is_file() {
            files.push(path.clone());
        } else if path.is_dir() {
            collect(path, &mut files)
                .map_err(|err| eco_format!("failed to read {}: {err}", path.display()))?;
        } else {
            bail!("{} does not exist", path.display());
        }
    }

    let mut failed = 0;
    let mut unformatted = 0;
    for file in &files {
        match format_file(command, file) {
            Ok(true) => {}
            Ok(false) => unformatted += 1,
            Err(err) => {
                failed += 1;
                eprintln!("{err}");
            }
        }
    }

    if failed > 0 {
        bail!("failed to format {failed} of {} files", files.len());
    }
    if unformatted > 0 {
        bail!("{unformatted} of {} files are not formatted", files.len());
    }
    Ok(())
}

/// Formats one file, or stdin for `-`.
///
/// Returns whether the file was formatted already. When checking, an
/// unformatted file is reported, otherwise it is overwritten.
fn format_file(command: &FmtCommand, path: &Path) -> StrResult<bool> {
    let stdin = path.as_os_str() == "-";
    let text = if stdin {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|err| eco_format!("failed to read stdin: {err}"))?;
        text
    } else {
        std::fs::read_to_string(path)
            .map_err(|err| eco_format!("failed to read {}: {err}", path.display()))?
    };

    let dir =
        if stdin { Path::new(".") } else { path.parent().unwrap_or(Path::new(".")) };
    let config = config(command, dir)?;
    let formatted = format(&config, text.clone()).map_err(|err| {
        let name = if stdin { "stdin".into() } else { path.display().to_string() };
        eco_format!("{name}:{err}")
    })?;

    let name = path.display();
    if command.diff {
        if formatted != text {
            let diff = similar::TextDiff::from_lines(&text, &formatted);
            print!(
                "{}",
                diff.unified_diff().header(&name.to_string(), &name.to_string())
            );
        }
    } else if command.check {
        if formatted != text {
            println!("{name} is not formatted");
        }
    } else if stdin {
        std::io::stdout()
            .write_all(formatted.as_bytes())
            .map_err(|err| eco_format!("failed to write to stdout: {err}"))?;
        return Ok(true);
    } else if formatted != text {
        std::fs::write(path, &formatted)
            .map_err(|err| eco_format!("failed to write {name}: {err}"))?;
        return Ok(true);
    }
    Ok(formatted == text)
}

/// Formats source text, reporting the first syntax error as `line:column:
/// message` if there is one.
fn format(config: &Config, text: String) -> StrResult<String> {
    let source = typstyle_core::source_from_text(text);
    if let Some(error) = source.root().errors_and_warnings().0.into_iter().next() {
        let start = match error.span.get() {
            DiagSpanKind::Number { num, sub_range, .. } => {
                source.range(num, sub_range).map(|range| range.start)
            }
            DiagSpanKind::Range { range, .. } => Some(range.start),
            DiagSpanKind::Detached => None,
        };
        let (line, column) = start
            .and_then(|start| source.lines().byte_to_line_column(start))
            .unwrap_or_default();
        bail!("{}:{}: {}, so it was not formatted", line + 1, column + 1, error.message);
    }
    Typstyle::new(config.clone())
        .format_source(source)
        .render()
        .map_err(|err| eco_format!("{err}"))
}

/// Collects all `.typ` files below a directory, skipping hidden entries.
fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries = std::fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect(&path, files)?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "typ") {
            files.push(path);
        }
    }
    Ok(())
}

/// Style options from a configuration file.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
struct Style {
    line_width: Option<usize>,
    indent_width: Option<usize>,
    wrap_text: Option<FmtWrapText>,
    line_ending: Option<FmtLineEnding>,
    reorder_import_items: Option<bool>,
}

/// A `typst.toml` manifest, of which only `[tool.typstyle]` matters here.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Manifest {
    tool: Tool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Tool {
    typstyle: Style,
}

/// Builds the formatter configuration for a file in the given directory.
///
/// Command line options take precedence over the closest configuration file.
fn config(command: &FmtCommand, dir: &Path) -> StrResult<Config> {
    let style = find_style(dir)?;
    let default = Config::default();
    Ok(Config {
        max_width: command.line_width.or(style.line_width).unwrap_or(default.max_width),
        tab_spaces: command
            .indent_width
            .or(style.indent_width)
            .unwrap_or(default.tab_spaces),
        wrap_mode: match command.wrap_text.or(style.wrap_text) {
            None => default.wrap_mode,
            Some(FmtWrapText::None) => WrapMode::None,
            Some(FmtWrapText::Fill) => WrapMode::Fill,
            Some(FmtWrapText::Sentence) => WrapMode::Sentence,
            Some(FmtWrapText::FillSentence) => WrapMode::FillSentence,
        },
        line_ending: match command.line_ending.or(style.line_ending) {
            None => default.line_ending,
            Some(FmtLineEnding::Lf) => LineEnding::Lf,
            Some(FmtLineEnding::Crlf) => LineEnding::Crlf,
            Some(FmtLineEnding::Preserve) => LineEnding::Preserve,
        },
        reorder_import_items: !command.no_reorder_import_items
            && style.reorder_import_items.unwrap_or(default.reorder_import_items),
        ..default
    })
}

/// Reads the style from the closest `typstyle.toml` or `typst.toml`.
fn find_style(dir: &Path) -> StrResult<Style> {
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    for dir in dir.ancestors() {
        let typstyle = dir.join("typstyle.toml");
        if typstyle.is_file() {
            return read_toml::<Style>(&typstyle);
        }
        let manifest = dir.join("typst.toml");
        if manifest.is_file() {
            return read_toml::<Manifest>(&manifest)
                .map(|manifest| manifest.tool.typstyle);
        }
    }
    Ok(Style::default())
}

fn read_toml<T: for<'de> Deserialize<'de>>(path: &Path) -> StrResult<T> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| eco_format!("failed to read {}: {err}", path.display()))?;
    toml::from_str(&text)
        .map_err(|err| eco_format!("failed to parse {}: {err}", path.display()))
}
