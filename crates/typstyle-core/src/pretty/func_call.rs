//! Conversion of function calls and their argument lists.

use crate::kind::SyntaxKindExt;
use itertools::Itertools;
use typst_syntax::{SyntaxKind, SyntaxNode, ast::*};

use super::{
    Context, Mode, PrettyPrinter,
    context::AlignMode,
    layout::{
        flow::FlowItem,
        list::{ListStyle, ListStylist},
        plain::PlainStylist,
    },
    prelude::*,
    style::FoldStyle,
    table,
};
use crate::{ext::StrExt, pretty::args};

impl<'a> PrettyPrinter<'a> {
    /// Converts a function call, `callee(args)`.
    ///
    /// Calls with a field-access callee are first tried as dot chains; in
    /// [`Mode::Math`], the arguments use math layout.
    pub(super) fn convert_func_call(
        &'a self,
        ctx: Context,
        func_call: FuncCall<'a>,
    ) -> ArenaDoc<'a> {
        if func_call.callee().to_untyped().kind() == SyntaxKind::FieldAccess
            && let Some(res) = self.try_convert_dot_chain(ctx, func_call.to_untyped())
        {
            return res;
        }
        self.convert_expr(ctx, func_call.callee())
            + if ctx.mode.is_math() {
                self.convert_args_in_math(ctx, func_call.args())
            } else {
                self.convert_args_of_func(ctx, func_call)
            }
    }

    /// Converts a math call, converting its callee verbatim and its args as math args.
    pub(super) fn convert_math_call(
        &'a self,
        ctx: Context,
        math_call: MathCall<'a>,
    ) -> ArenaDoc<'a> {
        self.convert_verbatim(math_call.callee())
            + self.convert_math_args(ctx, math_call.args().to_untyped())
    }

    /// Converts the arguments of a function call.
    ///
    /// Parenthesized arguments go through [`Self::convert_parenthesized_args_of_func`],
    /// which also considers table layout.
    pub(super) fn convert_args_of_func(
        &'a self,
        ctx: Context,
        func_call: FuncCall<'a>,
    ) -> ArenaDoc<'a> {
        self.convert_args(ctx, func_call.args(), |nodes| {
            self.convert_parenthesized_args_of_func(ctx, func_call, nodes)
        })
    }

    /// The most thorough converter for parenthesized args, considering tables.
    fn convert_parenthesized_args_of_func(
        &'a self,
        ctx: Context,
        func_call: FuncCall<'a>,
        paren_nodes: &'a [SyntaxNode],
    ) -> ArenaDoc<'a> {
        if table::is_table(func_call) {
            if let Some(table) = self.try_convert_table(ctx, func_call, paren_nodes) {
                table
            } else {
                self.convert_parenthesized_args_as_list(ctx, paren_nodes)
            }
        } else {
            self.convert_parenthesized_args_normal(ctx, func_call.args(), paren_nodes)
        }
    }

    /// Converts the arguments of a call, split into parenthesized and trailing nodes.
    ///
    /// `parenthesized_nodes_handler` converts the nodes enclosed by the parentheses; an
    /// empty argument list emits `()`, and no parentheses at all emit nothing.
    pub(super) fn convert_args(
        &'a self,
        ctx: Context,
        args: Args<'a>,
        parenthesized_nodes_handler: impl FnOnce(&'a [SyntaxNode]) -> ArenaDoc<'a>,
    ) -> ArenaDoc<'a> {
        let (paren_nodes, trailing_nodes) = args::split_paren_args(args);

        // 1) parenthesized args (if any)
        let paren_doc = match paren_nodes {
            [] | [_] => self.arena.nil(),    // no parentheses at all
            [_, _] => self.arena.text("()"), // exactly `(` `)` → emit "()"
            [_, inner @ .., _] => parenthesized_nodes_handler(inner), // at least one element between the parens
        };

        // 2) trailing content args (whatever comes after `)`)
        let trailing_doc = self.convert_trailing_content_args(ctx, trailing_nodes);

        paren_doc + trailing_doc
    }

    /// Handle additional content blocks
    fn convert_trailing_content_args(
        &'a self,
        ctx: Context,
        nodes: &'a [SyntaxNode],
    ) -> ArenaDoc<'a> {
        self.arena.concat(
            nodes
                .iter()
                .filter_map(SyntaxNode::cast)
                .map(|arg| self.convert_content_block(ctx, arg)),
        )
    }

    /// Converts parenthesized arguments as a comma-separated list.
    ///
    /// The fold style is refined by [`suggest_fold_style_for_args`]; empty argument
    /// lists always fold.
    pub(super) fn convert_parenthesized_args_normal(
        &'a self,
        ctx: Context,
        args: Args<'a>,
        paren_nodes: &'a [SyntaxNode],
    ) -> ArenaDoc<'a> {
        let ctx = ctx.with_mode(Mode::CodeCont);

        let pargs = paren_nodes.iter().filter_map(SyntaxNode::cast).collect_vec();

        let fold_style = match self.get_fold_style(ctx, args) {
            _ if pargs.is_empty() => FoldStyle::Always,
            FoldStyle::Always => FoldStyle::Always,
            _ if ctx.break_suppressed && pargs.len() == 1 => FoldStyle::Always,
            _ if ctx.break_suppressed => {
                suggest_fold_style_for_args(&pargs, FoldStyle::Fit)
            }
            fold_style => suggest_fold_style_for_args(&pargs, fold_style),
        };

        ListStylist::new(self)
            .keep_linebreak(self.config.blank_lines_upper_bound)
            .with_fold_style(fold_style)
            .process_iterable_impl(ctx, paren_nodes.iter(), |ctx, child| {
                // We should ignore additional args here.
                child.cast().map(|arg| self.convert_arg(ctx, arg))
            })
            .print_doc(ListStyle { ..Default::default() })
    }

    /// Converts parenthesized arguments as a plain, indented list via [`PlainStylist`].
    fn convert_parenthesized_args_as_list(
        &'a self,
        ctx: Context,
        paren_nodes: &'a [SyntaxNode],
    ) -> ArenaDoc<'a> {
        let ctx = ctx.with_mode(Mode::CodeCont);

        let inner = PlainStylist::new(self)
            .process_iterable(ctx, paren_nodes.iter(), |ctx, child| {
                self.convert_arg(ctx, child)
            })
            .print_doc();
        self.indent(inner).parens()
    }

    /// Args in math do not have trailing content args.
    fn convert_args_in_math(&'a self, ctx: Context, args: Args<'a>) -> ArenaDoc<'a> {
        self.convert_math_args(ctx, args.to_untyped())
    }

    /// Converts the children of a math argument list.
    ///
    /// Spaces between the arguments and punctuation stay as they are: for a
    /// callee that is not a function, they are part of the resulting content.
    /// The list is block-indented when the source spans multiple lines, which
    /// replaces the spaces inside the parentheses.
    fn convert_math_args(&'a self, ctx: Context, args: &'a SyntaxNode) -> ArenaDoc<'a> {
        let multiline = self.attr_store.is_multiline(args);
        let mut children = args.children().as_slice();
        if let [open, rest @ ..] = children
            && open.kind() == SyntaxKind::LeftParen
        {
            children = rest;
        }
        if let [rest @ .., close] = children
            && close.kind() == SyntaxKind::RightParen
        {
            children = rest;
        }
        // Empty arguments, as in `mat(;)`, are reparsed wherever they belong.
        let mut children = children
            .iter()
            .filter(|child| {
                !(multiline && child.kind() == SyntaxKind::Math && child.is_empty())
            })
            .collect_vec();
        // The flow puts its own space before a line comment.
        let mut i = 0;
        while i + 1 < children.len() {
            if children[i].kind() == SyntaxKind::SpaceNoNewline
                && children[i + 1].kind() == SyntaxKind::LineComment
            {
                children.remove(i);
            } else {
                i += 1;
            }
        }
        if multiline {
            while children.first().is_some_and(|child| child.kind().is_space()) {
                children.remove(0);
            }
            while children.last().is_some_and(|child| child.kind().is_space()) {
                children.pop();
            }
        }

        let mut peek_linebreak = false;
        let inner = self.convert_flow_like_iter(ctx, children, |ctx, child| {
            let at_linebreak = std::mem::take(&mut peek_linebreak);
            match child.kind() {
                SyntaxKind::Comma => FlowItem::tight(self.arena.text(",")),
                SyntaxKind::Semicolon => FlowItem::tight(self.arena.text(";")),
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {
                    if child.leaf_text().has_linebreak() {
                        peek_linebreak = true;
                        FlowItem::tight(self.arena.hard_line())
                    } else {
                        FlowItem::tight(self.arena.space())
                    }
                }
                _ => {
                    if let Some(arg) = child.cast::<Arg>() {
                        let ctx = ctx.aligned(
                            if at_linebreak
                                || arg.to_untyped().kind() == SyntaxKind::MathDelimited
                            {
                                AlignMode::Inner
                            } else {
                                AlignMode::Never
                            },
                        );
                        FlowItem::tight(self.convert_arg(ctx, arg))
                    } else {
                        FlowItem::none()
                    }
                }
            }
        });
        if multiline { self.block_indent(inner).group().parens() } else { inner.parens() }
    }
}

