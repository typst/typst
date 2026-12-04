#[doc(inline)]
pub use typst_macros::func;
use typst_syntax::ast::AstNode;

use std::fmt::{self, Debug, Formatter};
use std::sync::{Arc, LazyLock};

use comemo::{Tracked, TrackedMut};
use ecow::{EcoString, eco_format};
use either::Either;
use typst_syntax::{Span, Spanned, SyntaxNode, ast};
use typst_utils::{DefSite, LazyHash, Static, singleton};

use crate::diag::{
    At, HintedStrResult, SourceResult, StrResult, Trace, Tracepoint, bail,
};
use crate::engine::Engine;
use crate::foundations::{
    Args, BindingAccess, BindingGuard, Bytes, CastInfo, Content, Context, Element,
    FromValue, IntoArgs, Pattern, PluginFunc, Repr, Scope, Selector, Since, Type, Value,
    cast, scope, ty,
};

/// A mapping from argument values to a return value.
///
/// You can call a function by writing a comma-separated list of function
/// _arguments_ enclosed in parentheses directly after the function name.
/// Additionally, you can pass any number of trailing content block arguments to
/// a function _after_ the normal argument list. If the normal argument list
/// would become empty, it can be omitted. Typst supports positional and named
/// arguments. The former are identified by position and type, while the latter
/// are written as `name: value`.
///
/// Within math mode, function calls have special behaviour. See the
/// @math[math documentation] for more details.
///
/// = Example <example>
/// ```example
/// // Call a function.
/// #list([A], [B])
///
/// // Named arguments and trailing
/// // content blocks.
/// #enum(start: 2)[A][B]
///
/// // Version without parentheses.
/// #list[A][B]
/// ```
///
/// Functions are a fundamental building block of Typst. Typst provides
/// functions for a variety of typesetting tasks. Moreover, the markup you write
/// is backed by functions and all styling happens through functions. This
/// reference lists all available functions and how you can use them. Please
/// also refer to the documentation about @reference:styling:set-rules[set] and
/// @reference:styling:show-rules[show] rules to learn about additional ways you
/// can work with functions in Typst.
///
/// = Element functions <element-functions>
/// Some functions are associated with _elements_ like @heading[headings] or
/// @table[tables]. When called, these create an element of their respective
/// kind. In contrast to normal functions, they can further be used in
/// @reference:styling:set-rules[set rules],
/// @reference:styling:show-rules[show rules], and @selector[selectors].
///
/// = Function scopes <function-scopes>
/// Functions can hold related definitions in their own scope, similar to a
/// @reference:scripting:modules[module]. Examples of this are @assert.eq or
/// @list.item. However, this feature is currently only available for built-in
/// functions.
///
/// = Defining functions <defining-functions>
/// You can define your own function with a
/// @reference:scripting:bindings[let binding] that has a parameter list after
/// the binding's name. The parameter list can contain mandatory positional
/// parameters, named parameters with default values and
/// @arguments[argument sinks].
///
/// The right-hand side of a function binding is the function body, which can be
/// a block or any other expression. It defines the function's return value and
/// can depend on the parameters. If the function body is a
/// @reference:scripting:blocks[code block], the return value is the result of
/// joining the values of each expression in the block.
///
/// Within a function body, the `return` keyword can be used to exit early and
/// optionally specify a return value. If no explicit return value is given, the
/// body evaluates to the result of joining all expressions preceding the
/// `return`.
///
/// Functions that don't return any meaningful value return @none instead. The
/// return type of such functions is not explicitly specified in the
/// documentation. (An example of this is @array.push).
///
/// ```example
/// #let alert(body, fill: red) = {
///   set text(white)
///   set align(center)
///   rect(
///     fill: fill,
///     inset: 8pt,
///     radius: 4pt,
///     [*Warning:\ #body*],
///   )
/// }
///
/// #alert[
///   Danger is imminent!
/// ]
///
/// #alert(fill: blue)[
///   KEEP OFF TRACKS
/// ]
/// ```
///
/// = Importing functions <importing-functions>
/// Functions can be imported from one file
/// (@reference:scripting:modules[`module`]) into another using `{import}`. For
/// example, assume that we have defined the `alert` function from the previous
/// example in a file called `foo.typ`. We can import it into another file by
/// writing `{import "foo.typ": alert}`.
///
/// = #short-or-long[Unnamed][Unnamed functions] <unnamed>
/// You can also create an unnamed function without creating a binding by
/// specifying a parameter list followed by `=>` and the function body. If your
/// function has just one parameter, the parentheses around the parameter list
/// are optional. Unnamed functions are mainly useful for show rules, but also
/// as arguments to other functions, like @array.position.
///
/// ```example
/// #show "once?": it => [#it #it]
/// once?
/// ```
///
/// = Note on function purity <note-on-function-purity>
/// In Typst, all functions are _pure._ This means that for the same arguments,
/// they always return the same result. They cannot "remember" things to produce
/// another value when they are called a second time.
///
/// The only exception are built-in methods like
/// @array.push[`array.push(value)`]. These can modify the values they are
/// called on.
#[ty(scope, cast, name = "function", since = "forever")]
#[derive(Clone, Hash)]
pub struct Func {
    /// The internal representation.
    inner: FuncInner,
    /// The span with which errors are reported when this function is called.
    span: Span,
}

