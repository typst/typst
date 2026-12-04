use std::ops::Range;

use rustc_hash::FxHashMap;
use typst_syntax::{DiagSpan, DiagSpanKind, FileId, LinkedNode, Source, SyntaxKind};

use crate::{Lint, walk};

/// The comment prefix that silences rules.
const MARKER: &str = "lint-allow:";

/// Drops the lints that a `// lint-allow: <ids>` comment silences and orders
/// the rest by file and position.
///
/// A comment alone on its line applies to the next line. A comment after code
/// applies to its own line.
pub fn apply(lints: Vec<Lint>, sources: &[Source]) -> Vec<Lint> {
    let mut allowed: FxHashMap<FileId, Vec<(usize, &str)>> = FxHashMap::default();
    let mut kept = vec![];

    for lint in lints {
        let Some((index, range)) = locate(lint.diagnostic.span, sources) else {
            kept.push((usize::MAX, 0, lint));
            continue;
        };
        let source = &sources[index];
        let allowed = allowed.entry(source.id()).or_insert_with(|| allowances(source));
        let line = source.lines().byte_to_line(range.start);
        if !allowed.iter().any(|&(l, id)| Some(l) == line && id == lint.rule.id) {
            kept.push((index, range.start, lint));
        }
    }

    kept.sort_by_key(|&(index, start, _)| (index, start));
    kept.into_iter().map(|(_, _, lint)| lint).collect()
}

/// Finds the source a span points into and the byte range it covers.
fn locate(span: DiagSpan, sources: &[Source]) -> Option<(usize, Range<usize>)> {
    let index = sources.iter().position(|source| Some(source.id()) == span.id())?;
    let range = match span.get() {
        DiagSpanKind::Number { num, sub_range, .. } => {
            sources[index].range(num, sub_range)?
        }
        DiagSpanKind::Range { range, .. } => range,
        DiagSpanKind::Detached => return None,
    };
    Some((index, range))
}

/// Collects the lines that `lint-allow` comments apply to, with the rule ids
/// they silence there.
fn allowances(source: &Source) -> Vec<(usize, &str)> {
    let text = source.text();
    let lines = source.lines();
    let mut allowed = vec![];
    walk(&LinkedNode::new(source.root()), &mut |node| {
        if node.kind() != SyntaxKind::LineComment {
            return;
        }
        let start = node.offset();
        let comment = &text[node.range()];
        let Some(ids) = comment
            .strip_prefix("//")
            .and_then(|rest| rest.trim_start().strip_prefix(MARKER))
        else {
            return;
        };
        let Some(line) = lines.byte_to_line(start) else { return };
        let line_start = lines.line_to_byte(line).unwrap_or(start);
        let alone = text[line_start..start].trim().is_empty();
        let target = if alone { line + 1 } else { line };
        allowed.extend(ids.split(',').map(|id| (target, id.trim())));
    });
    allowed
}
