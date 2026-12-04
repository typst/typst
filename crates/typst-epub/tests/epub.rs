//! Builds e-books from Typst bundles and checks the container's structure.

use std::io::{Cursor, Read};

use roxmltree::{Document, ParsingOptions};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Features, Library, LibraryExt, World};
use typst_bundle::Bundle;
use typst_epub::{EpubOptions, epub};
use zip::ZipArchive;

const BOOK: &str = r#"
#set document(
  title: [My Book],
  author: "Ann",
  date: datetime(year: 2024, month: 5, day: 6),
)
#set text(lang: "de")
#asset("style.css", "p { margin: 0 }")
#document("chapters/one.xhtml", title: [One])[
  #html.h2(id: "start")[Start]
  == Sub & more
  Text with $x^2$.
]
#document("two.xhtml")[
  = Second
  #html.script("let a = 1 < 2;")
]
"#;

#[test]
fn test_epub_container() {
    let files = unzip(&build(BOOK, Some("urn:isbn:9780000000000")));
    let names: Vec<&str> = files.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "mimetype",
            "META-INF/container.xml",
            "EPUB/package.opf",
            "EPUB/nav.xhtml",
            "EPUB/style.css",
            "EPUB/chapters/one.xhtml",
            "EPUB/two.xhtml",
        ],
    );

    let (_, mimetype, stored) = &files[0];
    assert_eq!(mimetype, "application/epub+zip");
    assert!(stored, "the mimetype must not be compressed");

    let container = parse(text(&files, "META-INF/container.xml")).unwrap();
    let rootfile = element(&container, "rootfile");
    assert_eq!(rootfile.attribute("full-path"), Some("EPUB/package.opf"));

    // Every content document must be well-formed XML.
    for name in ["EPUB/chapters/one.xhtml", "EPUB/two.xhtml", "EPUB/nav.xhtml"] {
        parse(text(&files, name)).unwrap();
    }
}

