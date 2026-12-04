//! A linter for Typst source code.
//!
//! The linter reports error-prone patterns that the compiler accepts. Every
//! finding comes from a [`Rule`] in the [`RULES`] registry and carries that
//! rule's id, so that tools can display it as `warning[if-set]` and users can
//! configure or silence it by id.
//!
//! Rules come in three tiers:
//! - File rules inspect the syntax tree of one file. They need no compilation
//!   and are cheap enough to run on every keystroke in an editor.
//! - Project rules inspect all files of a project together.
//! - Compiler rules give ids to warnings that the compiler already emits, so
//!   that these can be configured and silenced like any other lint.
//!
//! A `// lint-allow: <id>, <id>` comment silences the listed rules on the next
//! line, or on its own line if code precedes it there.

mod config;
mod rules;
mod suppress;
#[cfg(test)]
mod tests;

use std::fmt::{self, Debug, Formatter};
use std::str::FromStr;

use typst_library::diag::{Severity, SourceDiagnostic};
use typst_syntax::{FileId, LinkedNode, Source};

pub use self::config::Config;
pub use self::rules::RULES;

/// A lint rule in the [`RULES`] registry.
pub struct Rule {
    /// The rule's id, e.g. `if-set`.
    pub id: &'static str,
    /// The level the rule has unless configured otherwise.
    pub level: Level,
    /// Explains what the rule reports and why. The first line is a summary.
    pub docs: &'static str,
    /// How the rule finds problems.
    check: Check,
}

impl Rule {
    /// The first line of the rule's documentation.
    pub fn summary(&self) -> &'static str {
        self.docs.lines().next().unwrap_or_default()
    }
}

impl Debug for Rule {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "Rule({})", self.id)
    }
}

/// How a rule finds problems.
enum Check {
    /// Inspects the syntax tree of one file.
    File(fn(&File, &mut Vec<SourceDiagnostic>)),
    /// Inspects the syntax trees of all files in a project.
    Project(fn(&[Source], &mut Vec<SourceDiagnostic>)),
    /// Claims compiler warnings whose message starts with this prefix.
    Compiler(&'static str),
}

/// A file under inspection by a file rule.
struct File<'a> {
    /// The file's source.
    source: &'a Source,
    /// Whether this is the project's entry point. Top-level definitions of
    /// other files may be used by the files that import them.
    is_main: bool,
}

/// How a rule's findings are reported.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Level {
    /// The rule is turned off.
    Allow,
    /// Findings are warnings.
    Warn,
    /// Findings are errors and fail the check.
    Error,
}

impl Level {
    /// The name of the level, as written in a configuration.
    pub fn name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    /// The severity of the level's findings, if any are reported.
    fn severity(self) -> Option<Severity> {
        match self {
            Self::Allow => None,
            Self::Warn => Some(Severity::Warning),
            Self::Error => Some(Severity::Error),
        }
    }
}

impl FromStr for Level {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [Self::Allow, Self::Warn, Self::Error]
            .into_iter()
            .find(|level| level.name() == s)
            .ok_or(())
    }
}

/// A problem found by a lint rule.
#[derive(Debug, Clone)]
pub struct Lint {
    /// The rule that found the problem.
    pub rule: &'static Rule,
    /// Describes the problem. Its severity reflects the configured level.
    pub diagnostic: SourceDiagnostic,
}

/// The findings for a whole project.
#[derive(Debug, Clone, Default)]
pub struct ProjectLints {
    /// The problems found, ordered by file and position.
    pub lints: Vec<Lint>,
    /// The compiler warnings that no rule claimed.
    pub warnings: Vec<SourceDiagnostic>,
}

/// Looks up a rule by its id.
pub fn rule(id: &str) -> Option<&'static Rule> {
    RULES.iter().find(|rule| rule.id == id)
}

/// Runs the file rules on one file.
///
/// This needs no compilation, which suits editors. Set `is_main` if the file
/// is the project's entry point, as only then its unused top-level
/// definitions are reported.
pub fn lint_file(source: &Source, is_main: bool, config: &Config) -> Vec<Lint> {
    let mut lints = vec![];
    run_file_rules(source, is_main, config, &mut lints);
    suppress::apply(lints, std::slice::from_ref(source))
}

/// Runs all rules on a project.
///
/// The `sources` are the project's files, `main` is its entry point, and the
/// `warnings` are what compiling it produced.
pub fn lint_project(
    sources: &[Source],
    main: FileId,
    warnings: &[SourceDiagnostic],
    config: &Config,
) -> ProjectLints {
    let mut lints = vec![];
    for source in sources {
        run_file_rules(source, source.id() == main, config, &mut lints);
    }

    for rule in RULES {
        if let Check::Project(check) = rule.check {
            run(rule, config, &mut lints, |sink| check(sources, sink));
        }
    }

    let mut unclaimed = vec![];
    for warning in warnings {
        let claimant = RULES.iter().find(|rule| match rule.check {
            Check::Compiler(prefix) => {
                warning.severity == Severity::Warning
                    && warning.message.starts_with(prefix)
            }
            _ => false,
        });
        match claimant {
            Some(rule) => {
                run(rule, config, &mut lints, |sink| sink.push(warning.clone()));
            }
            None => unclaimed.push(warning.clone()),
        }
    }

    ProjectLints {
        lints: suppress::apply(lints, sources),
        warnings: unclaimed,
    }
}

/// Runs every enabled file rule on a file.
fn run_file_rules(
    source: &Source,
    is_main: bool,
    config: &Config,
    lints: &mut Vec<Lint>,
) {
    let file = File { source, is_main };
    for rule in RULES {
        if let Check::File(check) = rule.check {
            run(rule, config, lints, |sink| check(&file, sink));
        }
    }
}

/// Runs one rule unless it is turned off, and records its findings with the
/// configured severity.
fn run(
    rule: &'static Rule,
    config: &Config,
    lints: &mut Vec<Lint>,
    check: impl FnOnce(&mut Vec<SourceDiagnostic>),
) {
    let Some(severity) = config.level(rule).severity() else { return };
    let mut sink = vec![];
    check(&mut sink);
    lints.extend(sink.into_iter().map(|mut diagnostic| {
        diagnostic.severity = severity;
        Lint { rule, diagnostic }
    }));
}

/// Calls `f` on a node and all its descendants, in source order.
fn walk<'a>(node: &LinkedNode<'a>, f: &mut impl FnMut(&LinkedNode<'a>)) {
    f(node);
    for child in node.children() {
        walk(&child, f);
    }
}
