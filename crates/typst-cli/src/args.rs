// This module is imported both from the `typst-cli` crate itself
// and from its build script. In this module, you can only import from crates
// that are both runtime and build dependencies of this crate, or else
// Rust will give a confusing error message about a missing crate.

use std::fmt::{self, Display, Formatter};
use std::io::Write;
use std::num::NonZeroUsize;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::str::FromStr;

use clap::builder::styling::{AnsiColor, Effects};
use clap::builder::{Styles, TypedValueParser, ValueParser};
use clap::{ArgAction, Args, ColorChoice, Parser, Subcommand, ValueEnum, ValueHint};
use clap_complete::Generator;
use semver::Version;
use serde::Serialize;
use typst_utils::{display_possible_values, parse_sys_input_pair};

#[path = "check_args.rs"]
mod check_args;

pub use self::check_args::CheckCommand;

/// The character typically used to separate path components
/// in environment variables.
pub const ENV_PATH_SEP: char = if cfg!(windows) { ';' } else { ':' };

/// The overall structure of the help.
#[rustfmt::skip]
const HELP_TEMPLATE: &str = "\
Typst {version}

{usage-heading} {usage}

{all-args}{after-help}\
";

/// Adds a list of useful links after the normal help.
#[rustfmt::skip]
const AFTER_HELP: &str = color_print::cstr!("\
<s><u>Resources:</></>
  <s>Tutorial:</>                 https://typst.app/docs/tutorial/
  <s>Reference documentation:</>  https://typst.app/docs/reference/
  <s>Templates & Packages:</>     https://typst.app/universe/
  <s>Forum for questions:</>      https://forum.typst.app/
");

const STYLES: Styles = Styles::styled()
    .literal(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
    .placeholder(AnsiColor::Blue.on_default());

/// The Typst compiler.
#[derive(Debug, Clone, Parser)]
#[clap(
    name = "typst",
    version = format!(
        "{} ({})",
        typst_utils::version().raw(),
        typst_utils::display_commit(typst_utils::version().commit()),
    ),
    author,
    help_template = HELP_TEMPLATE,
    after_help = AFTER_HELP,
    max_term_width = 80,
    styles = STYLES,
)]
pub struct CliArguments {
    /// The command to run.
    #[command(subcommand)]
    pub command: Command,

    /// Whether to use color. When set to `auto`, uses color if the terminal supports it.
    #[clap(long, default_value_t = ColorChoice::Auto, default_missing_value = "always")]
    pub color: ColorChoice,

    /// Path to a custom CA certificate to use when making network requests.
    #[clap(long, env = "TYPST_CERT")]
    pub cert: Option<PathBuf>,
}

/// What to do.
#[derive(Debug, Clone, Subcommand)]
#[command()]
pub enum Command {
    /// Compiles an input file into a supported output format.
    #[command(visible_alias = "c")]
    Compile(CompileCommand),

    /// Watches an input file and recompiles on changes.
    #[command(visible_alias = "w")]
    Watch(WatchCommand),

    /// Compiles an input file and reports problems without exporting anything.
    Check(CheckCommand),

    /// Initializes a new project from a template.
    Init(InitCommand),

    /// Processes an input file to extract provided metadata (deprecated, use `eval` instead).
    #[command(hide = true)]
    Query(QueryCommand),

    /// Evaluates a piece of Typst code, optionally in the context of a document.
    Eval(EvalCommand),

    /// Generates documentation for a module from its doc comments.
    Doc(DocCommand),

    /// Lists all discovered fonts in system and custom font paths.
    Fonts(FontsCommand),

    /// Self update the Typst CLI.
    #[cfg_attr(not(feature = "self-update"), clap(hide = true))]
    Update(UpdateCommand),

    /// Generates shell completion scripts.
    Completions(CompletionsCommand),

    /// Formats Typst source files.
    Fmt(FmtCommand),

    /// Displays debugging information about Typst.
    Info(InfoCommand),
}

/// Compiles an input file into a supported output format.
#[derive(Debug, Clone, Parser)]
pub struct CompileCommand {
    /// Arguments for compilation.
    #[clap(flatten)]
    pub args: CompileArgs,
}

/// Watches an input file and recompiles on changes.
#[derive(Debug, Clone, Parser)]
pub struct WatchCommand {
    /// Arguments for compilation.
    #[clap(flatten)]
    pub args: CompileArgs,

