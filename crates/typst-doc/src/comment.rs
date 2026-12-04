//! Doc comments: the `///` lines directly before a definition or parameter.
//!
//! The syntax follows the conventions of the `tidy` package. The body is Typst
//! markup, a final `-> type` names the return type of a function or the
//! accepted type of a parameter, and code blocks with the `example` language
//! show code together with its output.
//!
//! ```typ
//! /// Computes the cardinal sine.
//! ///
//! /// ```example
//! /// #sinc(0)
//! /// ```
//! /// -> float
//! #let sinc(
//!   /// The argument. -> int | float
//!   x,
//! ) = if x == 0 { 1.0 } else { calc.sin(x) / x }
//! ```

use std::ops::Range;

use ecow::EcoString;
use typst::syntax::{FileId, LinkedNode, SyntaxKind, ast};

/// Which comments before a definition count as its documentation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CommentStyle {
    /// Only `///` line comments. Used by the documentation generator, so that
    /// ordinary comments in front of a definition stay private.
    Doc,
    /// Any line or block comment. Used by the IDE, which shows whatever is
    /// there on a best-effort basis.
    Any,
}

/// A parsed doc comment.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DocComment {
    /// The description as Typst markup, without the trailing type.
    pub body: EcoString,
    /// The type after a trailing `->`. For a function, this is its return
    /// type. For a parameter, it is the type of values it accepts.
    pub ty: Option<EcoString>,
    /// The `example` code blocks in the body, in order.
    pub examples: Vec<Example>,
}

impl DocComment {
    /// Collects and parses the doc comment directly before a node.
    ///
    /// Spaces, single newlines and a `#` may stand between the comment and
    /// the node. A blank line ends the comment.
    pub fn collect(node: &LinkedNode, style: CommentStyle) -> Option<Self> {
        let mut lines = Vec::new();
        let mut current = node.clone();
        while let Some(prev) = current.prev_sibling_with_trivia() {
            match prev.kind() {
                SyntaxKind::LineComment => {
                    let comment = prev.get().cast::<ast::LineComment>()?;
                    let start = prev.offset() + 2;
                    match comment.text().strip_prefix('/') {
                        Some(text) => lines.push(Line::new(text, start + 1)),
                        None if style == CommentStyle::Any => {
                            lines.push(Line::new(comment.text(), start));
                        }
                        None => break,
                    }
                }
                SyntaxKind::BlockComment if style == CommentStyle::Any => {
                    let comment = prev.get().cast::<ast::BlockComment>()?;
                    let mut start = prev.offset() + 2;
                    let mut block = Vec::new();
                    for text in comment.text().split('\n') {
                        block.push(Line::new(text, start));
                        start += text.len() + 1;
                    }
                    lines.extend(block.into_iter().rev());
                }
                SyntaxKind::SpaceWithNewline if is_blank_line(prev.leaf_text()) => break,
                SyntaxKind::SpaceNoNewline
                | SyntaxKind::SpaceWithNewline
                | SyntaxKind::Hash => {}
                _ => break,
            }
            current = prev;
        }

        if lines.is_empty() {
            return None;
        }

        lines.reverse();
        Some(Self::parse(lines, node.span().id()))
    }

    /// Collects the doc comment at the start of a file that describes the
    /// whole module.
    ///
    /// It must be written with `///` and be separated from the first
    /// definition by a blank line. Otherwise, it documents that definition.
    pub fn collect_module(root: &LinkedNode) -> Option<Self> {
        let mut lines = Vec::new();
        for child in root.children() {
            match child.kind() {
                SyntaxKind::LineComment => {
                    let comment = child.get().cast::<ast::LineComment>()?;
                    let text = comment.text().strip_prefix('/')?;
                    lines.push(Line::new(text, child.offset() + 3));
                }
                SyntaxKind::Parbreak => break,
                SyntaxKind::SpaceWithNewline if is_blank_line(child.leaf_text()) => break,
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                _ => return None,
            }
        }
        (!lines.is_empty()).then(|| Self::parse(lines, root.span().id()))
    }

