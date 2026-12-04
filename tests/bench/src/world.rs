//! The world the in-process backend compiles in.

use std::path::{Path, PathBuf};

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::datetime::Time;
use typst_kit::files::{FileLoader, FileStore, FsRoot};
use typst_kit::fonts::FontStore;

/// The name of the entry point every case writes.
pub const MAIN: &str = "main.typ";

/// A world over one case directory.
///
/// Fonts are limited to the ones embedded in `typst-assets`, which is the set
/// the CLI uses with `--ignore-system-fonts`. The date is fixed. Together this
/// makes results independent of the machine and identical across backends.
pub struct BenchWorld {
    library: LazyHash<Library>,
    fonts: FontStore,
    files: FileStore<ProjectFiles>,
    /// The main source is held here so that edits can modify it in place.
    main: Source,
    now: Time,
}

impl BenchWorld {
    /// Creates a world that serves files from `root` and compiles `main.typ`.
    pub fn new(root: &Path) -> Result<Self, String> {
        let path = root.join(MAIN);
        let text = std::fs::read_to_string(&path)
            .map_err(|err| format!("cannot read {}: {err}", path.display()))?;
        let id = main_id();

        let library = Library::builder([typst_pdf::FORMAT]).build();
        let mut fonts = FontStore::new();
        fonts.extend(typst_kit::fonts::embedded());
        let date = Datetime::from_ymd_hms(2025, 1, 1, 12, 0, 0).expect("valid date");

        Ok(Self {
            library: LazyHash::new(library),
            fonts,
            files: FileStore::new(ProjectFiles(FsRoot::new(root.to_path_buf()))),
            main: Source::new(id, text),
            now: Time::fixed(date).expect("date has a day"),
        })
    }

    /// The current text of the main source.
    pub fn main_text(&self) -> &str {
        self.main.text()
    }

    /// Replaces the text of the main source, as an editor would.
    pub fn edit_main(&mut self, text: &str) {
        self.main.replace(text);
    }
}

fn main_id() -> FileId {
    RootedPath::new(VirtualRoot::Project, VirtualPath::new(MAIN).expect("valid path"))
        .intern()
}

impl World for BenchWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() { Ok(self.main.clone()) } else { self.files.source(id) }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main.id() {
            Ok(Bytes::from_string(self.main.clone()))
        } else {
            self.files.file(id)
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        self.now.today(offset)
    }
}

/// Loads project files from a directory. Packages are not supported.
struct ProjectFiles(FsRoot);

impl FileLoader for ProjectFiles {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        match id.root() {
            VirtualRoot::Project => self.0.load(id.vpath()),
            VirtualRoot::Package(_) => {
                Err(FileError::NotFound(PathBuf::from(id.vpath().get_without_slash())))
            }
        }
    }
}