    /// Stops the watcher from taking over the terminal.
    ///
    /// With this flag, the watcher will only ever print normal output lines,
    /// not clear or reconfigure the terminal.
    #[arg(long)]
    pub no_fullscreen: bool,

    /// Arguments for the HTTP server.
    #[cfg(feature = "http-server")]
    #[clap(flatten)]
    pub server: ServerArgs,
}

/// Initializes a new project from a template.
#[derive(Debug, Clone, Parser)]
pub struct InitCommand {
    /// The template to use, e.g. `@preview/charged-ieee`.
    ///
    /// You can specify the version by appending e.g. `:0.1.0`. If no version is
    /// specified, Typst will default to the latest version.
    ///
    /// Supports both local and published templates.
    pub template: String,

    /// The project directory, defaults to the template's name.
    pub dir: Option<String>,

    /// Arguments related to storage of packages in the system.
    #[clap(flatten)]
    pub package: PackageArgs,
}

/// Processes an input file to extract provided metadata (deprecated, use `eval` instead).
#[derive(Debug, Clone, Parser)]
pub struct QueryCommand {
    /// Path to input Typst file. Use `-` to read input from stdin.
    #[clap(value_parser = input_value_parser(), value_hint = ValueHint::FilePath)]
    pub input: Input,

    /// Defines which elements to retrieve.
    pub selector: String,

    /// Extracts just one field from all retrieved elements.
    #[clap(long = "field")]
    pub field: Option<String>,

    /// Expects and retrieves exactly one element.
    #[clap(long = "one", default_value = "false")]
    pub one: bool,

    /// The format to serialize in.
    #[clap(long = "format", default_value_t)]
    pub format: SerializationFormat,

    /// Whether to pretty-print the serialized output.
    ///
    /// Only applies to JSON format.
    #[clap(long)]
    pub pretty: bool,

    /// The target to compile for.
    #[clap(long, default_value_t)]
    pub target: Target,

    /// World arguments.
    #[clap(flatten)]
    pub world: WorldArgs,

    /// Processing arguments.
    #[clap(flatten)]
    pub process: ProcessArgs,
}

/// Evaluates a piece of Typst code, optionally in the context of a document.
#[derive(Debug, Clone, Parser)]
pub struct EvalCommand {
    /// The piece of Typst code to evaluate.
    pub expression: String,

    /// A file in whose context to evaluate the code. Can be used to
    /// introspect the document. Use `-` to read input from stdin.
    #[clap(long = "in", value_hint = ValueHint::FilePath, value_parser = input_value_parser())]
    pub r#in: Option<Input>,

    /// The target to compile for.
    #[clap(long, default_value_t)]
    pub target: Target,

    /// Path to output file. Use `-` to write output to stdout.
    #[clap(
         long, short,
         default_value = "-",
         value_parser = output_value_parser(),
         value_hint = ValueHint::FilePath,
     )]
    pub output: Output,

    /// The format to serialize in.
    #[clap(long = "format", short = 'f')]
    pub format: Option<EvalSerializationFormat>,

    /// Whether to pretty-print the serialized output.
    ///
    /// Only applies to JSON format.
    #[clap(long)]
    pub pretty: bool,

    /// The world arguments.
    #[clap(flatten)]
    pub world: WorldArgs,

    /// The processing arguments.
    #[clap(flatten)]
    pub process: ProcessArgs,
}

/// Generates documentation for a module from its doc comments.
#[derive(Debug, Clone, Parser)]
pub struct DocCommand {
    /// Path to the module to document.
    #[clap(value_parser = input_value_parser(), value_hint = ValueHint::FilePath)]
    pub input: Input,

    /// Path to the output file. Defaults to the input's path with the
    /// format's extension. Use `-` to write output to stdout.
    #[clap(value_parser = output_value_parser(), value_hint = ValueHint::FilePath)]
    pub output: Option<Output>,

    /// The format of the output file, inferred from the extension by default.
    #[arg(long = "format", short = 'f')]
    pub format: Option<DocFormat>,

    /// Only compiles the `example` blocks in the doc comments and reports
    /// failing ones, without writing documentation.
    #[arg(long)]
    pub test: bool,

    /// The world arguments.
    #[clap(flatten)]
    pub world: WorldArgs,

