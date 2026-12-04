//! EPUB export for Typst.
//!
//! An EPUB 3 e-book is a bundle packaged into a ZIP container: The bundle's
//! `.xhtml` documents become the content documents in reading order, all
//! other bundle files become resources, and this crate adds the package
//! document with the metadata, the navigation document with the table of
//! contents, and the container files.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};
use std::sync::Arc;

use ecow::{EcoString, EcoVec, eco_format};
use rustc_hash::FxHashSet;
use typst_bundle::{Bundle, BundleDocument, BundleFile, BundleOptions, VirtualFs};
use typst_html::{HtmlElement, HtmlNode, attr, tag};
use typst_library::diag::{SourceDiagnostic, SourceResult, StrResult, Warned, error};
use typst_library::foundations::{Datetime, Smart};
use typst_library::model::{Document, DocumentInfo};
use typst_library::text::{Lang, localized_str};
use typst_syntax::{Span, VirtualPath};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// The folder in the container that holds the publication.
const ROOT: &str = "EPUB";

/// Settings for EPUB export.
#[derive(Debug, Default)]
pub struct EpubOptions {
    /// Options for exporting the bundle's documents.
    pub bundle: BundleOptions,
    /// The publication's unique identifier, such as an ISBN URN or a UUID URN.
    ///
    /// If `None`, a UUID URN is derived from the title, authors, and language,
    /// so that the identifier stays the same across builds of one book.
    pub identifier: Option<EcoString>,
    /// When the publication was last modified. EPUB requires this.
    ///
    /// If `None`, the document's date is used, or the start of 1970 if it has
    /// none.
    pub modified: Option<Datetime>,
}

/// Exports a bundle into an EPUB 3 e-book.
#[typst_macros::time(name = "export epub")]
pub fn epub(bundle: &Bundle, options: &EpubOptions) -> Warned<SourceResult<Vec<u8>>> {
    let (bundle, chapters) = match prepare(bundle) {
        Ok(prepared) => prepared,
        Err(errors) => return Warned { output: Err(errors), warnings: EcoVec::new() },
    };
    typst_bundle::export(&bundle, &options.bundle).and_then(|fs| {
        package(&bundle.info, &chapters, &fs, options).map_err(|message| {
            EcoVec::from([SourceDiagnostic::error(Span::detached(), message)])
        })
    })
}

/// A content document in the spine.
struct Chapter {
    /// The document's path in the bundle.
    path: VirtualPath,
    /// The label of the document in the table of contents.
    label: EcoString,
    /// The document's headings, in order.
    headings: Vec<Heading>,
}

/// A heading that the table of contents links to.
struct Heading {
    /// The heading's rank, from 1 for `<h1>` to 6 for `<h6>`.
    level: u8,
    /// The heading's `id`.
    id: EcoString,
    /// The heading's text.
    text: EcoString,
}