    /// Parses the lines of a doc comment, without the comment markers, from
    /// the file with the given id.
    fn parse(mut lines: Vec<Line>, file: Option<FileId>) -> Self {
        trim_trailing_blank(&mut lines);
        let ty = lines.last_mut().and_then(Line::split_type);
        trim_trailing_blank(&mut lines);

        let mut body = EcoString::new();
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                body.push('\n');
            }
            body.push_str(line.text);
        }

        Self { body, ty, examples: find_examples(&lines, file) }
    }

    /// The type after `->`, split into its alternatives: `int` and `float`
    /// for `-> int | float`.
    pub fn types(&self) -> Vec<EcoString> {
        self.ty.as_deref().map(split_types).unwrap_or_default()
    }
}

/// An `example` code block in a doc comment.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Example {
    /// The Typst markup in the block.
    pub code: EcoString,
    /// The file that contains the doc comment.
    pub file: Option<FileId>,
    /// The ranges in the source file whose concatenation is `code`, one per
    /// line. Use them to map diagnostics in the example back to the comment.
    pub segments: Vec<Range<usize>>,
}

/// One line of a doc comment.
#[derive(Debug, Clone)]
struct Line<'a> {
    /// The text after the comment marker and up to one space.
    text: &'a str,
    /// The byte offset of `text` in the source file.
    start: usize,
}

impl<'a> Line<'a> {
    fn new(text: &'a str, start: usize) -> Self {
        match text.strip_prefix(' ') {
            Some(text) => Self { text, start: start + 1 },
            None => Self { text, start },
        }
    }

    fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// Removes a trailing `-> type` from the line and returns the type.
    ///
    /// A line that starts with `->` always holds a type. At the end of a line
    /// with other text, as in `The argument. -> int`, the arrow must follow a
    /// space and be followed by type names, so that an arrow in prose stays.
    fn split_type(&mut self) -> Option<EcoString> {
        if let Some(ty) = self.text.trim_start().strip_prefix("->") {
            self.text = "";
            return Some(ty.trim().into());
        }

        let (before, ty) = self.text.rsplit_once(" ->")?;
        let ty = ty.trim();
        if !is_type_list(ty) {
            return None;
        }
        self.text = before.trim_end();
        Some(ty.into())
    }
}

fn trim_trailing_blank(lines: &mut Vec<Line>) {
    while lines.last().is_some_and(Line::is_blank) {
        lines.pop();
    }
}

/// Whether a space holds a blank line.
fn is_blank_line(space: &str) -> bool {
    space.matches('\n').count() >= 2
}

/// Whether the text looks like type names joined by `|`: `int | "auto"`.
fn is_type_list(text: &str) -> bool {
    split_types(text).iter().all(|name| {
        let quoted = name.len() >= 2 && name.starts_with('"') && name.ends_with('"');
        let ident = name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'));
        !name.is_empty() && (quoted || ident)
    })
}

/// Splits `int | float` into its alternatives.
pub(crate) fn split_types(text: &str) -> Vec<EcoString> {
    text.split('|').map(|name| name.trim().into()).collect()
}

/// Finds the fenced code blocks with the `example` language.
fn find_examples(lines: &[Line], file: Option<FileId>) -> Vec<Example> {
    let mut examples = Vec::new();
    let mut iter = lines.iter();
    while let Some(line) = iter.next() {
        let trimmed = line.text.trim();
        let fence_len = trimmed.chars().take_while(|&c| c == '`').count();
        if fence_len < 3 || trimmed[fence_len..].trim() != "example" {
            continue;
        }

        let fence = &trimmed[..fence_len];
        let mut code = EcoString::new();
        let mut segments: Vec<Range<usize>> = Vec::new();
        for line in iter.by_ref() {
            if line.text.trim() == fence {
                break;
            }
            // Include the newline that ends the previous line.
            if let Some(last) = segments.last_mut() {
                code.push('\n');
                last.end += 1;
            }
            code.push_str(line.text);
            segments.push(line.start..line.start + line.text.len());
        }
        examples.push(Example { code, file, segments });
    }
    examples
}