/// The different kinds of function representations.
#[derive(Clone, PartialEq, Hash)]
enum FuncInner {
    /// A native Rust function.
    Native(Static<NativeFuncData>),
    /// A function for an element.
    Element(Element),
    /// A user-defined closure.
    Closure(Arc<LazyHash<Closure>>),
    /// A plugin WebAssembly function.
    Plugin(Arc<PluginFunc>),
    /// A nested function with pre-applied arguments.
    With(Arc<With>),
}

impl FuncInner {
    /// The span of the function parameters.
    pub fn params_span(&self) -> Span {
        match self {
            Self::Native(_) => Span::detached(),
            Self::Element(_) => Span::detached(),
            Self::Closure(closure) => closure.params_span,
            Self::Plugin(_) => Span::detached(),
            Self::With(with) => with.params_span,
        }
    }
}

/// A function with pre-applied arguments.
#[derive(Clone, PartialEq, Hash)]
struct With {
    /// The function that will be called.
    func: Func,
    /// The pre-applied arguments.
    args: Args,
    /// The parameters span of the inner function; it will only be
    /// non-detached when the inner node is a closure.
    ///
    /// Store this here to avoid potentially costly recursion when reading the
    /// span, because it's accessed on every function call.
    params_span: Span,
}

impl Func {
    /// The function's name (e.g. `min`).
    ///
    /// Returns `None` if this is an anonymous closure.
    pub fn name(&self) -> Option<&str> {
        match &self.inner {
            FuncInner::Native(native) => Some(native.name),
            FuncInner::Element(elem) => Some(elem.name()),
            FuncInner::Closure(closure) => closure.name(),
            FuncInner::Plugin(func) => Some(func.name()),
            FuncInner::With(with) => with.func.name(),
        }
    }

