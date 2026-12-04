//! The documentation of a module, extracted from its definitions and their doc
//! comments.

use ecow::EcoString;
use typst::World;
use typst::foundations::{
    Array, ClosureParamInfo, Dict, Func, IntoValue, Module, ParamInfo, Pattern, Repr,
    SilentBindingGuard, Value, dict,
};
use typst::syntax::{LinkedNode, Span, SyntaxKind};

use crate::comment::{CommentStyle, DocComment, Example, split_types};

/// The documentation of a module.
#[derive(Debug, Clone)]
pub struct ModuleDocs {
    /// The module's name.
    pub name: EcoString,
    /// The doc comment at the start of the module's file.
    pub docs: Option<DocComment>,
    /// The definitions in the module, in the order they were defined.
    pub items: Vec<ItemDocs>,
}

/// The documentation of a definition in a module.
#[derive(Debug, Clone)]
pub struct ItemDocs {
    /// The name the definition is bound to.
    pub name: EcoString,
    /// The doc comment before the definition.
    pub docs: Option<DocComment>,
    /// What kind of value is defined.
    pub kind: ItemKind,
}

/// What kind of value a definition binds.
#[derive(Debug, Clone)]
pub enum ItemKind {
    /// A function defined in Typst, with its parameters.
    Function(Vec<ParamDocs>),
    /// Any other value.
    Value(Value),
}

/// The documentation of a function defined in Typst.
#[derive(Debug, Clone)]
pub struct FuncDocs {
    /// The doc comment before the function.
    pub docs: Option<DocComment>,
    /// The function's parameters.
    pub params: Vec<ParamDocs>,
}

/// The documentation of a parameter of a function defined in Typst.
#[derive(Debug, Clone)]
pub struct ParamDocs {
    /// The parameter's name. Destructuring parameters and unnamed sinks have
    /// none.
    pub name: Option<EcoString>,
    /// The doc comment before the parameter.
    pub docs: Option<DocComment>,
    /// The types of values the parameter accepts, from its type hint or else
    /// from a `-> type` in its doc comment. Empty if unknown.
    pub types: Vec<EcoString>,
    /// How the parameter is passed.
    pub kind: ParamKind,
}

/// How a parameter is passed.
#[derive(Debug, Clone)]
pub enum ParamKind {
    /// A required positional parameter.
    Positional,
    /// A named parameter with its default value.
    Named(Value),
    /// An argument sink that collects the remaining arguments.
    Variadic,
}

impl ModuleDocs {
    /// All `example` blocks in the module's doc comments.
    pub fn examples(&self) -> impl Iterator<Item = &Example> {
        let items = self.items.iter().flat_map(|item| {
            let params = match &item.kind {
                ItemKind::Function(params) => params.as_slice(),
                ItemKind::Value(_) => &[],
            };
            item.docs
                .iter()
                .chain(params.iter().filter_map(|param| param.docs.as_ref()))
        });
        self.docs.iter().chain(items).flat_map(|docs| &docs.examples)
    }
}

/// Extracts the documentation of an evaluated module.
///
/// Definitions whose names start with an underscore are private and left out.
pub fn describe_module(world: &dyn World, module: &Module) -> ModuleDocs {
    let docs = module
        .file_id()
        .and_then(|id| world.source(id).ok())
        .and_then(|source| DocComment::collect_module(&LinkedNode::new(source.root())));

    let guard = SilentBindingGuard::new(world.library().features.clone());
    let items = module
        .scope()
        .iter()
        .filter(|(name, _)| !name.starts_with('_'))
        .filter_map(|(name, binding)| {
            let value = binding.read(&guard).ok()?;
            Some(describe_item(world, name.clone(), value, binding.span()))
        })
        .collect();

    ModuleDocs {
        name: module.name().cloned().unwrap_or_default(),
        docs,
        items,
    }
}

/// Extracts the documentation of one definition.
fn describe_item(
    world: &dyn World,
    name: EcoString,
    value: &Value,
    span: Span,
) -> ItemDocs {
    if let Value::Func(func) = value
        && let Some(FuncDocs { docs, params }) =
            describe_func(world, func, CommentStyle::Doc)
    {
        return ItemDocs { name, docs, kind: ItemKind::Function(params) };
    }

    let docs = with_node(world, span, |node| {
        let mut binding = node;
        while binding.kind() != SyntaxKind::LetBinding {
            binding = binding.parent()?;
        }
        DocComment::collect(binding, CommentStyle::Doc)
    });
    ItemDocs { name, docs, kind: ItemKind::Value(value.clone()) }
}

/// Extracts the documentation of a function defined in Typst.
///
/// Returns `None` for functions that are not closures, like built-in ones.
pub fn describe_func(
    world: &dyn World,
    func: &Func,
    style: CommentStyle,
) -> Option<FuncDocs> {
    let docs = with_node(world, func.span(), |node| {
        (node.kind() == SyntaxKind::Closure).then(|| {
            let parent = node
                .parent()
                .filter(|parent| parent.kind() == SyntaxKind::LetBinding)?;
            DocComment::collect(parent, style)
        })
    })?;

    let params = func
        .params()
        .filter_map(|param| match param {
            ParamInfo::Closure(param) => {
                Some(describe_param(world, param.v, param.span, style))
            }
            _ => None,
        })
        .collect();

    Some(FuncDocs { docs, params })
}

