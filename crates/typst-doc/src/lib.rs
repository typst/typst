//! Doc comments and documentation generation for Typst modules.
//!
//! - [`comment`] parses the `///` doc comments before definitions and
//!   parameters.
//! - [`model`] extracts the documentation of an evaluated module.

pub mod comment;
pub mod model;