/// Checks that the bundle can become an e-book and gives every heading an
/// `id`, so that the table of contents can link to it.
fn prepare(bundle: &Bundle) -> SourceResult<(Bundle, Vec<Chapter>)> {
    let mut files = (*bundle.files).clone();
    let mut chapters = Vec::new();
    let mut errors = EcoVec::new();

    for (path, file) in &mut files {
        let BundleFile::Document(BundleDocument::Html(doc)) = file else { continue };
        if path.extension() != Some("xhtml") {
            errors.push(error!(
                Span::detached(),
                "EPUB content documents must be XHTML, but `{}` is not",
                path.get_without_slash();
                hint: "use the `.xhtml` extension for HTML documents in an EPUB";
            ));
            continue;
        }

        let mut ids = FxHashSet::default();
        collect_ids(doc.root(), &mut ids);
        let mut headings = Vec::new();
        anchor_headings(doc.root_mut(), &mut ids, &mut headings);

        // A document title that differs from the book's title names the
        // chapter. Otherwise, the first heading does.
        let title = doc.info().title.clone().filter(|title| !title.is_empty());
        let label = match title {
            Some(title) if bundle.info.title.as_ref() != Some(&title) => title,
            _ if !headings.is_empty() => headings.remove(0).text,
            Some(title) => title,
            None => path.file_stem().unwrap_or_default().into(),
        };

        chapters.push(Chapter { path: path.clone(), label, headings });
    }

    if chapters.is_empty() && errors.is_empty() {
        errors.push(error!(
            Span::detached(),
            "an EPUB needs at least one XHTML document";
            hint: "create one with `document(\"chapter.xhtml\")[..]`";
        ));
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let bundle = Bundle {
        files: Arc::new(files),
        introspector: bundle.introspector.clone(),
        info: bundle.info.clone(),
    };

    Ok((bundle, chapters))
}

/// Collects the `id`s of an element and its descendants.
fn collect_ids(elem: &HtmlElement, ids: &mut FxHashSet<EcoString>) {
    if let Some(id) = elem.attrs.get(attr::id) {
        ids.insert(id.clone());
    }
    for child in &elem.children {
        if let HtmlNode::Element(child) = child {
            collect_ids(child, ids);
        }
    }
}

/// Gives headings without an `id` a fresh one and records all headings.
fn anchor_headings(
    elem: &mut HtmlElement,
    ids: &mut FxHashSet<EcoString>,
    headings: &mut Vec<Heading>,
) {
    if let Some(level) = heading_level(elem) {
        let id = match elem.attrs.get(attr::id) {
            Some(id) => id.clone(),
            None => {
                let id = (1..)
                    .map(|i| eco_format!("toc-{i}"))
                    .find(|id| !ids.contains(id))
                    .unwrap();
                ids.insert(id.clone());
                elem.attrs.push(attr::id, id.clone());
                id
            }
        };
        let mut text = EcoString::new();
        collect_text(elem, &mut text);
        headings.push(Heading { level, id, text: collapse_spaces(&text) });
        return;
    }

    for child in elem.children.make_mut() {
        if let HtmlNode::Element(child) = child {
            anchor_headings(child, ids, headings);
        }
    }
}

/// The rank of a heading element.
fn heading_level(elem: &HtmlElement) -> Option<u8> {
    Some(match elem.tag {
        tag::h1 => 1,
        tag::h2 => 2,
        tag::h3 => 3,
        tag::h4 => 4,
        tag::h5 => 5,
        tag::h6 => 6,
        _ => return None,
    })
}

/// Collects the text of an element and its descendants.
fn collect_text(elem: &HtmlElement, text: &mut EcoString) {
    for child in &elem.children {
        match child {
            HtmlNode::Text(piece, _) => text.push_str(piece),
            HtmlNode::Element(child) => collect_text(child, text),
            HtmlNode::Tag(_) | HtmlNode::Frame(_) => {}
        }
    }
}

/// Trims text and collapses whitespace runs into single spaces.
fn collapse_spaces(text: &str) -> EcoString {
    let mut out = EcoString::new();
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Packages the exported files into an EPUB container.
fn package(
    info: &DocumentInfo,
    chapters: &[Chapter],
    fs: &VirtualFs,
    options: &EpubOptions,
) -> StrResult<Vec<u8>> {
    let nav = free_path(fs, "nav", "xhtml");
    let modified = options.modified.or(match info.date {
        Smart::Custom(Some(date)) => Some(date),
        _ => None,
    });

    let mut zip = Zip::new(modified)?;
    // The `mimetype` file must come first and be stored uncompressed, so that
    // tools can recognize the format from the first bytes of the file.
    zip.add("mimetype", b"application/epub+zip", false)?;
    zip.add("META-INF/container.xml", container().as_bytes(), true)?;
    zip.add(
        &format!("{ROOT}/package.opf"),
        opf(info, chapters, fs, &nav, options).as_bytes(),
        true,
    )?;
    zip.add(&format!("{ROOT}/{nav}"), navigation(info, chapters).as_bytes(), true)?;
    for (path, data) in fs {
        zip.add(&format!("{ROOT}/{}", path.get_without_slash()), data.as_slice(), true)?;
    }
    zip.finish()
}

/// Finds a path at the bundle root that no bundle file uses.
fn free_path(fs: &VirtualFs, stem: &str, extension: &str) -> EcoString {
    (0..)
        .map(|i| match i {
            0 => eco_format!("{stem}.{extension}"),
            i => eco_format!("{stem}-{i}.{extension}"),
        })
        .find(|name| {
            VirtualPath::new(name.as_str()).is_ok_and(|path| !fs.contains_key(&path))
        })
        .unwrap()
}

/// Writes the files of the ZIP container.
struct Zip {
    writer: ZipWriter<Cursor<Vec<u8>>>,
    options: SimpleFileOptions,
}

impl Zip {
    fn new(modified: Option<Datetime>) -> StrResult<Self> {
        let mut options = SimpleFileOptions::default();
        // Fixed timestamps keep the output reproducible.
        if let Some(date) = modified
            && let Ok(time) = zip::DateTime::from_date_and_time(
                date.year().and_then(|y| u16::try_from(y).ok()).unwrap_or(1980),
                date.month().unwrap_or(1),
                date.day().unwrap_or(1),
                date.hour().unwrap_or(0),
                date.minute().unwrap_or(0),
                date.second().unwrap_or(0),
            )
        {
            options = options.last_modified_time(time);
        }
        Ok(Self {
            writer: ZipWriter::new(Cursor::new(Vec::new())),
            options,
        })
    }

    fn add(&mut self, name: &str, data: &[u8], compress: bool) -> StrResult<()> {
        let method = if compress {
            CompressionMethod::Deflated
        } else {
            CompressionMethod::Stored
        };
        self.writer
            .start_file(name, self.options.compression_method(method))
            .map_err(|err| eco_format!("failed to write EPUB container ({err})"))?;
        self.writer
            .write_all(data)
            .map_err(|err| eco_format!("failed to write EPUB container ({err})"))
    }

    fn finish(self) -> StrResult<Vec<u8>> {
        self.writer
            .finish()
            .map(Cursor::into_inner)
            .map_err(|err| eco_format!("failed to write EPUB container ({err})"))
    }
}

/// The OCF container file, which points to the package document.
fn container() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n  \
         <rootfiles>\n    \
         <rootfile full-path=\"{ROOT}/package.opf\" media-type=\"application/oebps-package+xml\"/>\n  \
         </rootfiles>\n\
         </container>\n"
    )
}