#[cfg(test)]
mod tests {
    use typst::syntax::{LinkedNode, SyntaxKind, parse};

    use super::{CommentStyle, DocComment};

    /// Collects the doc comment before the first node of the given kind.
    fn collect(text: &str, kind: SyntaxKind, style: CommentStyle) -> Option<DocComment> {
        let source = parse(text);
        let root = LinkedNode::new(&source);
        let node = find(&root, kind).expect("node not found");
        DocComment::collect(&node, style)
    }

    fn find<'a>(node: &LinkedNode<'a>, kind: SyntaxKind) -> Option<LinkedNode<'a>> {
        if node.kind() == kind {
            return Some(node.clone());
        }
        node.children().find_map(|child| find(&child, kind))
    }

    #[test]
    fn test_body_and_return_type() {
        let docs = collect(
            "/// Computes *things*.\n///\n/// More.\n/// -> float\n#let f(x) = x",
            SyntaxKind::LetBinding,
            CommentStyle::Doc,
        )
        .unwrap();
        assert_eq!(docs.body, "Computes *things*.\n\nMore.");
        assert_eq!(docs.ty.as_deref(), Some("float"));
    }

    #[test]
    fn test_inline_param_type() {
        let source = "#let f(\n  /// The argument. -> int | \"auto\"\n  x,\n) = x";
        let source = parse(source);
        let root = LinkedNode::new(&source);
        let params = find(&root, SyntaxKind::Params).unwrap();
        let x = params.children().find(|c| c.kind() == SyntaxKind::Ident).unwrap();
        let docs = DocComment::collect(&x, CommentStyle::Doc).unwrap();
        assert_eq!(docs.body, "The argument.");
        assert_eq!(docs.types(), ["int", "\"auto\""]);
    }

    #[test]
    fn test_arrow_in_prose_stays() {
        let docs = collect(
            "/// Maps a -> b, then c.\n#let f(x) = x",
            SyntaxKind::LetBinding,
            CommentStyle::Doc,
        )
        .unwrap();
        assert_eq!(docs.body, "Maps a -> b, then c.");
        assert_eq!(docs.ty, None);
    }

    #[test]
    fn test_style() {
        let text = "// Plain.\n#let f(x) = x";
        assert_eq!(collect(text, SyntaxKind::LetBinding, CommentStyle::Doc), None);
        let docs = collect(text, SyntaxKind::LetBinding, CommentStyle::Any).unwrap();
        assert_eq!(docs.body, "Plain.");

        let text = "/* Block\n   comment. */\n#let f(x) = x";
        let docs = collect(text, SyntaxKind::LetBinding, CommentStyle::Any).unwrap();
        assert_eq!(docs.body, "Block\n  comment. ");
    }

    #[test]
    fn test_blank_line_ends_comment() {
        let text = "#{\n  /// Detached.\n\n  let f(x) = x\n}";
        assert_eq!(collect(text, SyntaxKind::LetBinding, CommentStyle::Doc), None);
    }

    #[test]
    fn test_examples_map_to_source() {
        let text =
            "/// Intro.\n/// ```example\n/// #f(1)\n/// #f(2)\n/// ```\n#let f(x) = x";
        let docs = collect(text, SyntaxKind::LetBinding, CommentStyle::Doc).unwrap();
        let [example] = docs.examples.as_slice() else { panic!() };
        assert_eq!(example.code, "#f(1)\n#f(2)");
        let mapped: String =
            example.segments.iter().map(|range| &text[range.clone()]).collect();
        assert_eq!(mapped, example.code);
    }

    #[test]
    fn test_module_docs() {
        let text = "/// A package.\n\n/// A function.\n#let f(x) = x";
        let source = parse(text);
        let root = LinkedNode::new(&source);
        let docs = DocComment::collect_module(&root).unwrap();
        assert_eq!(docs.body, "A package.");

        let source = parse("/// A function.\n#let f(x) = x");
        assert_eq!(DocComment::collect_module(&LinkedNode::new(&source)), None);
    }
}
