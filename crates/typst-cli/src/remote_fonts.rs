use std::io::Write;

use codespan_reporting::term;
use codespan_reporting::term::termcolor::WriteColor;
use typst_kit::fonts::FontStore;
use typst_kit::fonts::remote::{FontRegistry, RemoteFonts};

use crate::args::RemoteFontArgs;
use crate::terminal;

/// Adds the catalog's families that are not installed, if downloads are
/// enabled.
pub fn extend(fonts: &mut FontStore, args: &RemoteFontArgs) {
    if !args.download_fonts {
        return;
    }

    let registry = args
        .font_mirror
        .as_deref()
        .map(FontRegistry::mirror)
        .unwrap_or_default();
    let cache = args.font_cache_path.clone().or_else(RemoteFonts::system_cache);
    let remote = RemoteFonts::new(crate::download::downloader(), registry, cache)
        .with_warnings(print_warning);

    let catalog = match remote.catalog() {
        Ok(catalog) => catalog,
        Err(err) => {
            print_warning(&format!("{err}, fonts will not be downloaded"));
            return;
        }
    };

    let book = fonts.book();
    let missing: Vec<_> = catalog
        .into_iter()
        .filter(|(_, info)| !book.contains_family(&info.family.to_lowercase()))
        .collect();

    for entry in missing {
        fonts.push_explicit(entry);
    }
}

fn print_warning(message: &str) {
    let styles = term::Styles::default();
    let mut out = terminal::out();
    _ = out.set_color(&styles.header_warning);
    _ = write!(out, "warning");
    _ = out.reset();
    _ = writeln!(out, ": {message}");
}