    /// The processing arguments.
    #[clap(flatten)]
    pub process: ProcessArgs,
}

/// The format of generated documentation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum)]
pub enum DocFormat {
    /// A single HTML page.
    Html,
    /// A PDF document.
    Pdf,
}

/// Lists all discovered fonts in system and custom font paths.
#[derive(Debug, Clone, Parser)]
pub struct FontsCommand {
    /// Common font arguments.
    #[clap(flatten)]
    pub font: FontArgs,

    /// Also lists style variants of each font family.
    #[arg(long)]
    pub variants: bool,
}

/// Update the CLI using a pre-compiled binary from a Typst GitHub release.
#[derive(Debug, Clone, Parser)]
pub struct UpdateCommand {
    /// Which version to update to (defaults to latest).
    pub version: Option<Version>,

    /// Forces a downgrade to an older version (required for downgrading).
    #[clap(long, default_value_t = false)]
    pub force: bool,

    /// Reverts to the version from before the last update (only possible if
    /// `typst update` has previously ran).
    #[clap(
        long,
        default_value_t = false,
        conflicts_with = "version",
        conflicts_with = "force"
    )]
    pub revert: bool,

    /// Custom path to the backup file created on update and used by `--revert`,
    /// defaults to system-dependent location
    #[clap(long = "backup-path", env = "TYPST_UPDATE_BACKUP_PATH", value_name = "FILE")]
    pub backup_path: Option<PathBuf>,
}

/// Generates shell completion scripts.
#[derive(Debug, Clone, Parser)]
pub struct CompletionsCommand {
    /// The shell to generate completions for.
    #[arg(value_enum)]
    pub shell: Shell,
}

/// Formats Typst source files.
///
/// Style options not given here are read from the `[tool.typstyle]` section
/// of the closest `typst.toml` or from the closest `typstyle.toml`, looking
/// upwards from each file.
#[derive(Debug, Clone, Parser)]
pub struct FmtCommand {
    /// Files or directories to format. Directories are searched recursively
    /// for `.typ` files. Use `-` to format stdin to stdout.
    #[clap(required = true, value_hint = ValueHint::AnyPath)]
    pub paths: Vec<PathBuf>,

    /// Only checks whether the files are formatted, without changing them.
    /// Fails if a file needs formatting.
    #[arg(long, conflicts_with = "diff")]
    pub check: bool,

    /// Like `--check`, but also shows a diff of the changes formatting would
    /// make.
    #[arg(long)]
    pub diff: bool,

    /// The maximum width of a line [default: 80].
    #[arg(long, short = 'l')]
    pub line_width: Option<usize>,

    /// The number of spaces per indentation level [default: 2].
    #[arg(long, short = 't')]
    pub indent_width: Option<usize>,

    /// How to wrap text in markup [default: none].
    #[arg(long, value_enum)]
    pub wrap_text: Option<FmtWrapText>,

    /// Which line endings to write [default: preserve].
    #[arg(long, value_enum)]
    pub line_ending: Option<FmtLineEnding>,

    /// Keeps the order of import items instead of sorting them.
    #[arg(long)]
    pub no_reorder_import_items: bool,
}

/// How `typst fmt` wraps text in markup.
#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FmtWrapText {
    /// Keeps line breaks as they are.
    None,
    /// Fills lines up to the line width.
    Fill,
    /// Puts each sentence on its own line.
    Sentence,
    /// Puts each sentence on its own line and fills long ones up to the line
    /// width.
    FillSentence,
}

/// Which line endings `typst fmt` writes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FmtLineEnding {
    /// Line feeds.
    Lf,
    /// Carriage returns followed by line feeds.
    Crlf,
    /// Carriage returns with line feeds if the file uses them throughout,
    /// line feeds otherwise.
    Preserve,
}

/// Which shell to generate completions for.
#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum)]
#[clap(rename_all = "lowercase")]
#[expect(clippy::enum_variant_names)]
pub enum Shell {
    Bash,
    Elvish,
    Fish,
    Nushell,
    PowerShell,
    Zsh,
}