    /// The function's title case name, for use in documentation (e.g. `Minimum`).
    ///
    /// Returns `None` if this is a closure.
    pub fn title(&self) -> Option<&'static str> {
        match &self.inner {
            FuncInner::Native(native) => Some(native.title),
            FuncInner::Element(elem) => Some(elem.title()),
            FuncInner::Closure(_) => None,
            FuncInner::Plugin(_) => None,
            FuncInner::With(with) => with.func.title(),
        }
    }

    /// The version of Typst the function was introduced in.
    pub fn since(&self) -> Option<Since> {
        match &self.inner {
            FuncInner::Native(native) => native.since,
            FuncInner::Element(elem) => elem.since(),
            FuncInner::Closure(_) => None,
            FuncInner::Plugin(_) => None,
            FuncInner::With(with) => with.func.since(),
        }
    }

    /// Documentation for the function (as Markdown).
    pub fn docs(&self) -> Option<&'static str> {
        match &self.inner {
            FuncInner::Native(native) => Some(native.docs),
            FuncInner::Element(elem) => Some(elem.docs()),
            FuncInner::Closure(_) => None,
            FuncInner::Plugin(_) => None,
            FuncInner::With(with) => with.func.docs(),
        }
    }

    /// Whether the function is known to be contextual.
    pub fn contextual(&self) -> Option<bool> {
        match &self.inner {
            FuncInner::Native(native) => Some(native.contextual),
            _ => None,
        }
    }

    /// Get details about this function's parameters if available.
    pub fn params(&self) -> impl Iterator<Item = ParamInfo> {
        match &self.inner {
            FuncInner::Native(native) => {
                Either::Left(native.0.params.iter().map(ParamInfo::Native))
            }
            FuncInner::Element(elem) => {
                Either::Left(elem.params().iter().map(ParamInfo::Native))
            }
            FuncInner::Closure(closure) => {
                Either::Right(Either::Left(closure.params().map(ParamInfo::Closure)))
            }
            FuncInner::Plugin(_) => {
                Either::Right(Either::Right([ParamInfo::Plugin].into_iter()))
            }
            // TODO: We could take into account the known arguments.
            FuncInner::With(with) => with.func.params(),
        }
    }

    /// Get the parameter info for a parameter with the given name if it exist.
    pub fn param(&self, name: &str) -> Option<ParamInfo> {
        self.params().find(|param| param.name() == Some(name))
    }

    /// Get details about the function's return type.
    pub fn returns(&self) -> Option<&'static CastInfo> {
        match &self.inner {
            FuncInner::Native(native) => Some(&native.0.returns),
            FuncInner::Element(_) => {
                Some(singleton!(CastInfo, CastInfo::Type(Type::of::<Content>())))
            }
            FuncInner::Closure(_) => None,
            FuncInner::Plugin(_) => None,
            FuncInner::With(with) => with.func.returns(),
        }
    }

    /// Search keywords for the function.
    pub fn keywords(&self) -> &'static [&'static str] {
        match &self.inner {
            FuncInner::Native(native) => native.keywords,
            FuncInner::Element(elem) => elem.keywords(),
            FuncInner::Closure(_) => &[],
            FuncInner::Plugin(_) => &[],
            FuncInner::With(with) => with.func.keywords(),
        }
    }

    /// Where the function is defined in the Rust source code (only `Some(_)` if
    /// it is native, and even then it can be `None` if the function is
    /// generated, like the typed HTML API).
    pub fn def_site(&self) -> Option<DefSite> {
        match &self.inner {
            FuncInner::Native(native) => native.def_site,
            FuncInner::Element(elem) => Some(elem.def_site()),
            _ => None,
        }
    }

    /// The function's associated scope of sub-definition.
    pub fn scope(&self) -> Option<&'static Scope> {
        match &self.inner {
            FuncInner::Native(native) => Some(&native.0.scope),
            FuncInner::Element(elem) => Some(elem.scope()),
            FuncInner::Closure(_) => None,
            FuncInner::Plugin(_) => None,
            FuncInner::With(with) => with.func.scope(),
        }
    }

    /// Get a field from this function's scope, if possible.
    pub fn field(
        &self,
        field: &str,
        guard: impl BindingGuard,
    ) -> HintedStrResult<&'static Value> {
        let scope =
            self.scope().ok_or("cannot access fields on user-defined functions")?;
        match scope.get(field) {
            Some(binding) => {
                binding.read(guard).or_cannot(format_args!("access field `{field}`"))
            }
            None => match self.name() {
                Some(name) => bail!("function `{name}` does not contain field `{field}`"),
                None => bail!("function does not contain field `{field}`"),
            },
        }
    }

    /// Extract the element function, if it is one.
    pub fn to_element(&self) -> Option<Element> {
        match self.inner {
            FuncInner::Element(func) => Some(func),
            _ => None,
        }
    }

    /// Extract the native function data, if this is a native function.
    pub fn to_native(&self) -> Option<&'static NativeFuncData> {
        match self.inner {
            FuncInner::Native(func) => Some(func.0),
            _ => None,
        }
    }

    /// Extract the plugin function, if it is one.
    pub fn to_plugin(&self) -> Option<&PluginFunc> {
        match &self.inner {
            FuncInner::Plugin(func) => Some(func),
            _ => None,
        }
    }

    /// Call the function with the given context and arguments. Then cast the
    /// returned value.
    pub fn call<T: FromValue>(
        &self,
        engine: &mut Engine,
        context: Tracked<Context>,
        args: impl IntoArgs,
        span: Span,
    ) -> SourceResult<T> {
        let point = || Tracepoint::Call(self.name().map(Into::into));
        self.call_traced(engine, context, args, point, span)?.cast().at(span)
    }

    /// Call the function with the given context and arguments, adding a
    /// specific tracepoint.
    pub fn call_traced(
        &self,
        engine: &mut Engine,
        context: Tracked<Context>,
        args: impl IntoArgs,
        make_point: impl Fn() -> Tracepoint,
        span: Span,
    ) -> SourceResult<Value> {
        self.call_impl(engine, context, args.into_args(self.params_span()))
            .trace(engine.world, make_point, span)
    }

    /// Non-generic implementation of `call`.
    #[typst_macros::time(name = "func call", span = self.span())]
    fn call_impl(
        &self,
        engine: &mut Engine,
        context: Tracked<Context>,
        mut args: Args,
    ) -> SourceResult<Value> {
        match &self.inner {
            FuncInner::Native(native) => {
                let value = (native.function.0)(engine, context, &mut args)?;
                args.finish()?;
                Ok(value)
            }
            FuncInner::Element(func) => {
                let value = func.construct(engine, &mut args)?;
                args.finish()?;
                Ok(Value::Content(value))
            }
            FuncInner::Closure(closure) => (engine.library.routines.eval_closure)(
                self,
                closure,
                engine.world,
                engine.library,
                engine.introspector.into_raw(),
                engine.traced,
                TrackedMut::reborrow_mut(&mut engine.sink),
                engine.route.track(),
                context,
                args,
            ),
            FuncInner::Plugin(func) => {
                let inputs = args.all::<Bytes>()?;
                let output = func.call(inputs).at(args.span)?;
                args.finish()?;
                Ok(Value::Bytes(output))
            }
            FuncInner::With(with) => {
                args.items = with.args.items.iter().cloned().chain(args.items).collect();
                with.func.call_impl(engine, context, args)
            }
        }
    }

    /// The span of the function.
    pub fn span(&self) -> Span {
        self.span
    }

    /// The span of the function parameters, falling back to the general report
    /// span, if not available.
    pub fn params_span(&self) -> Span {
        self.inner.params_span().or(self.span)
    }

    /// Attach a span to this function if it doesn't already have one.
    ///
    /// This is used to report errors of the return value of the closure, or
    /// when the closure is used as a value.
    pub fn spanned(mut self, span: Span) -> Self {
        if self.span.is_detached() {
            self.span = span;
        }
        self
    }
}