/// The package document with the metadata, the manifest of all files, and the
/// reading order.
fn opf(
    info: &DocumentInfo,
    chapters: &[Chapter],
    fs: &VirtualFs,
    nav: &str,
    options: &EpubOptions,
) -> String {
    let lang = language(info);
    let title = book_title(info, chapters);
    let identifier = options
        .identifier
        .clone()
        .unwrap_or_else(|| derived_identifier(&title, &info.author, &lang));

    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    writeln!(
        out,
        "<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" \
         unique-identifier=\"pub-id\" xml:lang=\"{}\">",
        Xml(&lang),
    )
    .unwrap();

    out.push_str("  <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n");
    writeln!(
        out,
        "    <dc:identifier id=\"pub-id\">{}</dc:identifier>",
        Xml(&identifier)
    )
    .unwrap();
    writeln!(out, "    <dc:title>{}</dc:title>", Xml(&title)).unwrap();
    writeln!(out, "    <dc:language>{}</dc:language>", Xml(&lang)).unwrap();
    for author in &info.author {
        writeln!(out, "    <dc:creator>{}</dc:creator>", Xml(author)).unwrap();
    }
    if let Some(description) = &info.description {
        writeln!(out, "    <dc:description>{}</dc:description>", Xml(description))
            .unwrap();
    }
    for keyword in &info.keywords {
        writeln!(out, "    <dc:subject>{}</dc:subject>", Xml(keyword)).unwrap();
    }
    if let Smart::Custom(Some(date)) = info.date
        && let Some(date) = w3c_date(date)
    {
        writeln!(out, "    <dc:date>{date}</dc:date>").unwrap();
    }
    let modified = options
        .modified
        .or(match info.date {
            Smart::Custom(Some(date)) => Some(date),
            _ => None,
        })
        .and_then(w3c_datetime)
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".into());
    writeln!(out, "    <meta property=\"dcterms:modified\">{modified}</meta>").unwrap();
    out.push_str("  </metadata>\n");

    out.push_str("  <manifest>\n");
    writeln!(
        out,
        "    <item id=\"nav\" href=\"{}\" media-type=\"application/xhtml+xml\" \
         properties=\"nav\"/>",
        Xml(&href(nav)),
    )
    .unwrap();
    let mut spine = vec![None; chapters.len()];
    for (i, (path, data)) in fs.iter().enumerate() {
        let id = eco_format!("item-{}", i + 1);
        let path_str = path.get_without_slash();
        let media_type = media_type(path);
        write!(
            out,
            "    <item id=\"{id}\" href=\"{}\" media-type=\"{media_type}\"",
            Xml(&href(path_str)),
        )
        .unwrap();
        let properties = properties(media_type, data.as_slice());
        if !properties.is_empty() {
            write!(out, " properties=\"{}\"", properties.join(" ")).unwrap();
        }
        out.push_str("/>\n");
        if let Some(i) = chapters.iter().position(|chapter| chapter.path == *path) {
            spine[i] = Some(id);
        }
    }
    out.push_str("  </manifest>\n");

    out.push_str("  <spine>\n");
    for id in spine.into_iter().flatten() {
        writeln!(out, "    <itemref idref=\"{id}\"/>").unwrap();
    }
    out.push_str("  </spine>\n");
    out.push_str("</package>\n");
    out
}

