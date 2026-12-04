//! Formats every test of the Typst test suite and checks that the result is
//! stable, parses, and has the same syntax tree as the original, apart from
//! whitespace and other layout-only differences.
//!
//! This guards the formatter against syntax it does not know: a node it drops
//! or rewrites shows up as a tree difference here.

use std::path::{Path, PathBuf};

use typst_syntax::ast::Expr;
use typst_syntax::{SyntaxKind, SyntaxNode};
use typstyle_core::{Config, Typstyle, source_from_text};

#[test]
fn suite_roundtrip() {
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/suite");
    let mut files = vec![];
    collect(&suite, &mut files);
    assert!(!files.is_empty(), "no test files found in {}", suite.display());

    // Narrow lines provoke as many line breaks as possible.
    let typstyles = [Config::new(), Config::new().with_width(20)].map(Typstyle::new);

    let mut formatted = 0;
    let mut failures = vec![];
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for (name, body) in split_tests(&text) {
            let original = source_from_text(body);
            if original.root().diagnosis().errors {
                continue;
            }
            for typstyle in &typstyles {
                formatted += 1;
                if let Err(err) = check(typstyle, body) {
                    failures.push(format!("{} ({name}): {err}", file.display()));
                }
            }
        }
    }

    assert!(formatted > 1000, "only {formatted} tests were formatted");
    assert!(
        failures.is_empty(),
        "{} of {formatted} formatted tests failed:\n\n{}",
        failures.len(),
        failures.join("\n\n"),
    );
}

/// Formats the text and checks the result.
fn check(typstyle: &Typstyle, text: &str) -> Result<(), String> {
    let once = typstyle
        .format_text(text)
        .render()
        .map_err(|err| format!("formatting failed: {err}"))?;
    let source = source_from_text(once.as_str());
    if source.root().diagnosis().errors {
        return Err(format!("output does not parse:\n{once}"));
    }

    let (before, after) = (shape(text), shape(&once));
    if comments(&before) != comments(&after) {
        return Err(format!("comments changed:\n{once}"));
    }
    let (before, after) = (without_comments(before), without_comments(after));
    if before != after {
        let at = before.iter().zip(&after).take_while(|(a, b)| a == b).count();
        let context = |tokens: &[String]| {
            tokens[at.saturating_sub(3)..(at + 3).min(tokens.len())].join(" ")
        };
        return Err(format!(
            "syntax tree changed:\n  before: {}\n  after:  {}\noutput:\n{once}",
            context(&before),
            context(&after),
        ));
    }

    let twice = typstyle
        .format_text(once.as_str())
        .render()
        .map_err(|err| format!("formatting the output failed: {err}"))?;
    if once != twice {
        return Err(format!("not idempotent:\nfirst:\n{once}\nsecond:\n{twice}"));
    }
    Ok(())
}

/// The tokens of a syntax tree that matter for its meaning.
///
/// Whitespace is dropped in code and collapsed in markup and math, where it
/// can produce a space. Comments keep their text without whitespace, and are
/// compared separately. Beyond
/// that, the tokens hide the changes the formatter makes on purpose:
///
/// - Commas and semicolons, since node kinds already tell `(x)` from `(x,)`.
/// - Parentheses around expressions, closure parameters, and import lists, as
///   the tree shape already encodes precedence and grouping.
/// - Braces it puts around a broken closure body.
/// - The order of imported items, which it sorts.
/// - Indentation in raw blocks, which Typst strips.
/// - Spaces next to math alignment points and around list, enum, and term
///   items, which do not render.
fn shape(text: &str) -> Vec<String> {
    let source = source_from_text(text);
    let mut tokens = vec![];
    walk(source.root(), SyntaxKind::End, &mut tokens);
    while tokens.get(1).is_some_and(|token| token == "space") {
        tokens.remove(1);
    }
    while tokens.len() >= 2 && tokens[tokens.len() - 2] == "space" {
        tokens.remove(tokens.len() - 2);
    }
    tokens
}

