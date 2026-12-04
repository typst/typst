use typst::Features;
use typst::foundations::{SilentBindingGuard, Value};
use typst::{Library, LibraryExt};
use typst_library::diag::{Severity, SourceDiagnostic};
use typst_syntax::{
    DiagSpanKind, FileId, RootedPath, Source, Span, VirtualPath, VirtualRoot,
};

use crate::rules::LATEX_COMMANDS;
use crate::{Config, Level, Lint, lint_file, lint_project};

/// A lint as `(rule id, linted text)`.
type Found = (&'static str, String);

fn source(path: &str, text: &str) -> Source {
    let path = RootedPath::new(VirtualRoot::Project, VirtualPath::new(path).unwrap());
    Source::new(FileId::new(path), text)
}

fn found(lints: &[Lint], sources: &[Source]) -> Vec<Found> {
    lints
        .iter()
        .map(|lint| {
            let DiagSpanKind::Number { id, num, sub_range } = lint.diagnostic.span.get()
            else {
                return (lint.rule.id, String::new());
            };
            let source = sources.iter().find(|s| s.id() == id).unwrap();
            let range = source.range(num, sub_range).unwrap();
            (lint.rule.id, source.text()[range].into())
        })
        .collect()
}

/// Lints a file that is the project's entry point.
fn lint(text: &str) -> Vec<Found> {
    lint_with(text, &Config::default())
}

fn lint_with(text: &str, config: &Config) -> Vec<Found> {
    let main = source("main.typ", text);
    found(&lint_file(&main, true, config), &[main])
}

fn hints(text: &str) -> Vec<String> {
    let main = source("main.typ", text);
    lint_file(&main, true, &Config::default())
        .into_iter()
        .flat_map(|lint| lint.diagnostic.hints.into_iter().map(|hint| hint.v.into()))
        .collect()
}

fn lint_found(id: &'static str, text: &str) -> Found {
    (id, text.into())
}

#[test]
fn test_if_set() {
    assert_eq!(
        lint("#if draft { set text(red) }"),
        [lint_found("if-set", "set text(red)")]
    );
    assert_eq!(hints("#if draft { set text(red) }"), ["use `set text(red) if draft`"]);
    assert_eq!(
        lint("#if a [#show: emph] else { set text(red); show: strong }"),
        [
            lint_found("if-set", "show: emph"),
            lint_found("if-set", "set text(red)"),
            lint_found("if-set", "show: strong"),
        ]
    );
    assert_eq!(
        hints("#if a {} else { set text(red) }"),
        ["set and show rules only apply to the rest of the block they are in"]
    );
}

#[test]
fn test_if_set_with_content_after() {
    assert_eq!(lint("#if draft { set text(red); [Draft] }"), []);
    assert_eq!(lint("#if draft [#set text(red)\n Draft]"), []);
    assert_eq!(lint("#if draft { set text(red); let x = 1; x }"), []);
    assert_eq!(lint("#set text(red) if draft"), []);
}

#[test]
fn test_show_set() {
    assert_eq!(
        lint("#show heading: it => { set text(red); it }"),
        [lint_found("show-set", "it => { set text(red); it }")]
    );
    assert_eq!(
        hints("#show heading: it => [#set text(red)\n#it]"),
        ["use `show heading: set text(red)`"]
    );
    assert_eq!(
        hints("#show: body => { set text(red); set par(justify: true); body }"),
        ["use one show-set rule per set rule: `set text(red)`, `set par(justify: true)`"]
    );
    assert_eq!(lint("#show heading: it => { set text(red); emph(it) }"), []);
    assert_eq!(lint("#show heading: it => { set text(red); [#it] }"), []);
    assert_eq!(lint("#show heading: it => it"), []);
    assert_eq!(lint("#show heading: set text(red)"), []);
}

#[test]
fn test_unused_binding() {
    assert_eq!(lint("#{ let x = 1 }"), [lint_found("unused-binding", "x")]);
    assert_eq!(
        lint("#let size = 1pt\n#text(size: 2pt)[A]"),
        [lint_found("unused-binding", "size")]
    );
    assert_eq!(lint("#let (a, b) = (1, 2)\n#a"), [lint_found("unused-binding", "b")]);
    assert_eq!(
        lint("#let f(n) = if n > 0 { f(n - 1) }"),
        [lint_found("unused-binding", "f")]
    );
    assert_eq!(
        hints("#{ let x = 1 }"),
        ["if this is intentional, prefix it with an underscore: `_x`"]
    );
}

#[test]
fn test_used_binding() {
    assert_eq!(lint("#{ let x = 1; x }"), []);
    assert_eq!(lint("#{ let x = 1; let x = x + 1; x }"), []);
    assert_eq!(lint("#let alpha2 = 1\n$alpha2$"), []);
    assert_eq!(lint("#let point = (x: 1)\n$point.x$"), []);
    assert_eq!(lint("#let f(n) = n\n#f(1)"), []);
    assert_eq!(lint("#let x = 1\n#let g(y: x) = y\n#g()"), []);
    assert_eq!(lint("#let x = 1\n#for i in range(x) [#i]"), []);
    assert_eq!(lint("#let k = 1\n#match 2 { n if n > k => n, _ => none }"), []);
    assert_eq!(lint("#let t = int\n#match 2 { n is t => n, _ => none }"), []);
    assert_eq!(lint("#{ let _x = 1 }"), []);
    assert_eq!(lint("#{ let x = (a: 1); x.a = 2 }"), []);
}

#[test]
fn test_top_level_binding_outside_main() {
    let library = source("lib.typ", "#let helper = 1\n#{ let local = 2 }");
    assert_eq!(
        found(&lint_file(&library, false, &Config::default()), &[library]),
        [lint_found("unused-binding", "local")]
    );
}

#[test]
fn test_unused_import() {
    assert_eq!(lint("#import \"a.typ\": b, c\n#c"), [lint_found("unused-import", "b")]);
    assert_eq!(lint("#import \"a.typ\": b as d\n#b"), [lint_found("unused-import", "d")]);
    assert_eq!(lint("#import \"a.typ\""), [lint_found("unused-import", "\"a.typ\"")]);
    assert_eq!(lint("#import \"a.typ\" as m"), [lint_found("unused-import", "m")]);
    assert_eq!(lint("#import \"a.typ\"\n#a.b"), []);
    assert_eq!(lint("#import \"a.typ\": *"), []);
    assert_eq!(lint("#import \"a.typ\" as m: b\n#m\n#b"), []);
}

#[test]
fn test_latex_command() {
    assert_eq!(lint("$a cdot b$"), [lint_found("latex-command", "cdot")]);
    assert_eq!(hints("$a cdot b$"), ["use `dot.op` instead"]);
    assert_eq!(lint("#let cdot = sym.dot\n$a cdot b$"), []);
    assert_eq!(lint("$a dot b$"), []);
    assert_eq!(lint("#cdot"), []);
}

#[test]
fn test_latex_commands_match_the_library() {
    let library = Library::new([]);
    let math = library.math.scope();
    let guard = SilentBindingGuard::new(Features::default());
    for &(latex, typst) in LATEX_COMMANDS {
        assert!(math.get(latex).is_none(), "`{latex}` is defined in math");
        let mut parts = typst.split('.');
        let base = parts.next().unwrap();
        let value = math
            .get(base)
            .unwrap_or_else(|| panic!("`{base}` is not defined in math"))
            .read(&guard)
            .unwrap()
            .clone();
        match value {
            Value::Symbol(mut symbol) => {
                for modifier in parts {
                    symbol = symbol
                        .modified((), modifier)
                        .unwrap_or_else(|_| panic!("`{typst}` is no symbol"));
                }
            }
            _ => assert_eq!(parts.next(), None, "`{base}` has no modifiers"),
        }
    }
}

#[test]
fn test_missing_default_arm() {
    assert_eq!(
        lint("#match 1 { 1 => \"one\", 2 => \"two\" }"),
        [lint_found("missing-default-arm", "match")]
    );
    assert_eq!(
        lint("#match 1 { n if n > 0 => n }"),
        [lint_found("missing-default-arm", "match")]
    );
    assert_eq!(lint("#match 1 { 1 => \"one\", _ => \"many\" }"), []);
    assert_eq!(lint("#match 1 { 1 => \"one\", n => n }"), []);
    assert_eq!(lint("#match 1 { 1 => \"one\", (_) => none }"), []);
    assert_eq!(lint("#match 1 { 1 | _ => none }"), []);
    assert_eq!(lint("#match true { true => 1, false => 0 }"), []);
}

#[test]
fn test_lint_allow_comments() {
    assert_eq!(lint("// lint-allow: if-set\n#if a { set text(red) }"), []);
    assert_eq!(lint("#if a { set text(red) } // lint-allow: if-set"), []);
    assert_eq!(
        lint("// lint-allow: unused-binding, if-set\n#if a { set text(red) }"),
        []
    );
    assert_eq!(
        lint("// lint-allow: show-set\n#if a { set text(red) }"),
        [lint_found("if-set", "set text(red)")]
    );
    assert_eq!(
        lint("// lint-allow: if-set\n\n#if a { set text(red) }"),
        [lint_found("if-set", "set text(red)")]
    );
}

#[test]
fn test_config() {
    let config = Config::from_manifest(
        "[package]\nname = \"x\"\n\n[tool.lint]\nif-set = \"allow\"\nunused-binding = \"error\"\n",
    )
    .unwrap();
    let main = source("main.typ", "#if a { set text(red) }\n#{ let x = 1 }");
    let lints = lint_file(&main, true, &config);
    assert_eq!(found(&lints, &[main]), [lint_found("unused-binding", "x")]);
    assert_eq!(lints[0].diagnostic.severity, Severity::Error);
    assert_eq!(config.level(crate::rule("show-set").unwrap()), Level::Warn);
}

#[test]
fn test_config_errors() {
    assert_eq!(
        Config::from_manifest("[tool.lint]\nif-sett = \"allow\"").unwrap_err(),
        "unknown lint rule `if-sett`"
    );
    assert_eq!(
        Config::from_manifest("[tool.lint]\nif-set = \"off\"").unwrap_err(),
        "lint level of `if-set` in typst.toml must be \"allow\", \"warn\", or \"error\""
    );
    assert!(Config::from_manifest("[tool]\nlint = 1").is_err());
    assert!(Config::from_manifest("[package]\nname = \"x\"").is_ok());
}

#[test]
fn test_unreferenced_label() {
    let mut config = Config::default();
    config.set("unreferenced-label", Level::Warn).unwrap();
    let sources = [
        source("main.typ", "= Intro <intro>\n= End <end>\n#include \"ch.typ\""),
        source("ch.typ", "See @intro. <here>\n#show <here>: emph\n#ref(label(\"x\"))"),
    ];
    let main = sources[0].id();
    let lints = lint_project(&sources, main, &[], &config).lints;
    assert_eq!(found(&lints, &sources), [lint_found("unreferenced-label", "<end>")]);
    assert!(lint_project(&sources, main, &[], &Config::default()).lints.is_empty());
}

#[test]
fn test_compiler_warnings() {
    let sources = [source(
        "main.typ",
        "#text(font: \"Foo\")[A]\n#text(font: \"Bar\")[B] // lint-allow: unknown-font",
    )];
    let span = |text: &str| {
        let offset = sources[0].text().find(text).unwrap();
        let node = typst_syntax::LinkedNode::new(sources[0].root())
            .leaf_at(offset + 1, typst_syntax::Side::After)
            .unwrap();
        node.span()
    };
    let warnings = [
        SourceDiagnostic::warning(span("\"Foo\""), "unknown font family: foo"),
        SourceDiagnostic::warning(span("\"Bar\""), "unknown font family: bar"),
        SourceDiagnostic::warning(Span::detached(), "something else"),
    ];
    let main = sources[0].id();
    let result = lint_project(&sources, main, &warnings, &Config::default());
    assert_eq!(found(&result.lints, &sources), [lint_found("unknown-font", "\"Foo\"")]);
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(result.warnings[0].message, "something else");

    let config = Config::from_manifest("[tool.lint]\nunknown-font = \"allow\"").unwrap();
    let result = lint_project(&sources, main, &warnings, &config);
    assert!(result.lints.is_empty());
    assert_eq!(result.warnings.len(), 1);
}
