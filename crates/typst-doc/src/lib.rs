//! Doc comments and documentation generation for Typst modules.
//!
//! - [`comment`] parses the `///` doc comments before definitions and
//!   parameters.
//! - [`model`] extracts the documentation of an evaluated module.
//! - [`TEMPLATE`] renders that documentation as a Typst document.

pub mod comment;
pub mod model;

use comemo::Track;
use typst::World;
use typst::diag::{At, SourceResult, Warned};
use typst::engine::{Route, Sink, Traced};
use typst::foundations::{Context, Module, StyleChain, Value};
use typst::introspection::EmptyIntrospector;
use typst::routines::SpanMode;
use typst::syntax::{RangeMapper, Span, SyntaxMode};

use crate::comment::Example;

/// The Typst document that renders a module's documentation.
///
/// It expects a global `docgen` module with two definitions: `model`, the
/// [`ModuleDocs`](model::ModuleDocs) as a dictionary, and `module`, the
/// documented module itself, whose definitions are in scope for examples.
pub const TEMPLATE: &str = include_str!("template.typ");

/// Evaluates the main file of the world into a module.
pub fn eval_main(world: &dyn World) -> Warned<SourceResult<Module>> {
    let mut sink = Sink::new();
    let output = world.source(world.main()).at(Span::detached()).and_then(|source| {
        typst_eval::eval(
            world.track(),
            world.library(),
            Traced::default().track(),
            sink.track_mut(),
            Route::default().track(),
            &source,
        )
    });
    Warned { output, warnings: sink.warnings() }
}

/// Evaluates an example from a doc comment with the definitions of `module`
/// in scope.
///
/// Diagnostics point into the doc comment.
pub fn eval_example(
    world: &dyn World,
    module: &Module,
    example: &Example,
) -> Warned<SourceResult<Value>> {
    let mut sink = Sink::new();
    let library = world.library();
    let mapper = RangeMapper::new(example.segments.iter().cloned());
    let output = mapper.at(Span::detached()).and_then(|mapper| {
        let spans = match example.file {
            Some(id) => SpanMode::Mapped {
                id,
                mapper: &mapper,
                mapper_error_span: Span::detached(),
            },
            None => SpanMode::Uniform(Span::detached()),
        };
        typst_eval::eval_string(
            world.track(),
            library,
            sink.track_mut(),
            EmptyIntrospector.track(),
            Context::new(None, Some(StyleChain::new(&library.styles))).track(),
            &example.code,
            spans,
            SyntaxMode::Markup,
            module.scope().clone(),
        )
    });
    Warned { output, warnings: sink.warnings() }
}
