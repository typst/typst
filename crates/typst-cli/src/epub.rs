//! EPUB export: compiles a bundle and packages it into an e-book.

use ecow::eco_format;
use typst::diag::{At, SourceResult, Warned};
use typst::syntax::Span;
use typst_bundle::Bundle;
use typst_epub::EpubOptions;

use crate::args::Output;
use crate::compile::{CompileConfig, bundle_options, convert_datetime};
use crate::world::SystemWorld;

/// Compiles the input as a bundle and writes it as an EPUB file.
pub fn compile_and_export(
    world: &mut SystemWorld,
    config: &CompileConfig,
) -> Warned<SourceResult<Vec<Output>>> {
    typst::compile::<Bundle>(world).and_then(|bundle| {
        let options = EpubOptions {
            bundle: bundle_options(config),
            identifier: None,
            // Like PDF export, record the creation time unless a fixed
            // timestamp is given for reproducible builds.
            modified: convert_datetime(
                config.creation_timestamp.unwrap_or_else(chrono::Utc::now),
            ),
        };
        typst_epub::epub(&bundle, &options).and_then(|data| {
            config
                .output
                .write(&data)
                .map_err(|err| eco_format!("failed to write EPUB file ({err})"))
                .at(Span::detached())?;
            Ok(vec![config.output.clone()])
        })
    })
}