/// Extracts the documentation of a closure parameter.
pub fn describe_param(
    world: &dyn World,
    info: ClosureParamInfo,
    span: Span,
    style: CommentStyle,
) -> ParamDocs {
    let docs = with_node(world, span, |node| DocComment::collect(node, style));
    let (name, hint, kind) = match info {
        ClosureParamInfo::Pos { name, hint } => (name, hint, ParamKind::Positional),
        ClosureParamInfo::Named { name, default, hint } => {
            (Some(name), hint, ParamKind::Named(default))
        }
        ClosureParamInfo::Sink { name, hint } => (name, hint, ParamKind::Variadic),
    };
    let types = match hint {
        Some(Pattern::Union(alternatives)) => {
            alternatives.iter().map(Repr::repr).collect()
        }
        Some(pattern) => vec![pattern.repr()],
        None => docs.as_ref().map(DocComment::types).unwrap_or_default(),
    };
    ParamDocs { name, docs, types, kind }
}

impl FuncDocs {
    /// The types the function returns, from the `-> type` in its doc comment.
    pub fn returns(&self) -> Vec<EcoString> {
        self.docs.as_ref().map(DocComment::types).unwrap_or_default()
    }

    /// A signature with types for display, like
    /// `sinc(x: int | float) -> float`, or `None` if the function and its
    /// parameters have no known types.
    pub fn signature(&self, name: &str) -> Option<EcoString> {
        let returns = self.returns();
        if returns.is_empty() && self.params.iter().all(|param| param.types.is_empty()) {
            return None;
        }

        let params: Vec<_> = self.params.iter().map(ParamDocs::signature).collect();
        let mut signature = EcoString::new();
        signature.push_str(name);
        signature.push('(');
        signature.push_str(&params.join(", "));
        signature.push(')');
        if !returns.is_empty() {
            signature.push_str(" -> ");
            signature.push_str(&returns.join(" | "));
        }
        Some(signature)
    }
}

impl ParamDocs {
    /// The parameter as written in a signature: `x: int`, `size: length`,
    /// `..args`.
    pub fn signature(&self) -> EcoString {
        let mut out = EcoString::new();
        if matches!(self.kind, ParamKind::Variadic) {
            out.push_str("..");
        }
        out.push_str(self.name.as_deref().unwrap_or("_"));
        if !self.types.is_empty() {
            out.push_str(": ");
            out.push_str(&self.types.join(" | "));
        }
        out
    }
}

/// Finds the syntax node for a span and runs `f` on it.
fn with_node<T>(
    world: &dyn World,
    span: Span,
    f: impl FnOnce(&LinkedNode) -> Option<T>,
) -> Option<T> {
    let source = world.source(span.id()?).ok()?;
    let node = source.find(span)?;
    f(&node)
}

impl IntoValue for ModuleDocs {
    fn into_value(self) -> Value {
        Value::Dict(dict! {
            "name" => self.name,
            "docs" => self.docs.map(|docs| docs.body),
            "items" => self.items.into_iter().map(IntoValue::into_value).collect::<Array>(),
        })
    }
}

impl IntoValue for ItemDocs {
    fn into_value(self) -> Value {
        let (body, ty) = match self.docs {
            Some(docs) => (Some(docs.body), docs.ty),
            None => (None, None),
        };
        let types = ty.as_deref().map(split_types).unwrap_or_default();
        let mut dict = dict! {
            "name" => self.name,
            "docs" => body,
        };
        match self.kind {
            ItemKind::Function(params) => {
                dict.insert("kind".into(), "function".into_value());
                dict.insert(
                    "params".into(),
                    params
                        .into_iter()
                        .map(IntoValue::into_value)
                        .collect::<Array>()
                        .into_value(),
                );
                dict.insert("returns".into(), types.into_value());
            }
            ItemKind::Value(value) => {
                dict.insert("kind".into(), "value".into_value());
                dict.insert("value".into(), value);
                dict.insert("types".into(), types.into_value());
            }
        }
        Value::Dict(dict)
    }
}

impl IntoValue for ParamDocs {
    fn into_value(self) -> Value {
        let mut dict: Dict = dict! {
            "name" => self.name,
            "docs" => self.docs.map(|docs| docs.body),
            "types" => self.types,
            "positional" => !matches!(self.kind, ParamKind::Named(_)),
            "named" => matches!(self.kind, ParamKind::Named(_)),
            "variadic" => matches!(self.kind, ParamKind::Variadic),
            "required" => matches!(self.kind, ParamKind::Positional),
        };
        // The default can be any value, including `none`, so a missing default
        // is a missing key, as in the docs' reflection of native functions.
        if let ParamKind::Named(default) = self.kind {
            dict.insert("default".into(), default);
        }
        Value::Dict(dict)
    }
}