#[scope]
impl Func {
    /// Returns a new function that has the given arguments pre-applied.
    #[func(since = "forever")]
    pub fn with(
        self,
        args: &mut Args,
        /// The arguments to apply to the function.
        #[external]
        #[variadic]
        arguments: Vec<Value>,
    ) -> Func {
        Self {
            span: self.span,
            inner: FuncInner::With(Arc::new(With {
                params_span: self.inner.params_span(),
                func: self,
                args: args.take(),
            })),
        }
    }

    /// Returns a selector that filters for elements belonging to this function
    /// whose fields have the values of the given arguments.
    ///
    /// ```example
    /// #show heading.where(level: 2): set text(blue)
    /// = Section
    /// == Subsection
    /// === Sub-subsection
    /// ```
    #[func(since = "forever")]
    pub fn where_(
        self,
        args: &mut Args,
        /// The fields to filter for.
        #[variadic]
        #[external]
        fields: Vec<Value>,
    ) -> StrResult<Selector> {
        let fields = args.to_named();
        args.items.retain(|arg| arg.name.is_none());

        let element = self
            .to_element()
            .ok_or("`where()` can only be called on element functions")?;

        let fields = fields
            .into_iter()
            .map(|(key, value)| {
                element.field_id(&key).map(|id| (id, value)).ok_or_else(|| {
                    eco_format!(
                        "element `{}` does not have field `{}`",
                        element.name(),
                        key
                    )
                })
            })
            .collect::<StrResult<smallvec::SmallVec<_>>>()?;

        Ok(element.where_(fields))
    }
}

