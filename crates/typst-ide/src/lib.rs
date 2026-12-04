//! Capabilities for Typst IDE support.

mod analyze;
mod complete;
mod definition;
mod docs;
mod jump;
mod lint;
mod matchers;
mod tooltip;
mod utils;

pub use self::analyze::{analyze_expr, analyze_import, analyze_labels};
pub use self::complete::{Completion, CompletionKind, autocomplete};
pub use self::definition::{Definition, definition};
pub use self::jump::{Jump, jump_from_click, jump_from_click_in_frame, jump_from_cursor};
pub use self::lint::lint;
pub use self::matchers::{DerefTarget, NamedItem, deref_target, named_items};
pub use self::tooltip::{Tooltip, tooltip};
pub use typst_lint::{Level, Lint, Rule};

use ecow::EcoString;
use typst::World;
use typst::syntax::package::PackageSpec;
use typst::syntax::{FileId, VirtualPath};

/// Extends the `World` for IDE functionality.
pub trait IdeWorld: World {
    /// Turn this into a normal [`World`].
    ///
    /// This is necessary because trait upcasting is experimental in Rust.
    /// See <https://github.com/rust-lang/rust/issues/65991>.
    ///
    /// Implementors can simply return `self`.
    fn upcast(&self) -> &dyn World;

    /// A list of all available packages and optionally descriptions for them.
    ///
    /// This function is **optional** to implement. It enhances the user
    /// experience by enabling autocompletion for packages. Details about
    /// packages from the `@preview` namespace are available from
    /// `https://packages.typst.org/preview/index.json`.
    fn packages(&self) -> &[(PackageSpec, Option<EcoString>)] {
        &[]
    }

    /// Returns a list of relevant path completion candidates.
    ///
    /// The `base` parameter refers to the source file where the completion is
    /// being performed, and `prefix` contains an already entered path to be
    /// extended (if any). Implementations may use either piece of information
    /// at their discretion to narrow down the list of candidates, i.e. for
    /// relevance or performance.
    ///
    /// This function is **optional** to implement. It enhances the user
    /// experience by enabling autocompletion for file paths.
    #[allow(unused_variables)]
    fn files(&self, base: FileId, prefix: Option<&str>) -> Vec<VirtualPath> {
        vec![]
    }
}

#[cfg(test)]
mod tests;