/// Suggests a folding style (`FoldStyle`) for parenthesized function-call arguments
/// based on their structure and content.
///
/// Rules (ordered):
/// 1. **Empty argument list:**
///    - -> `FoldStyle::Always`
/// 2. **Single combinable argument:**
///    - The only argument is a function call -> `FoldStyle::Compact`
///    - Otherwise -> `FoldStyle::Always`
/// 3. **Multiple arguments without multiline flavor, combinable last argument:**
///    - The last argument is "combinable" (e.g., nested call, array, dictionary, or parenthesized group),
///      and all preceding arguments are simple (not blocks),
///      and the last argument must not be an array (or dictionary) if any previous argument is also an array (or dictionary)
///      -> `FoldStyle::Compact`
/// 4. **Otherwise:**
///    - -> the original fold style
///
/// # Parameters
/// - `pargs`: A slice of parenthesized arguments to analyze.
/// - `hint`: The fallback fold style to use if no rule matches.
///
/// # Returns
/// - The suggested `FoldStyle`
fn suggest_fold_style_for_args(pargs: &[Arg], hint: FoldStyle) -> FoldStyle {
    let Some((&last, initials)) = pargs.split_last() else {
        return FoldStyle::Always; // This should have been covered by call site.
    };
    let last_expr = args::unwrap_expr_deep(last);

    if !args::is_combinable(last_expr) {
        return hint;
    }

    // If there’s only one argument and it’s a code block, always fold.
    // Otherwise, respect its flavor.
    if initials.is_empty() {
        return if matches!(last_expr, Expr::CodeBlock(_)) {
            FoldStyle::Always
        } else if hint == FoldStyle::Never {
            FoldStyle::Never
        } else {
            FoldStyle::Compact
        };
    }
    if hint == FoldStyle::Never {
        return hint;
    }

    let last_expr_kind = last_expr.to_untyped().kind();
    if initials.iter().any(|&arg| {
        // returns true if bad
        let expr = args::unwrap_expr_deep(arg);
        match expr {
            expr if args::is_blocky(expr) => true,
            _ if expr.to_untyped().kind() != last_expr_kind => false,
            Expr::Array(array) if array.items().next().is_some() => true,
            Expr::Dict(dict) if dict.items().next().is_some() => true,
            _ => false,
        }
    }) {
        return hint;
    }

    FoldStyle::Compact
}