impl Debug for Func {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "Func({})", self.name().unwrap_or(".."))
    }
}

impl Repr for Func {
    fn repr(&self) -> EcoString {
        const DEFAULT: &str = "(..) => ..";
        match &self.inner {
            FuncInner::Native(native) => native.name.into(),
            FuncInner::Element(elem) => elem.name().into(),
            FuncInner::Closure(closure) => closure.name().unwrap_or(DEFAULT).into(),
            FuncInner::Plugin(func) => func.name().clone(),
            FuncInner::With(_) => DEFAULT.into(),
        }
    }
}

impl PartialEq for Func {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}

impl PartialEq<&'static NativeFuncData> for Func {
    fn eq(&self, other: &&'static NativeFuncData) -> bool {
        match &self.inner {
            FuncInner::Native(native) => *native == Static(*other),
            _ => false,
        }
    }
}

impl PartialEq<Element> for Func {
    fn eq(&self, other: &Element) -> bool {
        match &self.inner {
            FuncInner::Element(elem) => elem == other,
            _ => false,
        }
    }
}

impl From<FuncInner> for Func {
    fn from(inner: FuncInner) -> Self {
        Self { inner, span: Span::detached() }
    }
}

impl From<&'static NativeFuncData> for Func {
    fn from(data: &'static NativeFuncData) -> Self {
        FuncInner::Native(Static(data)).into()
    }
}

impl From<Element> for Func {
    fn from(func: Element) -> Self {
        FuncInner::Element(func).into()
    }
}

impl From<Closure> for Func {
    fn from(closure: Closure) -> Self {
        FuncInner::Closure(Arc::new(LazyHash::new(closure))).into()
    }
}

impl From<PluginFunc> for Func {
    fn from(func: PluginFunc) -> Self {
        FuncInner::Plugin(Arc::new(func)).into()
    }
}

/// Details about a function parameter.
#[derive(Debug, Clone)]
pub enum ParamInfo {
    /// Details about a parameter of a native, Rust-defined function.
    Native(&'static NativeParamInfo),
    /// Details about a user-defined function.
    Closure(Spanned<ClosureParamInfo>),
    /// A plugin's sole variadic bytes parameter.
    Plugin,
}

impl ParamInfo {
    /// Attempts to cast to a native parameter info.
    pub fn to_native(&self) -> Option<&'static NativeParamInfo> {
        match self {
            Self::Native(native) => Some(native),
            _ => None,
        }
    }