#[test]
fn test_epub_package() {
    let files = unzip(&build(BOOK, Some("urn:isbn:9780000000000")));
    let opf = parse(text(&files, "EPUB/package.opf")).unwrap();

    let meta = |name: &str| element(&opf, name).text().unwrap().to_string();
    assert_eq!(meta("identifier"), "urn:isbn:9780000000000");
    assert_eq!(meta("title"), "My Book");
    assert_eq!(meta("language"), "de");
    assert_eq!(meta("creator"), "Ann");
    assert_eq!(meta("date"), "2024-05-06");
    assert_eq!(meta("meta"), "2025-01-02T03:04:05Z");

    let items: Vec<(&str, &str, &str)> = opf
        .descendants()
        .filter(|node| node.has_tag_name("item"))
        .map(|item| {
            (
                item.attribute("href").unwrap(),
                item.attribute("media-type").unwrap(),
                item.attribute("properties").unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        items,
        [
            ("nav.xhtml", "application/xhtml+xml", "nav"),
            ("style.css", "text/css", ""),
            ("chapters/one.xhtml", "application/xhtml+xml", "mathml"),
            ("two.xhtml", "application/xhtml+xml", "scripted"),
        ],
    );

    let id_of = |href: &str| {
        opf.descendants()
            .find(|node| node.attribute("href") == Some(href))
            .and_then(|node| node.attribute("id"))
            .unwrap()
    };
    let spine: Vec<&str> = opf
        .descendants()
        .filter(|node| node.has_tag_name("itemref"))
        .map(|node| node.attribute("idref").unwrap())
        .collect();
    assert_eq!(spine, [id_of("chapters/one.xhtml"), id_of("two.xhtml")]);
}

#[test]
fn test_epub_navigation() {
    let files = unzip(&build(BOOK, None));
    let nav = parse(text(&files, "EPUB/nav.xhtml")).unwrap();
    assert_eq!(element(&nav, "h1").text(), Some("Inhaltsverzeichnis"));

    let links: Vec<(&str, &str)> = nav
        .descendants()
        .filter(|node| node.has_tag_name("a"))
        .map(|a| (a.attribute("href").unwrap(), a.text().unwrap()))
        .collect();
    assert_eq!(
        links,
        [
            ("chapters/one.xhtml", "One"),
            ("chapters/one.xhtml#start", "Start"),
            ("chapters/one.xhtml#toc-1", "Sub & more"),
            ("two.xhtml", "Second"),
        ],
    );

    // The subheading is nested below its heading.
    let sub = nav
        .descendants()
        .find(|node| node.attribute("href") == Some("chapters/one.xhtml#toc-1"))
        .unwrap();
    let depth = sub.ancestors().filter(|node| node.has_tag_name("ol")).count();
    assert_eq!(depth, 3);

    // The links point to the ids that were added to the headings.
    let one = parse(text(&files, "EPUB/chapters/one.xhtml")).unwrap();
    let heading = one.descendants().find(|node| node.attribute("id") == Some("toc-1"));
    assert!(heading.is_some_and(|node| node.has_tag_name("h3")));
}

#[test]
fn test_epub_identifier_is_stable() {
    let first = build(BOOK, None);
    assert_eq!(first, build(BOOK, None));

    let files = unzip(&first);
    let opf = parse(text(&files, "EPUB/package.opf")).unwrap();
    let identifier = element(&opf, "identifier").text().unwrap();
    assert!(identifier.starts_with("urn:uuid:"), "{identifier}");
    assert_eq!(identifier.len(), "urn:uuid:".len() + 36);
}

#[test]
fn test_epub_requires_xhtml() {
    let source = r#"#document("index.html")[= Hi]"#;
    let errors = compile_epub(source, None).unwrap_err();
    assert_eq!(
        errors[0].message,
        "EPUB content documents must be XHTML, but `index.html` is not",
    );
}

#[test]
fn test_epub_requires_a_document() {
    let errors = compile_epub(r#"#asset("a.css", "")"#, None).unwrap_err();
    assert_eq!(errors[0].message, "an EPUB needs at least one XHTML document");
}

/// Compiles the source as a bundle and exports it as an EPUB.
fn build(source: &str, identifier: Option<&str>) -> Vec<u8> {
    compile_epub(source, identifier).unwrap()
}

fn compile_epub(
    source: &str,
    identifier: Option<&str>,
) -> typst::diag::SourceResult<Vec<u8>> {
    let world = TestWorld::new(source);
    let bundle = typst::compile::<Bundle>(&world).output?;
    let options = EpubOptions {
        identifier: identifier.map(Into::into),
        modified: Datetime::from_ymd_hms(2025, 1, 2, 3, 4, 5),
        ..Default::default()
    };
    epub(&bundle, &options).output
}

/// Reads the container's files with their content and whether they are
/// stored uncompressed.
fn unzip(data: &[u8]) -> Vec<(String, String, bool)> {
    let mut archive = ZipArchive::new(Cursor::new(data)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut content = String::new();
            file.read_to_string(&mut content).unwrap();
            let stored = file.compression() == zip::CompressionMethod::Stored;
            (file.name().to_string(), content, stored)
        })
        .collect()
}

/// Parses XML that may have a document type declaration.
fn parse(text: &str) -> Result<Document<'_>, roxmltree::Error> {
    let options = ParsingOptions { allow_dtd: true, ..Default::default() };
    Document::parse_with_options(text, options)
}

fn text<'a>(files: &'a [(String, String, bool)], name: &str) -> &'a str {
    &files.iter().find(|(file, ..)| file == name).unwrap().1
}

fn element<'a, 'input>(
    doc: &'a Document<'input>,
    name: &str,
) -> roxmltree::Node<'a, 'input> {
    doc.descendants().find(|node| node.has_tag_name(name)).unwrap()
}

struct TestWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    font: Font,
    source: Source,
}

impl TestWorld {
    fn new(text: &str) -> Self {
        let data = typst_assets::fonts().next().unwrap();
        let font = Font::new(Bytes::new(data), 0).unwrap();
        let book = FontBook::from_fonts([&font]);
        let id =
            RootedPath::new(VirtualRoot::Project, VirtualPath::new("main.typ").unwrap())
                .intern();
        Self {
            library: LazyHash::new(
                Library::builder([typst_html::FORMAT, typst_bundle::FORMAT])
                    .with_features(Features::all())
                    .build(),
            ),
            book: LazyHash::new(book),
            font,
            source: Source::new(id, text),
        }
    }
}

impl World for TestWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound(id.vpath().get_without_slash().into()))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        Err(FileError::NotFound(id.vpath().get_without_slash().into()))
    }

    fn font(&self, _: usize) -> Option<Font> {
        Some(self.font.clone())
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}
