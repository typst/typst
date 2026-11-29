use std::fmt::Write;
use std::io::Cursor;

use typst::World;
use typst::foundations::Smart;
use typst::introspection::{Location, Tag};
use typst::layout::{Frame, FrameItem};
use typst::model::{Document, DocumentInfo};
use typst_layout::PagedDocument;
use typst_render::{PngFormat, RenderOptions};

use crate::collect::Test;
use crate::world::TestWorld;

/// We don't want to panic when there is a failure.
macro_rules! test_eq {
    ($sink:expr, $lhs:expr, $rhs:expr) => {
        if $lhs != $rhs {
            writeln!(&mut $sink, "{:?} != {:?}", $lhs, $rhs).unwrap();
        }
    };
}

/// Run special checks for specific tests for which it is not worth it to create
/// custom annotations.
pub fn check(test: &Test, world: &TestWorld, doc: Option<&PagedDocument>) -> String {
    let mut sink = String::new();
    match test.name.as_str() {
        "document-set-author-date" => {
            let info = info(doc);
            test_eq!(sink, info.author, ["A", "B"]);
            test_eq!(sink, info.date, Smart::Custom(world.today(None)));
        }
        "document-set-full-metadata" | "page-fill-none" => {
            if let Some(doc) = doc {
                if let Err(message) =
                    check_png_metadata(doc, test.name == "document-set-full-metadata")
                {
                    sink.push_str(&message);
                }
            } else {
                sink.push_str("missing document");
            }
        }
        "issue-4065-document-context" => {
            let info = info(doc);
            test_eq!(sink, info.title.as_deref(), Some("Top level"));
        }
        "issue-4769-document-context-conditional" => {
            let info = info(doc);
            test_eq!(sink, info.author, ["Changed"]);
            test_eq!(sink, info.title.as_deref(), Some("Alternative"));
        }
        "tags-grouping" | "tags-textual" => {
            if let Some(doc) = doc {
                if let Err(message) = check_balanced(doc) {
                    sink.push_str(message);
                }
            } else {
                sink.push_str("missing document");
            }
        }
        _ => {}
    }
    sink
}

/// Extract the document information.
fn info(doc: Option<&PagedDocument>) -> DocumentInfo {
    doc.map(|doc| doc.info().clone()).unwrap_or_default()
}

/// Check that PNG export embeds the expected iTXt metadata chunks.
fn check_png_metadata(doc: &PagedDocument, has_metadata: bool) -> Result<(), String> {
    let page = doc.pages().first().ok_or("missing page")?;
    let options = RenderOptions::default().resolve(doc.options().get::<PngFormat>());
    let pixmap = typst_render::render(page, &options);
    let png = typst_render::encode_png(&pixmap, doc.info(), &options)
        .map_err(|err| format!("failed to encode PNG: {err}"))?;

    let decoder = png::Decoder::new(Cursor::new(png.as_slice()));
    let reader = decoder
        .read_info()
        .map_err(|err| format!("failed to read PNG: {err}"))?;
    let info = reader.info();

    let expect = |keyword: &str, language: &str| {
        info.utf8_text
            .iter()
            .filter(|chunk| chunk.keyword == keyword && chunk.language_tag == language)
            .map(|chunk| chunk.get_text().expect("failed to decode PNG iTXt"))
            .collect::<Vec<_>>()
    };

    let mut errors = String::new();
    if has_metadata {
        test_eq!(errors, expect("Title", "en"), ["Hope"]);
        test_eq!(errors, expect("Author", "en"), ["Alice", "Bob"]);
        test_eq!(errors, expect("Description", "en"), ["Here lies my hopes and dreams."]);
        test_eq!(errors, expect("Creation Time", "en"), ["2002-08-11T00:00:00Z"]);
        test_eq!(
            errors,
            expect("Software", "en"),
            [format!("Typst {}", typst::utils::version().raw())]
        );
        test_eq!(
            errors,
            info.utf8_text.iter().any(|chunk| chunk.keyword == "Comment"),
            false
        );
    } else {
        test_eq!(
            errors,
            info.utf8_text.iter().any(|chunk| chunk.keyword == "Software"),
            false
        );
    }

    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Naive check for whether tags are balanced in the document.
///
/// This is kept minimal for now: It does not handle groups with parents and
/// does not print useful debugging information. This is currently only run for
/// specific tests that are known not to have those. We might want to extend
/// this to the whole test suite in the future. Then we'll need to handle
/// insertions and provide a better debugging experience. However, there are
/// scenarios that are inherently (and correctly) unbalanced and we'd need some
/// way to opt out for those (via something like `large`).
fn check_balanced(doc: &PagedDocument) -> Result<(), &'static str> {
    fn visit(stack: &mut Vec<Location>, frame: &Frame) -> Result<(), &'static str> {
        for (_, item) in frame.items() {
            match item {
                FrameItem::Tag(tag) => match tag {
                    Tag::Start(..) => stack.push(tag.location()),
                    Tag::End(..) => {
                        if stack.pop() != Some(tag.location()) {
                            return Err("tags are unbalanced");
                        }
                    }
                },
                FrameItem::Group(group) => {
                    if group.parent.is_some() {
                        return Err("groups with parents are not supported");
                    }
                    visit(stack, &group.frame)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    let mut stack = Vec::new();
    doc.pages().iter().try_for_each(|page| visit(&mut stack, &page.frame))
}