impl Generator for Shell {
    fn file_name(&self, name: &str) -> String {
        match self {
            Shell::Bash => clap_complete::shells::Bash.file_name(name),
            Shell::Elvish => clap_complete::shells::Elvish.file_name(name),
            Shell::Fish => clap_complete::shells::Fish.file_name(name),
            Shell::Nushell => clap_complete_nushell::Nushell.file_name(name),
            Shell::PowerShell => clap_complete::shells::PowerShell.file_name(name),
            Shell::Zsh => clap_complete::shells::Zsh.file_name(name),
        }
    }

    fn generate(&self, cmd: &clap::Command, buf: &mut dyn Write) {
        match self {
            Shell::Bash => clap_complete::shells::Bash.generate(cmd, buf),
            Shell::Elvish => clap_complete::shells::Elvish.generate(cmd, buf),
            Shell::Fish => clap_complete::shells::Fish.generate(cmd, buf),
            Shell::Nushell => clap_complete_nushell::Nushell.generate(cmd, buf),
            Shell::PowerShell => clap_complete::shells::PowerShell.generate(cmd, buf),
            Shell::Zsh => clap_complete::shells::Zsh.generate(cmd, buf),
        }
    }
}

/// Displays environment variables and default values Typst uses.
#[derive(Debug, Clone, Parser)]
pub struct InfoCommand {
    /// The format to serialize in, if it should be machine-readable.
    ///
    /// If no format is passed the output is displayed human-readable. Note that
    /// human-readable format truncates the build commit hash value.
    #[arg(long = "format", short = 'f')]
    pub format: Option<SerializationFormat>,

    /// Whether to pretty-print the serialized output.
    ///
    /// Only applies to JSON format.
    #[clap(long)]
    pub pretty: bool,
}

/// Arguments for compilation and watching.
#[derive(Debug, Clone, Args)]
pub struct CompileArgs {
    /// Path to input Typst file. Use `-` to read input from stdin.
    #[clap(value_parser = input_value_parser(), value_hint = ValueHint::FilePath)]
    pub input: Input,