/// The navigation document with the table of contents.
fn navigation(info: &DocumentInfo, chapters: &[Chapter]) -> String {
    let lang = language(info);
    let (lang_part, region) = match info.locale {
        Smart::Custom(locale) => (locale.lang, locale.region),
        Smart::Auto => (Lang::ENGLISH, None),
    };
    let heading = localized_str(lang_part, region, "outline");
    let title = book_title(info, chapters);

    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n");
    writeln!(
        out,
        "<html xmlns=\"http://www.w3.org/1999/xhtml\" \
         xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"{0}\" xml:lang=\"{0}\">",
        Xml(&lang),
    )
    .unwrap();
    out.push_str("  <head>\n    <meta charset=\"utf-8\"/>\n");
    writeln!(out, "    <title>{}</title>", Xml(&title)).unwrap();
    out.push_str("  </head>\n  <body>\n");
    out.push_str("    <nav epub:type=\"toc\" id=\"toc\">\n");
    writeln!(out, "      <h1>{}</h1>", Xml(heading)).unwrap();
    out.push_str("      <ol>\n");
    for chapter in chapters {
        let file = href(chapter.path.get_without_slash());
        write!(out, "        <li><a href=\"{}\">{}</a>", Xml(&file), Xml(&chapter.label))
            .unwrap();
        if !chapter.headings.is_empty() {
            out.push('\n');
            write_headings(&mut out, &file, &chapter.headings, 5);
            out.push_str("        ");
        }
        out.push_str("</li>\n");
    }
    out.push_str("      </ol>\n    </nav>\n  </body>\n</html>\n");
    out
}

/// Writes headings as a nested list, where each heading contains the following
/// headings of a higher level.
fn write_headings(out: &mut String, file: &str, headings: &[Heading], depth: usize) {
    let indent = "  ".repeat(depth);
    writeln!(out, "{indent}<ol>").unwrap();
    let mut i = 0;
    while i < headings.len() {
        let Heading { level, id, text } = &headings[i];
        let end = headings[i + 1..]
            .iter()
            .position(|heading| heading.level <= *level)
            .map_or(headings.len(), |offset| i + 1 + offset);
        write!(
            out,
            "{indent}  <li><a href=\"{}#{}\">{}</a>",
            Xml(file),
            Xml(id),
            Xml(text)
        )
        .unwrap();
        if end > i + 1 {
            out.push('\n');
            write_headings(out, file, &headings[i + 1..end], depth + 2);
            write!(out, "{indent}  ").unwrap();
        }
        out.push_str("</li>\n");
        i = end;
    }
    writeln!(out, "{indent}</ol>").unwrap();
}

