use clap::{Parser, ValueHint};

use super::{Input, ProcessArgs, Target, WorldArgs, input_value_parser};

/// Compiles an input file and reports problems without exporting anything.
#[derive(Debug, Clone, Parser)]
pub struct CheckCommand {
    /// Path to input Typst file. Use `-` to read input from stdin.
    #[clap(
        value_parser = input_value_parser(),
        value_hint = ValueHint::FilePath,
        required_unless_present = "list_lints",
    )]
    pub input: Option<Input>,

    /// The target to compile for.
    #[clap(long, default_value_t)]
    pub target: Target,

    /// Also runs the linter, which reports error-prone patterns.
    ///
    /// Rules are configured in the `[tool.lint]` table of the `typst.toml` in
    /// the project root, e.g. `unused-binding = "allow"`. A
    /// `// lint-allow: <rule>` comment silences a rule on the next line.
    #[clap(long)]
    pub lint: bool,

    /// Lists the lint rules with their default levels.
    #[clap(long, exclusive = true)]
    pub list_lints: bool,

    /// World arguments.
    #[clap(flatten)]
    pub world: WorldArgs,

    /// Processing arguments.
    #[clap(flatten)]
    pub process: ProcessArgs,
}