    /// Path to output file (PDF, PNG, SVG, or HTML). Use `-` to write output to
    /// stdout.
    ///
    /// For output formats emitting one file per page (PNG & SVG), a page number
    /// template must be present if the source document renders to multiple
    /// pages. Use `{p}` for page numbers, `{0p}` for zero padded page numbers
    /// and `{t}` for page count. For example, `page-{0p}-of-{t}.png` creates
    /// `page-01-of-10.png`, `page-02-of-10.png`, and so on.
    #[clap(
         required_if_eq("input", "-"),
         value_parser = output_value_parser(),
         value_hint = ValueHint::FilePath,
     )]
    pub output: Option<Output>,

    /// The format of the output file, inferred from the extension by default.
    #[arg(long = "format", short = 'f')]
    pub format: Option<OutputFormat>,

    /// World arguments.
    #[clap(flatten)]
    pub world: WorldArgs,

    /// Whether to pretty-print produced output.
    ///
    /// This formats the output in a more human-readable, but less
    /// space-efficient way. Affects HTML, SVG, and PDF export, but not PNG
    /// export.
    #[arg(
        long = "pretty",
        default_missing_value = "true",
        num_args = 0..=1,
        require_equals = true,
    )]
    pub pretty: Option<bool>,

    /// Which pages to export. When unspecified, all pages are exported.
    ///
    /// Pages to export are separated by commas, and can be either simple page
    /// numbers (e.g. '2,5' to export only pages 2 and 5) or page ranges (e.g.
    /// '2,3-6,8-' to export page 2, pages 3 to 6 (inclusive), page 8 and any
    /// pages after it).
    ///
    /// Page numbers are one-indexed and correspond to physical page numbers in
    /// the document (therefore not being affected by the document's page
    /// counter).
    #[arg(long = "pages", value_delimiter = ',')]
    pub pages: Option<Vec<Pages>>,

    /// One (or multiple comma-separated) PDF standards that Typst will enforce
    /// conformance with.
    #[arg(long = "pdf-standard", value_delimiter = ',')]
    pub pdf_standard: Vec<PdfStandard>,

    /// By default, even when not producing a `PDF/UA-1` document, a tagged PDF
    /// document is written to provide a baseline of accessibility. In some
    /// circumstances (for example when trying to reduce the size of a document)
    /// it can be desirable to disable tagged PDF.
    // TODO: Remove deprecated flag in the 0.17 release cycle.
    #[arg(long = "no-pdf-tags", hide = true)]
    pub no_pdf_tags: bool,

    /// Enables or disables PDF tagging.
    ///
    /// By default, even when not producing a `PDF/UA-1` document, a tagged PDF
    /// document is written to provide a baseline of accessibility. In some
    /// circumstances (for example when trying to reduce the size of a document)
    /// it can be desirable to disable PDF tags.
    #[arg(
        long = "pdf-tagged",
        default_missing_value = "true",
        num_args = 0..=1,
        require_equals = true,
    )]
    pub pdf_tagged: Option<bool>,

    /// Path to the ICC profile of the CMYK output device.
    ///
    /// Overrides the profile set with `pdf(output-profile: ..)` in the
    /// document. Used for PDF export and for `--soft-proof`.
    #[arg(long = "output-profile", value_name = "PATH", value_hint = ValueHint::FilePath)]
    pub output_profile: Option<PathBuf>,

    /// Simulates the colors of the output device in PNG and SVG export.
    ///
    /// Every color is converted to CMYK through the output profile and back,
    /// so that the image shows how the document comes out in print. Uses the
    /// profile from `--output-profile` or the document's
    /// `pdf(output-profile: ..)`, and the document's
    /// `pdf(rendering-intent: ..)`. Images keep their colors.
    #[arg(long = "soft-proof")]
    pub soft_proof: bool,

    /// The PPI (pixels per inch) to use for PNG export.
    ///
    /// [default: 144]
    #[arg(long = "ppi")]
    pub ppi: Option<f64>,

    /// File path to which a Makefile with the current compilation's
    /// dependencies will be written.
    #[clap(long = "make-deps", value_name = "PATH", hide = true)]
    pub make_deps: Option<PathBuf>,

    /// File path to which a list of current compilation's dependencies will be
    /// written. Use `-` to write to stdout.
    #[clap(
        long,
        value_name = "PATH",
        value_parser = output_value_parser(),
        value_hint = ValueHint::FilePath,
    )]
    pub deps: Option<Output>,

    /// File format to use for dependencies.
    #[clap(long, default_value_t)]
    pub deps_format: DepsFormat,

    /// Processing arguments.
    #[clap(flatten)]
    pub process: ProcessArgs,

    /// Opens the output file with the default viewer or a specific program
    /// after compilation. Ignored if output is stdout.
    ///
    /// When passing a specific program, the name must be attached with
    /// an equals sign (`--open=VIEWER`).
    #[arg(long = "open", value_name = "VIEWER", require_equals = true)]
    pub open: Option<Option<String>>,

    /// Produces performance timings of the compilation process. (experimental)
    ///
    /// The resulting JSON file can be loaded into a tracing tool such as
    /// <https://ui.perfetto.dev>. It does not contain any sensitive information
    /// apart from file names and line numbers.
    #[arg(long = "timings", value_name = "OUTPUT_JSON")]
    pub timings: Option<PathBuf>,
}

/// Arguments for the construction of a world. Shared by compile, watch, eval, and
/// query.
#[derive(Debug, Clone, Args)]
pub struct WorldArgs {
    /// Configures the project root (for absolute paths).
    #[clap(long = "root", env = "TYPST_ROOT", value_name = "DIR")]
    pub root: Option<PathBuf>,

    /// Add a string key-value pair visible through `sys.inputs`.
    #[clap(
        short = 'i',
        long = "input",
        value_name = "key=value",
        action = ArgAction::Append,
        value_parser = ValueParser::new(parse_sys_input_pair),
    )]
    pub inputs: Vec<(String, String)>,

    /// Common font arguments.
    #[clap(flatten)]
    pub font: FontArgs,

    /// Arguments related to storage of packages in the system.
    #[clap(flatten)]
    pub package: PackageArgs,

    /// The document's creation date formatted as a UNIX timestamp.
    ///
    /// For more information, see <https://reproducible-builds.org/specs/source-date-epoch/>.
    #[clap(
        long = "creation-timestamp",
        env = "SOURCE_DATE_EPOCH",
        value_name = "UNIX_TIMESTAMP"
    )]
    pub creation_timestamp: Option<i64>,
}

/// Arguments for configuration the process of compilation itself.
#[derive(Debug, Clone, Args)]
pub struct ProcessArgs {
    /// Number of parallel jobs spawned during compilation. Defaults to number
    /// of CPUs. Setting it to 1 disables parallelism.
    #[clap(long, short)]
    pub jobs: Option<usize>,

