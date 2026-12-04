//! Resolves the names in one file to the definitions in that file.

use ecow::EcoString;
use typst_syntax::ast::AstNode;
use typst_syntax::{Span, SyntaxNode, ast};

/// What kind of definition introduced a name.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Kind {
    /// A `let` binding.
    Let,
    /// An imported module or item.
    Import,
    /// A parameter, loop variable, match binding, or a closure's own name.
    Other,
}

/// A name defined in the file.
#[derive(Debug, Clone)]
pub struct Definition {
    pub name: EcoString,
    pub span: Span,
    pub kind: Kind,
    used: bool,
}

/// What resolving a file's names found.
#[derive(Debug, Default)]
pub struct Resolution {
    /// Definitions that nothing refers to. Top-level definitions are only
    /// included for the entry point, as other files may import them.
    pub unused: Vec<Definition>,
    /// Identifiers in math that no definition in the file provides.
    pub free_math: Vec<(EcoString, Span)>,
}

/// Resolves the names in a file.
pub fn resolve(root: &SyntaxNode, is_main: bool) -> Resolution {
    let mut resolver = Resolver {
        scopes: vec![vec![]],
        resolution: Resolution::default(),
    };
    resolver.visit(root);
    let top = resolver.scopes.pop().unwrap_or_default();
    if is_main {
        resolver
            .resolution
            .unused
            .extend(top.into_iter().filter(|def| !def.used));
    }
    resolver.resolution
}

/// Walks a syntax tree like the compiler evaluates it, tracking scopes.
///
/// This mirrors the compiler's capture analysis for closures.
struct Resolver {
    scopes: Vec<Vec<Definition>>,
    resolution: Resolution,
}

impl Resolver {
    fn visit(&mut self, node: &SyntaxNode) {
        match node.cast() {
            Some(ast::Expr::Ident(ident)) => {
                self.refer(ident.get());
            }
            Some(ast::Expr::MathIdent(ident)) => {
                if !self.refer(ident.get()) {
                    self.resolution.free_math.push((ident.get().clone(), ident.span()));
                }
            }

            Some(ast::Expr::CodeBlock(_) | ast::Expr::ContentBlock(_)) => {
                self.enter();
                for child in node.children() {
                    self.visit(child);
                }
                self.exit();
            }

            Some(ast::Expr::FieldAccess(access)) => {
                self.visit(access.target().to_untyped());
            }
            Some(ast::Expr::MathFieldAccess(access)) => {
                self.visit(access.target().to_untyped());
            }

            Some(ast::Expr::Closure(closure)) => {
                for param in closure.params().children() {
                    if let Some(hint) = param.hint() {
                        self.visit(hint.to_untyped());
                    }
                    if let ast::Param::Named(named) = param {
                        self.visit(named.expr().to_untyped());
                    }
                }

                self.enter();
                if let Some(name) = closure.name() {
                    self.define(name, Kind::Other);
                }
                for param in closure.params().children() {
                    match param {
                        ast::Param::Pos(pattern) => self.define_all(pattern, Kind::Other),
                        ast::Param::Named(named) => {
                            self.define(named.name(), Kind::Other);
                        }
                        ast::Param::Spread(spread) => {
                            if let Some(ident) = spread.sink_ident() {
                                self.define(ident, Kind::Other);
                            }
                        }
                    }
                }
                self.visit(closure.body().to_untyped());
                self.exit();
            }

            Some(ast::Expr::LetBinding(binding)) => {
                if let Some(init) = binding.init() {
                    self.visit(init.to_untyped());
                }
                if let ast::LetBindingKind::Normal(pattern) = binding.kind() {
                    self.visit_hints(pattern);
                }
                for ident in binding.kind().bindings() {
                    self.define(ident, Kind::Let);
                }
            }

            Some(ast::Expr::ForLoop(each)) => {
                self.visit(each.iterable().to_untyped());
                self.enter();
                self.define_all(each.pattern(), Kind::Other);
                self.visit(each.body().to_untyped());
                self.exit();
            }

            Some(ast::Expr::Match(expr)) => {
                self.visit(expr.scrutinee().to_untyped());
                for arm in expr.arms() {
                    self.visit_hints(arm.pattern());
                    self.enter();
                    self.define_all(arm.pattern(), Kind::Other);
                    if let Some(guard) = arm.guard() {
                        self.visit(guard.to_untyped());
                    }
                    self.visit(arm.body().to_untyped());
                    self.exit();
                }
            }

            Some(ast::Expr::ModuleImport(import)) => {
                let source = import.source();
                self.visit(source.to_untyped());
                if let Some(name) = import.new_name() {
                    self.define(name, Kind::Import);
                }
                match import.imports() {
                    Some(ast::Imports::Items(items)) => {
                        for item in items.iter() {
                            self.define(item.bound_name(), Kind::Import);
                        }
                    }
                    Some(ast::Imports::Wildcard) => {}
                    None => {
                        // A bare identifier import has no effect, which the
                        // compiler already reports.
                        if import.new_name().is_none()
                            && !matches!(source, ast::Expr::Ident(_))
                            && let Ok(name) = import.bare_name()
                        {
                            self.push(name, source.span(), Kind::Import);
                        }
                    }
                }
            }

            _ => {
                // The name part of a named pair is not a reference.
                if let Some(named) = node.cast::<ast::Named>() {
                    self.visit(named.expr().to_untyped());
                    return;
                }
                for child in node.children() {
                    self.visit(child);
                }
            }
        }
    }

    /// Visits the type hints in a pattern, which are evaluated before its
    /// bindings are defined.
    fn visit_hints(&mut self, pattern: ast::Pattern) {
        match pattern {
            ast::Pattern::Typed(typed) => {
                self.visit(typed.hint().to_untyped());
                self.visit_hints(typed.pattern());
            }
            ast::Pattern::Parenthesized(parenthesized) => {
                self.visit_hints(parenthesized.pattern());
            }
            ast::Pattern::Destructuring(destructuring) => {
                for item in destructuring.items() {
                    match item {
                        ast::DestructuringItem::Pattern(pattern) => {
                            self.visit_hints(pattern);
                        }
                        ast::DestructuringItem::Named(named) => {
                            self.visit_hints(named.pattern());
                        }
                        ast::DestructuringItem::Spread(_) => {}
                    }
                }
            }
            ast::Pattern::Or(or) => {
                for alternative in or.alternatives() {
                    self.visit_hints(alternative);
                }
            }
            ast::Pattern::Normal(_) | ast::Pattern::Placeholder(_) => {}
        }
    }

    fn enter(&mut self) {
        self.scopes.push(vec![]);
    }

    fn exit(&mut self) {
        if let Some(scope) = self.scopes.pop() {
            self.resolution
                .unused
                .extend(scope.into_iter().filter(|def| !def.used));
        }
    }

    fn define_all(&mut self, pattern: ast::Pattern, kind: Kind) {
        for ident in pattern.bindings() {
            self.define(ident, kind);
        }
    }

    fn define(&mut self, ident: ast::Ident, kind: Kind) {
        self.push(ident.get().clone(), ident.span(), kind);
    }

    fn push(&mut self, name: EcoString, span: Span, kind: Kind) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(Definition { name, span, kind, used: false });
        }
    }

    /// Marks the innermost definition of a name as used. Returns whether
    /// there is one.
    fn refer(&mut self, name: &str) -> bool {
        let found = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.iter_mut().rev().find(|def| def.name == name));
        match found {
            Some(def) => {
                def.used = true;
                true
            }
            None => false,
        }
    }
}