fn walk(node: &SyntaxNode, parent: SyntaxKind, tokens: &mut Vec<String>) {
    let spaced = matches!(
        parent,
        SyntaxKind::Markup | SyntaxKind::Math | SyntaxKind::MathDelimited
    );
    match node.kind() {
        SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {
            if spaced && tokens.last().is_none_or(|last| !is_spaceless(last)) {
                tokens.push("space".into());
            }
        }
        SyntaxKind::LineComment | SyntaxKind::BlockComment => {
            let text: String =
                node.leaf_text().chars().filter(|c| !c.is_whitespace()).collect();
            tokens.push(format!("comment {text}"));
        }
        SyntaxKind::Comma | SyntaxKind::Semicolon => {}
        SyntaxKind::LeftParen | SyntaxKind::RightParen
            if matches!(
                parent,
                SyntaxKind::Parenthesized | SyntaxKind::Params | SyntaxKind::ModuleImport
            ) => {}
        SyntaxKind::Parenthesized => {
            for child in node.children() {
                walk(child, node.kind(), tokens);
            }
        }
        SyntaxKind::Parbreak => tokens.push("Parbreak".into()),
        SyntaxKind::RawTrimmed => {
            let lines = node.leaf_text().matches('\n').count();
            tokens.push(format!("RawTrimmed {lines}"));
        }
        SyntaxKind::MathAlignPoint => {
            if tokens.last().is_some_and(|last| last == "space") {
                tokens.pop();
            }
            tokens.push("MathAlignPoint".into());
        }
        SyntaxKind::CodeBlock
            if parent == SyntaxKind::Closure && is_single_expr(node) =>
        {
            let code = node.children().filter(|child| child.kind() == SyntaxKind::Code);
            for child in code.flat_map(SyntaxNode::children) {
                walk(child, SyntaxKind::Code, tokens);
            }
        }
        SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem => {
            if tokens.last().is_some_and(|last| last == "space") {
                tokens.pop();
            }
            walk_inner(node, tokens);
            tokens.push("item end".into());
        }
        SyntaxKind::ImportItems => {
            let mut items: Vec<Vec<String>> = node
                .children()
                .map(|child| {
                    let mut item = vec![];
                    walk(child, node.kind(), &mut item);
                    item
                })
                .filter(|item| !item.is_empty())
                .collect();
            items.sort();
            tokens.push("ImportItems {".into());
            tokens.extend(items.into_iter().flatten());
            tokens.push("}".into());
        }
        SyntaxKind::Markup if node.children().len() == 0 => {
            tokens.push("Markup {".into());
            tokens.push("}".into());
        }
        _ if node.children().len() == 0 => {
            tokens.push(format!("{:?} {:?}", node.kind(), node.leaf_text()));
        }
        _ => walk_inner(node, tokens),
    }
}

/// Pushes the tokens of an inner node and its children.
fn walk_inner(node: &SyntaxNode, tokens: &mut Vec<String>) {
    tokens.push(format!("{:?} {{", node.kind()));
    for child in node.children() {
        walk(child, node.kind(), tokens);
    }
    if tokens.last().is_some_and(|last| last == "space")
        && matches!(
            node.kind(),
            SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem
        )
    {
        tokens.pop();
    }
    tokens.push("}".into());
}

/// Whether no space is kept after this token.
fn is_spaceless(token: &str) -> bool {
    token == "space" || token == "MathAlignPoint" || token == "item end"
}

/// Whether a code block holds just one expression, so that its braces only
/// group.
fn is_single_expr(block: &SyntaxNode) -> bool {
    let Some(code) = block.children().find(|child| child.kind() == SyntaxKind::Code)
    else {
        return false;
    };
    let mut exprs = code.children().filter(|child| child.cast::<Expr>().is_some());
    exprs.next().is_some_and(|expr| {
        !matches!(
            expr.kind(),
            SyntaxKind::LetBinding
                | SyntaxKind::SetRule
                | SyntaxKind::ShowRule
                | SyntaxKind::ModuleImport
        )
    }) && exprs.next().is_none()
}

/// The comments among the tokens, in order.
fn comments(tokens: &[String]) -> Vec<&String> {
    tokens.iter().filter(|token| token.starts_with("comment ")).collect()
}

/// The tokens without comments, which the formatter may move past other
/// tokens, as in `a not /**/ in b`.
fn without_comments(tokens: Vec<String>) -> Vec<String> {
    let mut rest: Vec<String> = vec![];
    for token in tokens {
        if token.starts_with("comment ")
            || (token == "space" && rest.last().is_some_and(|last| last == "space"))
        {
            continue;
        }
        rest.push(token);
    }
    rest
}

/// Splits a test file into its tests at the `--- name ---` headers.
fn split_tests(text: &str) -> Vec<(&str, &str)> {
    let mut tests = vec![];
    let mut current: Option<(&str, usize)> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end();
        if let Some(header) =
            trimmed.strip_prefix("--- ").and_then(|h| h.strip_suffix(" ---"))
        {
            if let Some((name, start)) = current {
                tests.push((name, &text[start..offset]));
            }
            current =
                Some((header.split(' ').next().unwrap_or(header), offset + line.len()));
        }
        offset += line.len();
    }
    if let Some((name, start)) = current {
        tests.push((name, &text[start..]));
    }
    tests
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "typ") {
            files.push(path);
        }
    }
}