    /// Enables in-development features that may be changed or removed at any
    /// time.
    #[arg(long = "features", value_delimiter = ',', env = "TYPST_FEATURES")]
    pub features: Vec<Feature>,

    /// The format to emit diagnostics in.
    #[clap(long, default_value_t, env = "TYPST_DIAGNOSTIC_FORMAT")]
    pub diagnostic_format: DiagnosticFormat,

    /// Whose `log` messages to show. Warnings are always shown.
    #[clap(long, default_value_t)]
    pub logs: LogFilter,
}

/// Arguments related to where packages are stored in the system.
#[derive(Debug, Clone, Args)]
pub struct PackageArgs {
    /// Custom path to local packages, defaults to system-dependent location.
    #[clap(long = "package-path", env = "TYPST_PACKAGE_PATH", value_name = "DIR")]
    pub package_path: Option<PathBuf>,

    /// Custom path to package cache, defaults to system-dependent location.
    #[clap(
        long = "package-cache-path",
        env = "TYPST_PACKAGE_CACHE_PATH",
        value_name = "DIR"
    )]
    pub package_cache_path: Option<PathBuf>,
}

/// Common arguments to customize available fonts.
#[derive(Debug, Clone, Parser)]
pub struct FontArgs {
    /// Adds additional directories that are recursively searched for fonts.
    ///
    /// If multiple paths are specified, they are separated by the system's path
    /// separator (`:` on Unix-like systems and `;` on Windows).
    #[clap(
        long = "font-path",
        env = "TYPST_FONT_PATHS",
        value_name = "DIR",
        value_delimiter = ENV_PATH_SEP,
        value_parser = font_path_value_parser(),
    )]
    pub font_paths: Vec<Option<PathBuf>>,

    /// Ensures system fonts won't be searched, unless explicitly included via
    /// `--font-path`.
    #[arg(long, env = "TYPST_IGNORE_SYSTEM_FONTS")]
    pub ignore_system_fonts: bool,

    /// Ensures fonts embedded into Typst won't be considered.
    #[cfg(feature = "embedded-fonts")]
    #[arg(long, env = "TYPST_IGNORE_EMBEDDED_FONTS")]
    pub ignore_embedded_fonts: bool,

    /// Arguments for downloading fonts that are not installed.
    #[clap(flatten)]
    pub remote: RemoteFontArgs,
}

/// Arguments for downloading fonts that are not installed.
#[derive(Debug, Clone, Args)]
pub struct RemoteFontArgs {
    /// Downloads font families that are not installed when a document uses
    /// them.
    ///
    /// The fonts come from a catalog of freely licensed families (Fontsource
    /// and the Google Fonts repository). Downloads are cached, so later
    /// compilations also work offline. Installed fonts always take precedence
    /// and font fallback never downloads anything.
    #[arg(long, env = "TYPST_DOWNLOAD_FONTS")]
    pub download_fonts: bool,

    /// Downloads fonts from this mirror instead of the default sources.
    ///
    /// A mirror is a URL or a local directory that serves the Fontsource
    /// catalog as `index.json` next to family directories laid out like the
    /// Google Fonts repository. Only used with `--download-fonts`.
    #[arg(long, env = "TYPST_FONT_MIRROR", value_name = "URL|DIR")]
    pub font_mirror: Option<String>,

    /// Custom path to the font download cache, defaults to a system-dependent
    /// location.
    #[arg(long, env = "TYPST_FONT_CACHE_PATH", value_name = "DIR")]
    pub font_cache_path: Option<PathBuf>,
}

/// Arguments for the HTTP server.
#[cfg(feature = "http-server")]
#[derive(Debug, Clone, Parser)]
pub struct ServerArgs {
    /// Disables the built-in HTTP server for HTML export.
    #[clap(long)]
    pub no_serve: bool,

    /// Disables the injected live reload script for HTML export. The HTML that
    /// is written to disk isn't affected either way.
    #[clap(long)]
    pub no_reload: bool,

    /// The port where HTML is served.
    ///
    /// Defaults to the first free port in the range 3000-3005.
    #[clap(long)]
    pub port: Option<u16>,
}