/// The book's title, falling back to the first chapter's label.
fn book_title(info: &DocumentInfo, chapters: &[Chapter]) -> EcoString {
    info.title
        .clone()
        .filter(|title| !title.is_empty())
        .or_else(|| chapters.first().map(|chapter| chapter.label.clone()))
        .unwrap_or_else(|| "Untitled".into())
}

/// The book's language as a BCP 47 tag.
fn language(info: &DocumentInfo) -> EcoString {
    match info.locale {
        Smart::Custom(locale) => match locale.region {
            Some(region) => eco_format!("{}-{}", locale.lang.as_str(), region.as_str()),
            None => locale.lang.as_str().into(),
        },
        Smart::Auto => "en".into(),
    }
}

/// A UUID URN that is stable for one combination of title, authors, and
/// language.
fn derived_identifier(title: &str, authors: &[EcoString], lang: &str) -> EcoString {
    let hash = typst_utils::hash128(&(title, authors, lang));
    // Mark it as a version 8 (custom) UUID with the RFC 9562 variant.
    let bits = (hash & !(0xf << 76) | (0x8 << 76)) & !(0b11 << 62) | (0b10 << 62);
    let hex = format!("{bits:032x}");
    eco_format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32],
    )
}

/// Formats a date as `YYYY-MM-DD`.
fn w3c_date(date: Datetime) -> Option<EcoString> {
    Some(eco_format!("{:04}-{:02}-{:02}", date.year()?, date.month()?, date.day()?))
}

/// Formats a date and time as `YYYY-MM-DDThh:mm:ssZ`.
fn w3c_datetime(date: Datetime) -> Option<EcoString> {
    Some(eco_format!(
        "{}T{:02}:{:02}:{:02}Z",
        w3c_date(date)?,
        date.hour().unwrap_or(0),
        date.minute().unwrap_or(0),
        date.second().unwrap_or(0),
    ))
}

/// The media type of a file in the publication, from its extension.
fn media_type(path: &VirtualPath) -> &'static str {
    let extension = path.extension().unwrap_or_default().to_ascii_lowercase();
    match extension.as_str() {
        "xhtml" => "application/xhtml+xml",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "application/javascript",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "mp3" => "audio/mpeg",
        "mp4" | "m4a" => "audio/mp4",
        "ogg" | "opus" => "audio/ogg",
        "json" => "application/json",
        "xml" => "application/xml",
        "txt" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The manifest properties that EPUB requires for a content document's
/// features.
fn properties(media_type: &str, data: &[u8]) -> Vec<&'static str> {
    let mut properties = Vec::new();
    if media_type != "application/xhtml+xml" {
        return properties;
    }
    let text = std::str::from_utf8(data).unwrap_or_default();
    if text.contains("<math") {
        properties.push("mathml");
    }
    if text.contains("<script") || text.contains("<form") {
        properties.push("scripted");
    }
    if text.contains("<svg") {
        properties.push("svg");
    }
    if text.contains("src=\"http://") || text.contains("src=\"https://") {
        properties.push("remote-resources");
    }
    properties
}

/// Turns a path into a URL path by percent-encoding what URLs don't allow.
fn href(path: &str) -> EcoString {
    let mut out = EcoString::new();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/!$&'()*+,;=:@".contains(&byte) {
            out.push(byte as char);
        } else {
            write!(out, "%{byte:02X}").unwrap();
        }
    }
    out
}

/// Escapes text for XML.
struct Xml<'a>(&'a str);

impl std::fmt::Display for Xml<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for c in self.0.chars() {
            match c {
                '&' => f.write_str("&amp;")?,
                '<' => f.write_str("&lt;")?,
                '>' => f.write_str("&gt;")?,
                '"' => f.write_str("&quot;")?,
                '\'' => f.write_str("&apos;")?,
                c => f.write_char(c)?,
            }
        }
        Ok(())
    }
}
