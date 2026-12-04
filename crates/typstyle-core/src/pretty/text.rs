//! Converts plain text, spaces, and paragraph breaks.

use typst_syntax::{SyntaxNode, ast::*};

use super::{Context, PrettyPrinter, prelude::*};
use crate::ext::StrExt;

impl<'a> PrettyPrinter<'a> {
    /// Converts a text token, which only consists of words joined by single spaces.
    pub(super) fn convert_text(&'a self, text: Text<'a>) -> ArenaDoc<'a> {
        // `Text` only consists of words joined by single spaces
        self.convert_literal(text.get())
    }

    /// Converts a text token in a wrapping mode, breaking between words as needed.
    pub(super) fn convert_text_wrapped(&'a self, text: Text<'a>) -> ArenaDoc<'a> {
        // For sentence-per-line mode, we need to handle it at the markup level,
        // not at individual text nodes. So just use regular wrapping here.
        wrap_text(&self.arena, text.get())
    }

    /// Converts a space, collapsing it according to the current [`super::Mode`].
    pub(super) fn convert_space(
        &'a self,
        ctx: Context,
        space: Space<'a>,
    ) -> ArenaDoc<'a> {
        self.convert_space_untyped(ctx, space.to_untyped())
    }

    /// Untyped counterpart of [`Self::convert_space`].
    ///
    /// A source line break stays a hard line; otherwise, spaces in markup are preserved
    /// or collapsed depending on [`crate::Config::collapse_markup_spaces`], and code
    /// spaces always collapse.
    pub(super) fn convert_space_untyped(
        &'a self,
        ctx: Context,
        node: &'a SyntaxNode,
    ) -> ArenaDoc<'a> {
        if node.leaf_text().has_linebreak() {
            self.arena.hard_line()
        } else if ctx.mode.is_markup() && !self.config.collapse_markup_spaces {
            self.arena.text(node.leaf_text().as_str())
        } else {
            self.arena.space()
        }
    }

    /// Converts a paragraph break, preserving the number of blank lines it spans.
    pub(super) fn convert_parbreak(&'a self, parbreak: Parbreak) -> ArenaDoc<'a> {
        let newline_count = parbreak.to_untyped().leaf_text().count_linebreaks();
        self.arena.hard_line().repeat(newline_count)
    }
}

/// Wraps `text` into a `ArenaDoc`, using `softline()` between words,
/// except before tokens that can be parsed as enum markers, where we use a hard space.
///
/// See: <https://github.com/typst/typst/blob/8ace67d942a4b8c6b9d95b73b3a39f5d0259c7b2/crates/typst-syntax/src/lexer.rs#L479-L488>
pub(super) fn wrap_text<'a>(arena: &'a Arena<'a>, text: &'a str) -> ArenaDoc<'a> {
    let mut tokens = text.split_ascii_whitespace();
    // start with first token (or nil() if empty)
    let mut doc = if let Some(first) = tokens.next() {
        arena.text(first)
    } else {
        return arena.nil();
    };

    // fold over the rest
    doc = tokens.fold(doc, |doc, token| {
        let sep = if is_enum_marker(token) { arena.space() } else { arena.softline() };
        doc + sep + arena.text(token)
    });

    // preserve a trailing space as a final softline
    // special case when a link follows the text
    if text.ends_with(' ') {
        doc += arena.softline();
    }

    doc
}

/// Returns `true` if `token` is one or more ASCII digits that parse as a `u64`, followed by a dot.
/// Examples: "1.", "42.",
pub(super) fn is_enum_marker(token: &str) -> bool {
    // Check and strip trailing dot
    if let Some(stripped) = token.strip_suffix('.') {
        // Attempt to parse the digits as a `u64`, like the Typst lexer does.
        // `usize` would reject large markers on 32-bit targets.
        return stripped.parse::<u64>().is_ok();
    }
    false
}

#[cfg(test)]
mod tests {
    use insta::assert_snapshot;

    use super::*;

    #[test]
    fn enum_marker_glues() {
        let text =
            "a. 1. 01. 18446744073709551615. 18446744073709551616. 18446744073709551617.";

        let arena = Arena::new();
        let doc = wrap_text(&arena, text);

        assert_snapshot!(doc.print(0).to_string(), @"
        a. 1. 01. 18446744073709551615.
        18446744073709551616.
        18446744073709551617.
        ");
    }
}