/// An input that is either stdin or a real path.
#[derive(Debug, Clone)]
pub enum Input {
    /// Stdin, represented by `-`.
    Stdin,
    /// A non-empty path.
    Path(PathBuf),
}

impl Display for Input {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Input::Stdin => f.pad("stdin"),
            Input::Path(path) => path.display().fmt(f),
        }
    }
}

/// An output that is either stdout or a real path.
#[derive(Debug, Clone)]
pub enum Output {
    /// Stdout, represented by `-`.
    Stdout,
    /// A non-empty path.
    Path(PathBuf),
}

impl Output {
    /// Write data to the output.
    pub fn write(&self, buffer: &[u8]) -> std::io::Result<()> {
        match self {
            Output::Stdout => std::io::stdout().write_all(buffer),
            Output::Path(path) => std::fs::write(path, buffer),
        }
    }

    /// Open the output for writing.
    pub fn open(&self) -> std::io::Result<OpenOutput<'_>> {
        match self {
            Self::Stdout => Ok(OpenOutput::Stdout(std::io::stdout().lock())),
            Self::Path(path) => std::fs::File::create(path).map(OpenOutput::File),
        }
    }
}

impl Display for Output {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Output::Stdout => f.pad("stdout"),
            Output::Path(path) => path.display().fmt(f),
        }
    }
}

/// A step-by-step writable version of [`Output`].
#[derive(Debug)]
pub enum OpenOutput<'a> {
    Stdout(std::io::StdoutLock<'a>),
    File(std::fs::File),
}

impl Write for OpenOutput<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            OpenOutput::Stdout(v) => v.write(buf),
            OpenOutput::File(v) => v.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            OpenOutput::Stdout(v) => v.flush(),
            OpenOutput::File(v) => v.flush(),
        }
    }
}

/// Which format to use for the generated output.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, ValueEnum)]
pub enum OutputFormat {
    Pdf,
    Png,
    Svg,
    Html,
    Bundle,
    Epub,
}

impl OutputFormat {
    /// Whether this format results in a `PagedDocument`.
    pub fn is_paged(self) -> bool {
        matches!(self, Self::Pdf | Self::Png | Self::Svg)
    }
}

display_possible_values!(OutputFormat);

/// Which format to use for a generated dependency file.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, ValueEnum)]
pub enum DepsFormat {
    /// Encodes as JSON, failing for non-Unicode paths.
    #[default]
    Json,
    /// Separates paths with NULL bytes and can express all paths.
    Zero,
    /// Emits in Make format, omitting inexpressible paths.
    Make,
}

display_possible_values!(DepsFormat);

/// The target to compile for.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, ValueEnum)]
pub enum Target {
    /// PDF and image formats.
    #[default]
    Paged,
    /// HTML.
    Html,
    /// Bundle.
    Bundle,
}

display_possible_values!(Target);

/// Which format to use for diagnostics.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, ValueEnum)]
pub enum DiagnosticFormat {
    #[default]
    Human,
    Short,
}

display_possible_values!(DiagnosticFormat);

/// Whose `log` messages to show.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, ValueEnum)]
pub enum LogFilter {
    /// Shows messages from the project, but not from packages.
    #[default]
    Project,
    /// Shows all messages, including those from packages.
    All,
    /// Hides all messages.
    None,
}

display_possible_values!(LogFilter);

/// An in-development feature that may be changed or removed at any time.
#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum, Serialize)]
pub enum Feature {
    Html,
    Bundle,
    A11yExtras,
}

display_possible_values!(Feature);

