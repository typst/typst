//! Converts this fork's syntax extensions: `match` expressions, or-patterns,
//! typed patterns, and `is` type hints.

use typst_syntax::{SyntaxKind, SyntaxNode, ast::*};

use super::{
    Context, Mode, PrettyPrinter,
    layout::{
        flow::FlowItem,
        list::{ListStyle, ListStylist},
    },
    prelude::*,
    style::FoldStyle,
};
use crate::{ext::StrExt, kind::SyntaxKindExt};

impl<'a> PrettyPrinter<'a> {
    /// Converts a match expression: `match x { 0 => "zero", _ => "other" }`.
    ///
    /// The arms form a braced, comma-separated list. Like other lists, it stays on
    /// one line if it fits and the source had no line break before the first arm.
    pub(super) fn convert_match(
        &'a self,
        ctx: Context,
        match_expr: MatchExpr<'a>,
    ) -> ArenaDoc<'a> {
        let node = match_expr.to_untyped();
        let children = node.children().as_slice();
        let brace = children
            .iter()
            .position(|child| child.kind() == SyntaxKind::LeftBrace)
            .unwrap_or(children.len());
        let (head, arms) = children.split_at(brace);

        let head =
            self.convert_flow_like_iter(ctx, head, |ctx, child| match child.cast() {
                Some(expr) => FlowItem::spaced(self.convert_expr(ctx, expr)),
                None => FlowItem::none(),
            });

        // Newlines do not end expressions between the braces.
        let ctx = ctx.with_mode(Mode::CodeCont);
        let arms = ListStylist::new(self)
            .with_fold_style(self.match_fold_style(ctx, arms))
            .keep_linebreak(self.config.blank_lines_upper_bound)
            .process_iterable(ctx, arms.iter(), |ctx, arm| {
                self.convert_match_arm(ctx, arm)
            })
            .print_doc(ListStyle {
                delim: ("{", "}"),
                add_delim_space: true,
                ..Default::default()
            });

        head + self.arena.space() + arms
    }

    /// Like [`Self::get_fold_style_untyped`], but looks for a line break after the
    /// opening brace instead of at the start of the node.
    fn match_fold_style(&self, ctx: Context, arms: &[SyntaxNode]) -> FoldStyle {
        let is_multiline = arms
            .iter()
            .skip(1)
            .take_while(|child| child.kind() != SyntaxKind::MatchArm)
            .any(|child| child.kind().is_space() && child.leaf_text().has_linebreak());
        match (ctx.break_suppressed, is_multiline) {
            (true, true) => FoldStyle::Fit,
            (true, false) => FoldStyle::Always,
            (false, true) => FoldStyle::Never,
            (false, false) => FoldStyle::Fit,
        }
    }

    /// Converts a match arm: `pattern if guard => body`.
    fn convert_match_arm(&'a self, ctx: Context, arm: MatchArm<'a>) -> ArenaDoc<'a> {
        if let Some(res) = self.check_disabled(arm.to_untyped()) {
            return res;
        }
        let mut seen_pattern = false;
        self.convert_flow_like(ctx, arm.to_untyped(), |ctx, child| {
            if child.kind() == SyntaxKind::Arrow {
                FlowItem::spaced(self.arena.text("=>"))
            } else if !seen_pattern && let Some(pattern) = child.cast() {
                seen_pattern = true;
                FlowItem::spaced(self.convert_pattern(ctx, pattern))
            } else if let Some(expr) = child.cast() {
                // guard or body
                FlowItem::spaced(self.convert_expr(ctx, expr))
            } else {
                FlowItem::none()
            }
        })
    }

    /// Converts a pattern with alternatives: `1 | 2 | 3`.
    pub(super) fn convert_or_pattern(
        &'a self,
        ctx: Context,
        or_pattern: OrPattern<'a>,
    ) -> ArenaDoc<'a> {
        self.convert_flow_like(ctx, or_pattern.to_untyped(), |ctx, child| {
            if child.kind() == SyntaxKind::Pipe {
                FlowItem::spaced(self.arena.text("|"))
            } else if let Some(pattern) = child.cast() {
                FlowItem::spaced(self.convert_pattern(ctx, pattern))
            } else {
                FlowItem::none()
            }
        })
    }

    /// Converts a pattern with a type hint: `x is int`.
    pub(super) fn convert_typed_pattern(
        &'a self,
        ctx: Context,
        typed: TypedPattern<'a>,
    ) -> ArenaDoc<'a> {
        self.convert_flow_like(ctx, typed.to_untyped(), |ctx, child| {
            if let Some(hint) = child.cast() {
                FlowItem::spaced(self.convert_type_hint(ctx, hint))
            } else if let Some(pattern) = child.cast() {
                FlowItem::spaced(self.convert_pattern(ctx, pattern))
            } else {
                FlowItem::none()
            }
        })
    }

    /// Converts a type hint: `is int`.
    pub(super) fn convert_type_hint(
        &'a self,
        ctx: Context,
        hint: TypeHint<'a>,
    ) -> ArenaDoc<'a> {
        self.convert_expr_flow(ctx, hint.to_untyped())
    }
}