    /// The parameter's name, if any.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Native(info) => Some(info.name),
            Self::Closure(info) => match &info.v {
                ClosureParamInfo::Pos { name, .. } => name.as_deref(),
                ClosureParamInfo::Sink { name, .. } => name.as_deref(),
                ClosureParamInfo::Named { name, .. } => Some(name),
            },
            Self::Plugin => None,
        }
    }

    /// The parameter's default value, if any.
    pub fn default(&self) -> Option<Value> {
        match self {
            Self::Native(info) => info.default.map(|f| f()),
            Self::Closure(info) => match &info.v {
                ClosureParamInfo::Named { default, .. } => Some(default.clone()),
                _ => None,
            },
            Self::Plugin => None,
        }
    }

    /// Whether the parameter is positional (includes variadic).
    pub fn positional(&self) -> bool {
        match self {
            Self::Native(info) => info.positional,
            Self::Closure(info) => matches!(
                &info.v,
                ClosureParamInfo::Pos { .. } | ClosureParamInfo::Sink { .. }
            ),
            Self::Plugin => true,
        }
    }

    /// Whether the parameter is named.
    pub fn named(&self) -> bool {
        match self {
            Self::Native(info) => info.named,
            Self::Closure(info) => matches!(&info.v, ClosureParamInfo::Named { .. }),
            Self::Plugin => false,
        }
    }

    /// Whether the parameter is variadic.
    pub fn variadic(&self) -> bool {
        match self {
            Self::Native(info) => info.variadic,
            Self::Closure(info) => matches!(&info.v, ClosureParamInfo::Sink { .. }),
            Self::Plugin => true,
        }
    }

    /// Whether the parameter is required.
    pub fn required(&self) -> bool {
        match self {
            Self::Native(info) => info.required,
            Self::Closure(info) => matches!(&info.v, ClosureParamInfo::Pos { .. }),
            Self::Plugin => false,
        }
    }

    /// Whether the parameter is settable.
    pub fn settable(&self) -> bool {
        match self {
            Self::Native(info) => info.settable,
            Self::Closure(_) => false,
            Self::Plugin => false,
        }
    }
}

/// A Typst function that is defined by a native Rust type that shadows a
/// native Rust function.
pub trait NativeFunc {
    /// Get the function for the native Rust type.
    fn func() -> Func {
        Func::from(Self::data())
    }

    /// Get the function data for the native Rust function.
    fn data() -> &'static NativeFuncData;
}

/// Defines a native function.
#[derive(Debug)]
pub struct NativeFuncData {
    /// The implementation of the function.
    pub function: NativeFuncPtr,
    /// The function's normal name (e.g. `align`), as exposed to Typst.
    pub name: &'static str,
    /// The function's title case name (e.g. `Align`).
    pub title: &'static str,
    /// The version of Typst the function was introduced in.
    pub since: Option<Since>,
    /// The documentation for this function as a string.
    pub docs: &'static str,
    /// Where the function is defined in the source code.
    pub def_site: Option<DefSite>,
    /// A list of alternate search terms for this function.
    pub keywords: &'static [&'static str],
    /// Whether this function makes use of context.
    pub contextual: bool,
    /// Definitions in the scope of the function.
    pub scope: DynLazyLock<Scope>,
    /// A list of parameter information for each parameter.
    pub params: DynLazyLock<Vec<NativeParamInfo>>,
    /// Information about the return value of this function.
    pub returns: DynLazyLock<CastInfo>,
}

cast! {
    &'static NativeFuncData,
    self => Func::from(self).into_value(),
}

/// A pointer to a native function's implementation.
pub struct NativeFuncPtr(pub &'static NativeFuncSignature);

/// The signature of a native function's implementation.
type NativeFuncSignature =
    dyn Fn(&mut Engine, Tracked<Context>, &mut Args) -> SourceResult<Value> + Send + Sync;

impl Debug for NativeFuncPtr {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.pad("NativeFuncPtr(..)")
    }
}

/// A `LazyLock` that uses a static closure for initialization instead of only
/// working with function pointers.
///
/// Can be created from a normal function or closure by prepending with a `&`,
/// e.g. `LazyLock::new(&|| "hello")`. Can be created from a dynamic closure
/// by allocating and then leaking it. This is equivalent to having it
/// statically allocated, but allows for it to be generated at runtime.
type DynLazyLock<T> = LazyLock<T, &'static (dyn Fn() -> T + Send + Sync)>;

