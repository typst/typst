use typst::syntax::{RootedPath, Source, VirtualPath, VirtualRoot};
use typst_lint::{Config, Lint};

use crate::IdeWorld;

/// Reports error-prone patterns in a source file.
///
/// This runs the linter's file rules, which need no compilation and are cheap
/// enough to run whenever the file changes. Rule levels come from the
/// `[tool.lint]` table of the project's `typst.toml`; an invalid table is
/// ignored here and reported by `typst check --lint`. Files of packages are
/// not linted. Each lint's diagnostic can be shown like a compiler warning,
/// with the rule's id as its code.
///
/// Rules that need all project files or a compilation only run in
/// `typst check --lint`.
pub fn lint(world: &dyn IdeWorld, source: &Source) -> Vec<Lint> {
    if *source.id().get().root() != VirtualRoot::Project {
        return vec![];
    }
    let is_main = source.id() == world.upcast().main();
    typst_lint::lint_file(source, is_main, &config(world))
}

/// Reads the lint configuration from the project's `typst.toml`.
fn config(world: &dyn IdeWorld) -> Config {
    let Ok(vpath) = VirtualPath::new("typst.toml") else { return Config::default() };
    let id = RootedPath::new(VirtualRoot::Project, vpath).intern();
    world
        .upcast()
        .file(id)
        .ok()
        .and_then(|bytes| Config::from_manifest(std::str::from_utf8(&bytes).ok()?).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use typst::WorldExt;

    use super::lint;
    use crate::tests::TestWorld;

    /// Lints the main file and returns each lint's rule id and text.
    fn test(world: &TestWorld) -> Vec<(&'static str, String)> {
        lint(world, &world.main)
            .into_iter()
            .map(|lint| {
                let range = world.range(lint.diagnostic.span).unwrap();
                (lint.rule.id, world.main.text()[range].into())
            })
            .collect()
    }

    #[test]
    fn test_lint() {
        let world = TestWorld::new("#let x = 1\n#if true { set text(red) }");
        assert_eq!(
            test(&world),
            [("unused-binding", "x".into()), ("if-set", "set text(red)".into())]
        );
    }

    #[test]
    fn test_lint_reads_config() {
        let world = TestWorld::new("#let x = 1\n#if true { set text(red) }")
            .with_file("typst.toml", "[tool.lint]\nunused-binding = \"allow\"");
        assert_eq!(test(&world), [("if-set", "set text(red)".into())]);
    }

    #[test]
    fn test_lint_ignores_invalid_config() {
        let world = TestWorld::new("#let x = 1")
            .with_file("typst.toml", "[tool.lint]\nunused-bindings = \"allow\"");
        assert_eq!(test(&world), [("unused-binding", "x".into())]);
    }
}