/// A PDF standard that Typst can enforce conformance with.
#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum)]
#[expect(non_camel_case_types)]
pub enum PdfStandard {
    /// PDF 1.4.
    #[value(name = "1.4")]
    V_1_4,
    /// PDF 1.5.
    #[value(name = "1.5")]
    V_1_5,
    /// PDF 1.6.
    #[value(name = "1.6")]
    V_1_6,
    /// PDF 1.7.
    #[value(name = "1.7")]
    V_1_7,
    /// PDF 2.0.
    #[value(name = "2.0")]
    V_2_0,
    /// PDF/A-1b.
    #[value(name = "a-1b")]
    A_1b,
    /// PDF/A-1a.
    #[value(name = "a-1a")]
    A_1a,
    /// PDF/A-2b.
    #[value(name = "a-2b")]
    A_2b,
    /// PDF/A-2u.
    #[value(name = "a-2u")]
    A_2u,
    /// PDF/A-2a.
    #[value(name = "a-2a")]
    A_2a,
    /// PDF/A-3b.
    #[value(name = "a-3b")]
    A_3b,
    /// PDF/A-3u.
    #[value(name = "a-3u")]
    A_3u,
    /// PDF/A-3a.
    #[value(name = "a-3a")]
    A_3a,
    /// PDF/A-4.
    #[value(name = "a-4")]
    A_4,
    /// PDF/A-4f.
    #[value(name = "a-4f")]
    A_4f,
    /// PDF/A-4e.
    #[value(name = "a-4e")]
    A_4e,
    /// PDF/UA-1.
    #[value(name = "ua-1")]
    UA_1,
    /// PDF/UA-2.
    #[value(name = "ua-2")]
    UA_2,
    /// PDF/X-4.
    #[value(name = "x-4")]
    X_4,
}

display_possible_values!(PdfStandard);

/// Output file format for query and info commands
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, ValueEnum)]
pub enum SerializationFormat {
    #[default]
    Json,
    Yaml,
}

display_possible_values!(SerializationFormat);

/// Output file format for eval command
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, ValueEnum)]
pub enum EvalSerializationFormat {
    #[default]
    Json,
    Yaml,
    /// Prints the output without any additional formatting or escaping
    /// (only supports strings and bytes).
    Raw,
}

display_possible_values!(EvalSerializationFormat);

/// Implements parsing of page ranges (`1-3`, `4`, `5-`, `-2`), used by the
/// `CompileCommand.pages` argument, through the [`FromStr`] trait instead of a
/// value parser, in order to generate better errors.
///
/// See also: <https://github.com/clap-rs/clap/issues/5065>
#[derive(Debug, Clone)]
pub struct Pages(pub RangeInclusive<Option<NonZeroUsize>>);

impl FromStr for Pages {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.split('-').map(str::trim).collect::<Vec<_>>().as_slice() {
            [] | [""] => Err("page range must not be empty"),
            [single_page] => {
                let page_number = parse_page_number(single_page)?;
                Ok(Pages(Some(page_number)..=Some(page_number)))
            }
            ["", ""] => Err("page range must have start or end"),
            [start, ""] => Ok(Pages(Some(parse_page_number(start)?)..=None)),
            ["", end] => Ok(Pages(None..=Some(parse_page_number(end)?))),
            [start, end] => {
                let start = parse_page_number(start)?;
                let end = parse_page_number(end)?;
                if start > end {
                    Err("page range must end at a page after the start")
                } else {
                    Ok(Pages(Some(start)..=Some(end)))
                }
            }
            [_, _, _, ..] => Err("page range must have a single hyphen"),
        }
    }
}

/// Parses a single page number.
fn parse_page_number(value: &str) -> Result<NonZeroUsize, &'static str> {
    if value == "0" {
        Err("page numbers start at one")
    } else {
        NonZeroUsize::from_str(value).map_err(|_| "not a valid page number")
    }
}

/// The clap value parser used by `SharedArgs.input`
fn input_value_parser() -> impl TypedValueParser<Value = Input> {
    clap::builder::OsStringValueParser::new().try_map(|value| {
        if value.is_empty() {
            Err(clap::Error::new(clap::error::ErrorKind::InvalidValue))
        } else if value == "-" {
            Ok(Input::Stdin)
        } else {
            Ok(Input::Path(value.into()))
        }
    })
}

/// The clap value parser used by `CompileCommand.output`
fn output_value_parser() -> impl TypedValueParser<Value = Output> {
    clap::builder::OsStringValueParser::new().try_map(|value| {
        // Empty value also handled by clap for `Option<Output>`
        if value.is_empty() {
            Err(clap::Error::new(clap::error::ErrorKind::InvalidValue))
        } else if value == "-" {
            Ok(Output::Stdout)
        } else {
            Ok(Output::Path(value.into()))
        }
    })
}

/// Allows empty paths (so that `--font-path ""` works) and turns them into
/// `None`. There is no simple way to filter these out in the arg parsing layer,
/// so we do so later.
fn font_path_value_parser() -> impl TypedValueParser<Value = Option<PathBuf>> {
    clap::builder::OsStringValueParser::new().map(|s| (!s.is_empty()).then(|| s.into()))
}