/// Describes a function parameter.
#[derive(Debug, Clone)]
pub struct NativeParamInfo {
    /// The parameter's name.
    pub name: &'static str,
    /// Documentation for the parameter.
    pub docs: &'static str,
    /// Where the parameter is defined in the source code.
    pub def_site: Option<DefSite>,
    /// Describe what values this parameter accepts.
    pub input: CastInfo,
    /// Creates an instance of the parameter's default value.
    pub default: Option<fn() -> Value>,
    /// Is the parameter positional?
    pub positional: bool,
    /// Is the parameter named?
    ///
    /// Can be true even if `positional` is true if the parameter can be given
    /// in both variants.
    pub named: bool,
    /// Can the parameter be given any number of times?
    pub variadic: bool,
    /// Is the parameter required?
    pub required: bool,
    /// Is the parameter settable with a set rule?
    pub settable: bool,
}

/// Distinguishes between variants of closures.
#[derive(Debug, Hash)]
pub enum ClosureNode {
    /// A regular closure. Must always be castable to a `ast::Closure`.
    Closure(SyntaxNode),
    /// Synthetic closure used for `context` expressions. Can be any `ast::Expr`
    /// and has no parameters.
    Context(SyntaxNode),
}

/// A user-defined closure.
#[derive(Debug, Hash)]
pub struct Closure {
    /// The closure's syntax node.
    pub node: ClosureNode,
    /// Default values of named parameters, already cast through their type
    /// hints.
    pub defaults: Vec<Value>,
    /// The type hints of the parameters, in parameter order. Parameters past
    /// the end have no hint, so this is empty if none has one.
    pub hints: Vec<Option<Pattern>>,
    /// Captured values from outer scopes.
    pub captured: Scope,
    /// The number of positional parameters in the closure.
    pub num_pos_params: usize,
    /// The span of the function parameters.
    pub params_span: Span,
}

impl Closure {
    /// The name of the closure.
    pub fn name(&self) -> Option<&str> {
        match self.node {
            ClosureNode::Closure(ref node) => {
                node.cast::<ast::Closure>()?.name().map(|ident| ident.as_str())
            }
            ClosureNode::Context(_) => None,
        }
    }

    /// Returns details about this closure's parameters.
    pub fn params(&self) -> impl Iterator<Item = Spanned<ClosureParamInfo>> {
        let params = match self.node {
            ClosureNode::Closure(ref node) => Some(
                node.cast::<ast::Closure>()
                    .expect("node to be an `ast::Closure`")
                    .params()
                    .children(),
            ),
            ClosureNode::Context(_) => None,
        };

        let mut defaults = self.defaults.iter();
        let mut hints = self.hints.iter();
        params.into_iter().flatten().map(move |param| {
            let hint = hints.next().cloned().flatten();
            let info = match param {
                ast::Param::Pos(mut pattern) => {
                    if let ast::Pattern::Typed(typed) = pattern {
                        pattern = typed.pattern();
                    }
                    ClosureParamInfo::Pos {
                        name: match pattern {
                            ast::Pattern::Normal(ast::Expr::Ident(ident)) => {
                                Some(ident.get().clone())
                            }
                            _ => None,
                        },
                        hint,
                    }
                }
                ast::Param::Spread(spread) => ClosureParamInfo::Sink {
                    name: spread.sink_ident().map(|ident| ident.get().clone()),
                    hint,
                },
                ast::Param::Named(named) => ClosureParamInfo::Named {
                    name: named.name().get().clone(),
                    default: defaults.next().unwrap().clone(),
                    hint,
                },
            };
            Spanned::new(info, param.span())
        })
    }
}

cast! {
    Closure,
    self => Value::Func(self.into()),
}

/// Details about a closure parameter, including its type hint if it has one.
#[derive(Debug, Clone)]
pub enum ClosureParamInfo {
    /// A positional parameter. It might have a name, but it could also be a
    /// pattern.
    Pos { name: Option<EcoString>, hint: Option<Pattern> },
    /// A sink parameter. Might have a name, but could also just be a discarding
    /// sink.
    Sink { name: Option<EcoString>, hint: Option<Pattern> },
    /// A named parameter with its name and default value.
    Named { name: EcoString, default: Value, hint: Option<Pattern> },
}
