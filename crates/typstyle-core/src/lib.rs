//! Core library of Typstyle, a code formatter for the Typst language.
//!
//! The main entry points are [`Typstyle`], which holds the style [`Config`], and the
//! [`Formatter`] it creates for a single source. With the `mapping` feature enabled,
//! span mappings for debug AST output are also available.

pub mod attr;
pub mod ext;
pub mod liteval;
pub mod partial;
pub mod pretty;

mod config;
mod kind;
mod utils;

pub use attr::AttrStore;
pub use config::{Config, LineEnding, WrapMode};
use pretty::{Context, PrettyPrinter, prelude::*};
use std::sync::LazyLock;
use thiserror::Error;

use typst_syntax::{FileId, RootedPath, Source, SyntaxNode, VirtualPath, VirtualRoot};

use crate::utils::indent_4_to_2;

/// Errors returned when formatting a source.
#[derive(Error, Debug)]
pub enum Error {
    /// The source contains syntax errors and cannot be converted.
    #[error("The document has syntax errors")]
    SyntaxError,
    /// Rendering the pretty document into text failed.
    #[error("An error occurred while rendering the document")]
    RenderError,
}

/// Parses text into a spanned [`Source`] that belongs to no real file.
pub fn source_from_text(text: impl Into<String>) -> Source {
    static ID: LazyLock<FileId> = LazyLock::new(|| {
        FileId::unique(RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("<typstyle>").unwrap(),
        ))
    });
    Source::new(*ID, text)
}

/// Main struct for Typst formatting.
#[derive(Debug, Clone, Default)]
pub struct Typstyle {
    /// The style configuration used for formatting.
    config: Config,
}

impl Typstyle {
    /// Creates a new `Typstyle` with the given style configuration.
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    /// Prepares a text string for formatting.
    pub fn format_text(&self, text: impl Into<String>) -> Formatter<'_> {
        // We should ensure that the source tree is spanned.
        self.format_source(source_from_text(text))
    }

    /// Prepares a source for formatting.
    pub fn format_source(&self, source: Source) -> Formatter<'_> {
        Formatter::new(self.config.clone().for_source(source.text()), source)
    }
}

/// Handles the formatting of a specific Typst source.
pub struct Formatter<'a> {
    /// The source being formatted.
    source: Source,
    /// The printer that turns the source tree into a pretty document.
    printer: PrettyPrinter<'a>,
}

impl<'a> Formatter<'a> {
    /// Creates a formatter for the given source, precomputing its [`AttrStore`].
    fn new(config: Config, source: Source) -> Self {
        let attr_store = AttrStore::new(source.root());
        let printer = PrettyPrinter::new(config, attr_store);
        Self { source, printer }
    }

    /// Renders the document's pretty IR.
    pub fn render_ir(&'a self) -> Result<String, Error> {
        let doc = self.build_doc()?;
        Ok(indent_4_to_2(&format!("{doc:#?}")))
    }

    /// Renders the formatted document to a string.
    ///
    /// Preserves literal whitespace in multiline strings, raw blocks, and
    /// format-disabled source. Generated indentation and flow spacing avoid
    /// trailing layout padding; comment whitespace follows comment formatting
    /// rules. The document layout supplies the final newline.
    /// Generated breaks use [`Config::line_ending`].
    pub fn render(&'a self) -> Result<String, Error> {
        let doc = self.build_doc()?;
        let mut buf = String::new();
        doc.render_fmt_with(self.printer.render_options(), &mut buf)
            .map_err(|_| Error::RenderError)?;
        Ok(buf)
    }

    /// Converts the source into a pretty document, reporting [`Error::SyntaxError`]
    /// if the source does not parse.
    fn build_doc(&'a self) -> Result<ArenaDoc<'a>, Error> {
        let root = self.source.root();
        if root.diagnosis().errors {
            return Err(Error::SyntaxError);
        }
        let markup = root.cast().unwrap();
        let doc = self.printer.convert_markup(Context::default(), markup);
        Ok(doc)
    }
}

/// Formats a `SyntaxNode` as a debug AST string with 2-space indentation.
pub fn format_ast(root: &SyntaxNode) -> String {
    indent_4_to_2(&format!("{root:#?}"))
}

#[cfg(feature = "mapping")]
mod ast_mapping;
#[cfg(feature = "mapping")]
pub use ast_mapping::{SpanMapping, format_ast_with_mapping};
