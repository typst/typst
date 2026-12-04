//! Fonts that are downloaded when a document first uses them.
//!
//! A [`FontRegistry`] provides a catalog of font families and the font files
//! themselves. By default, the catalog comes from the [Fontsource API] and the
//! files from the [Google Fonts repository], so every family is licensed under
//! the OFL, the Apache License, or the Ubuntu Font License.
//!
//! [`RemoteFonts::catalog`] yields one entry per style and weight of each
//! family. Add them to a [`FontStore`](super::FontStore) with
//! [`push_explicit`](super::FontStore::push_explicit) so that they are only
//! downloaded when a document names their family, never during font fallback.
//!
//! [Fontsource API]: https://fontsource.org/docs/api/introduction
//! [Google Fonts repository]: https://github.com/google/fonts

use std::any::Any;
use std::collections::HashMap;
use std::fmt::{self, Display, Formatter};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime};

use ecow::eco_format;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use typst_library::diag::StrResult;
use typst_library::foundations::Bytes;
use typst_library::text::{
    Coverage, Font, FontFlags, FontInfo, FontStretch, FontStyle, FontVariant, FontWeight,
};

use super::FontSource;
use crate::downloader::Downloader;

/// How long a cached catalog is used before it is downloaded again.
const CATALOG_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Where the catalog and the font files come from.
#[derive(Debug, Clone, PartialEq)]
pub struct FontRegistry {
    /// The catalog of families, in the format of the Fontsource `/v1/fonts`
    /// endpoint.
    catalog: Location,
    /// The base under which each family's files live, laid out like the
    /// Google Fonts repository: `<license>/<family>/METADATA.pb` next to the
    /// family's font files.
    files: Location,
}

impl FontRegistry {
    /// The catalog of the default registry.
    pub const CATALOG_URL: &str = "https://api.fontsource.org/v1/fonts";

    /// The base URL for the font files of the default registry.
    pub const FILES_URL: &str = "https://cdn.jsdelivr.net/gh/google/fonts@main";

    /// A mirror at a URL or in a local directory.
    ///
    /// The mirror serves the catalog as `index.json` and the font files laid
    /// out like the Google Fonts repository. A checkout of that repository
    /// plus a copy of the Fontsource catalog is a complete mirror. Local
    /// mirrors are read in place and never cached.
    pub fn mirror(location: &str) -> Self {
        let files = Location::parse(location);
        Self { catalog: files.join("index.json"), files }
    }

    /// Whether this registry reads from the network.
    fn is_web(&self) -> bool {
        matches!(self.catalog, Location::Web(_))
    }
}

impl Default for FontRegistry {
    fn default() -> Self {
        Self {
            catalog: Location::Web(Self::CATALOG_URL.into()),
            files: Location::Web(Self::FILES_URL.into()),
        }
    }
}

/// A file on the web or on disk.
#[derive(Debug, Clone, PartialEq)]
enum Location {
    Web(String),
    Dir(PathBuf),
}

impl Location {
    fn parse(location: &str) -> Self {
        if location.starts_with("https://") || location.starts_with("http://") {
            Self::Web(location.trim_end_matches('/').into())
        } else {
            Self::Dir(location.into())
        }
    }

    /// Appends a relative `/`-separated path.
    fn join(&self, path: &str) -> Self {
        match self {
            Self::Web(url) => {
                let encoded: Vec<String> = path.split('/').map(encode_segment).collect();
                Self::Web(format!("{url}/{}", encoded.join("/")))
            }
            Self::Dir(dir) => Self::Dir(dir.join(path)),
        }
    }

    fn read(&self, downloader: &dyn Downloader, key: &dyn Any) -> io::Result<Vec<u8>> {
        match self {
            Self::Web(url) => downloader.download(key, url),
            Self::Dir(path) => fs::read(path),
        }
    }
}

impl Display for Location {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Self::Web(url) => f.write_str(url),
            Self::Dir(path) => path.display().fmt(f),
        }
    }
}

/// Percent-encodes the characters that variable font file names contain,
/// such as the brackets in `Inter[opsz,wght].ttf`.
fn encode_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The key under which the catalog download is reported to the downloader.
pub const CATALOG_KEY: &str = "font catalog";

/// The key under which a family's metadata download is reported to the
/// downloader.
pub const METADATA_KEY: &str = "font metadata";

/// The key under which a font file download is reported to the downloader.
#[derive(Debug, Clone, PartialEq)]
pub struct FontDownload {
    /// The family the file belongs to.
    pub family: String,
    /// The name of the font file.
    pub file: String,
}

impl Display for FontDownload {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "{} ({})", self.family, self.file)
    }
}

/// Provides fonts from a [`FontRegistry`], caching downloads on disk.
pub struct RemoteFonts(Shared);

/// State shared by all fonts of a catalog.
struct Shared {
    downloader: Box<dyn Downloader>,
    registry: FontRegistry,
    cache: Option<PathBuf>,
    warn: Box<dyn Fn(&str) + Send + Sync>,
}

impl RemoteFonts {
    /// Creates a font provider that downloads from the given registry and
    /// keeps downloads in the `cache` directory, if any.
    pub fn new(
        downloader: impl Downloader,
        registry: FontRegistry,
        cache: Option<PathBuf>,
    ) -> Self {
        Self(Shared {
            downloader: Box::new(downloader),
            registry,
            cache,
            warn: Box::new(|_| {}),
        })
    }

    /// Reports problems that are not fatal, such as a failed font download, to
    /// the given function.
    ///
    /// Font loading cannot fail with an error, so without this, a failed
    /// download only shows as a missing font.
    pub fn with_warnings(mut self, warn: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.0.warn = Box::new(warn);
        self
    }

    /// The standard font cache directory.
    ///
    /// - `$XDG_CACHE_HOME/typst/fonts` or `~/.cache/typst/fonts` on Linux
    /// - `~/Library/Caches/typst/fonts` on macOS
    /// - `%LOCALAPPDATA%/typst/fonts` on Windows
    pub fn system_cache() -> Option<PathBuf> {
        dirs::cache_dir().map(|dir| dir.join("typst").join("fonts"))
    }

    /// Loads the catalog and yields one font per family, style, and weight.
    ///
    /// The catalog is served from the cache while it is younger than a week.
    /// If it cannot be refreshed, for example offline, a stale cached catalog
    /// is used instead.
    pub fn catalog(self) -> StrResult<Vec<(RemoteFont, FontInfo)>> {
        let catalog = self.0.load_catalog()?;
        let shared = Arc::new(self.0);
        let mut fonts = Vec::new();
        for family in catalog {
            let shared_family = Arc::new(RemoteFamily {
                name: family.name,
                path: family.path,
                shared: shared.clone(),
                files: OnceLock::new(),
                fonts: Mutex::new(HashMap::new()),
            });
            for &style in &family.styles {
                for &weight in &family.weights {
                    let variant = FontVariant::new(style, weight, FontStretch::NORMAL);
                    let info = FontInfo {
                        family: shared_family.name.clone(),
                        variant,
                        flags: FontFlags::empty(),
                        axes: vec![],
                        coverage: Coverage::default(),
                    };
                    let font = RemoteFont { family: shared_family.clone(), variant };
                    fonts.push((font, info));
                }
            }
        }
        Ok(fonts)
    }
}

impl Shared {
    fn load_catalog(&self) -> StrResult<Vec<CatalogFamily>> {
        let cached = self.cache_path("index.json").filter(|_| self.registry.is_web());
        let fresh = cached.as_deref().filter(|path| is_fresh(path));
        if let Some(families) = fresh.and_then(read_cached_catalog) {
            return Ok(families);
        }

        match self.fetch_catalog() {
            Ok(families) => {
                if let Some(path) = &cached
                    && let Ok(json) = serde_json::to_vec(&families)
                {
                    write_atomic(path, &json).ok();
                }
                Ok(families)
            }
            Err(err) => match cached.as_deref().and_then(read_cached_catalog) {
                Some(families) => {
                    (self.warn)(&format!("{err}, using the cached font catalog"));
                    Ok(families)
                }
                None => Err(err),
            },
        }
    }

    fn fetch_catalog(&self) -> StrResult<Vec<CatalogFamily>> {
        let location = &self.registry.catalog;
        let data = location.read(&*self.downloader, &CATALOG_KEY).map_err(|err| {
            eco_format!("failed to fetch font catalog from {location} ({err})")
        })?;
        let entries: Vec<FontsourceEntry> = serde_json::from_slice(&data)
            .map_err(|err| eco_format!("failed to parse font catalog ({err})"))?;
        Ok(entries.into_iter().filter_map(FontsourceEntry::into_family).collect())
    }

    /// Reads a file relative to the registry's file base, from the cache if
    /// possible.
    fn obtain(&self, path: &str, key: &dyn Any) -> io::Result<Vec<u8>> {
        let cached = self
            .cache_path(&format!("files/{path}"))
            .filter(|_| self.registry.is_web());
        if let Some(cached) = &cached
            && let Ok(data) = fs::read(cached)
        {
            return Ok(data);
        }

        let data = self.registry.files.join(path).read(&*self.downloader, key)?;
        if let Some(cached) = &cached {
            write_atomic(cached, &data).ok();
        }
        Ok(data)
    }

    fn cache_path(&self, path: &str) -> Option<PathBuf> {
        self.cache.as_ref().map(|cache| cache.join(path))
    }
}

fn is_fresh(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age < CATALOG_MAX_AGE)
}

fn read_cached_catalog(path: &Path) -> Option<Vec<CatalogFamily>> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Writes a file such that concurrent readers never see partial data.
fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!(".{}-{n}.part", std::process::id()));
    fs::write(&temp, data)?;
    fs::rename(&temp, path).inspect_err(|_| {
        fs::remove_file(&temp).ok();
    })
}

/// A family in the cached catalog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct CatalogFamily {
    /// The family name, e.g. `Noto Sans JP`.
    name: String,
    /// The family's directory below the registry's file base, e.g.
    /// `ofl/notosansjp`.
    path: String,
    /// The styles the family offers in each of its weights.
    styles: Vec<FontStyle>,
    /// The weights the family offers in each of its styles.
    weights: Vec<FontWeight>,
}

/// An entry of the Fontsource catalog, reduced to the fields we use.
#[derive(Deserialize)]
struct FontsourceEntry {
    id: String,
    family: String,
    weights: Vec<u16>,
    styles: Vec<String>,
    license: String,
    #[serde(rename = "type")]
    kind: String,
}

impl FontsourceEntry {
    /// Keeps only families whose files are in the Google Fonts repository,
    /// where the directory name is the Fontsource ID without dashes.
    fn into_family(self) -> Option<CatalogFamily> {
        if self.kind != "google" {
            return None;
        }

        let license = match self.license.as_str() {
            "OFL-1.1" => "ofl",
            "Apache-2.0" => "apache",
            "UFL-1.0" => "ufl",
            _ => return None,
        };

        let dir: String = self.id.chars().filter(|&c| c != '-').collect();
        if dir.is_empty()
            || !dir.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        {
            return None;
        }

        let styles: Vec<FontStyle> =
            self.styles.iter().filter_map(|s| parse_style(s)).collect();
        if styles.is_empty() || self.weights.is_empty() {
            return None;
        }

        Some(CatalogFamily {
            name: self.family,
            path: format!("{license}/{dir}"),
            styles,
            weights: self.weights.into_iter().map(FontWeight::from_number).collect(),
        })
    }
}

fn parse_style(style: &str) -> Option<FontStyle> {
    match style {
        "normal" => Some(FontStyle::Normal),
        "italic" => Some(FontStyle::Italic),
        "oblique" => Some(FontStyle::Oblique),
        _ => None,
    }
}

/// A font from the catalog that is downloaded when first loaded.
pub struct RemoteFont {
    family: Arc<RemoteFamily>,
    variant: FontVariant,
}

impl RemoteFont {
    /// The name of the family this font belongs to.
    pub fn family(&self) -> &str {
        &self.family.name
    }
}

impl fmt::Debug for RemoteFont {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        f.debug_struct("RemoteFont")
            .field("family", &self.family.name)
            .field("variant", &self.variant)
            .finish()
    }
}

impl FontSource for RemoteFont {
    fn load(&self) -> Option<Font> {
        let _scope = typst_timing::TimingScope::new("load remote font");
        let files = self.family.files()?;
        let file = pick_file(files, self.variant)?;
        self.family.font(&file.filename)
    }
}

/// A family whose metadata and fonts are loaded at most once and shared by all
/// of its [`RemoteFont`]s.
struct RemoteFamily {
    name: String,
    path: String,
    shared: Arc<Shared>,
    files: OnceLock<Option<Vec<FontFile>>>,
    /// Loaded fonts by file name. Different weights of a variable font share
    /// one file and thus one font.
    fonts: Mutex<HashMap<String, Option<Font>>>,
}

impl RemoteFamily {
    fn files(&self) -> Option<&[FontFile]> {
        self.files
            .get_or_init(|| {
                let path = format!("{}/METADATA.pb", self.path);
                match self.shared.obtain(&path, &METADATA_KEY) {
                    Ok(data) => Some(parse_metadata(&String::from_utf8_lossy(&data))),
                    Err(err) => {
                        self.warn(&format!("failed to fetch font metadata ({err})"));
                        None
                    }
                }
            })
            .as_deref()
    }

    fn font(&self, filename: &str) -> Option<Font> {
        let mut fonts = self.fonts.lock();
        fonts
            .entry(filename.into())
            .or_insert_with(|| {
                let path = format!("{}/{filename}", self.path);
                let key =
                    FontDownload { family: self.name.clone(), file: filename.into() };
                let data = match self.shared.obtain(&path, &key) {
                    Ok(data) => data,
                    Err(err) => {
                        self.warn(&format!("failed to download {filename} ({err})"));
                        return None;
                    }
                };
                let font = Font::new(Bytes::new(data), 0);
                if font.is_none() {
                    self.warn(&format!("failed to parse {filename}"));
                }
                font
            })
            .clone()
    }

    fn warn(&self, message: &str) {
        (self.shared.warn)(&format!("font family {}: {message}", self.name));
    }
}

/// A font file of a family, as listed in its `METADATA.pb`.
#[derive(Debug, Clone, PartialEq)]
struct FontFile {
    style: FontStyle,
    weight: FontWeight,
    filename: String,
}

/// Picks the file whose style and weight are closest to the variant. A
/// variable font is listed with its default weight, but serves all weights.
fn pick_file(files: &[FontFile], variant: FontVariant) -> Option<&FontFile> {
    files.iter().min_by_key(|file| {
        let variable = file.filename.contains('[');
        let weight = if variable { 0 } else { file.weight.distance(variant.weight) };
        (file.style.distance(variant.style), weight)
    })
}

/// Extracts the `fonts { ... }` blocks of a Google Fonts `METADATA.pb`, which
/// is a protocol buffer in text format.
fn parse_metadata(text: &str) -> Vec<FontFile> {
    let mut files = Vec::new();
    let mut current: Option<(Option<FontStyle>, Option<FontWeight>, Option<String>)> =
        None;
    for line in text.lines().map(str::trim) {
        if line == "fonts {" {
            current = Some((None, None, None));
        } else if line == "}" {
            if let Some((Some(style), Some(weight), Some(filename))) = current.take() {
                files.push(FontFile { style, weight, filename });
            }
        } else if let Some((style, weight, filename)) = &mut current
            && let Some((key, value)) = line.split_once(':')
        {
            let value = value.trim().trim_matches('"');
            match key.trim() {
                "style" => *style = parse_style(value),
                "weight" => *weight = value.parse().ok().map(FontWeight::from_number),
                "filename" if is_plain_file_name(value) => *filename = Some(value.into()),
                _ => {}
            }
        }
    }
    files
}

/// Whether a file name from the network is safe to join onto a path.
fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':'])
}

#[cfg(test)]
mod tests {
    use std::any::Any;
    use std::io::{self, Read};
    use std::sync::Arc;

    use parking_lot::Mutex;

    use super::*;

    const INTER_METADATA: &str = r#"name: "Inter"
license: "OFL"
fonts {
  name: "Inter"
  style: "normal"
  weight: 400
  filename: "Inter[opsz,wght].ttf"
}
fonts {
  name: "Inter"
  style: "italic"
  weight: 400
  filename: "Inter-Italic[opsz,wght].ttf"
}
axes {
  tag: "wght"
  min_value: 100.0
  max_value: 900.0
}
source {
  files {
    source_file: "Inter[opsz,wght].ttf"
  }
}
"#;

    const CATALOG: &str = r#"[
        {"id": "inter", "family": "Inter", "weights": [400, 700],
         "styles": ["normal", "italic"], "license": "OFL-1.1", "type": "google"},
        {"id": "noto-sans-jp", "family": "Noto Sans JP", "weights": [400],
         "styles": ["normal"], "license": "OFL-1.1", "type": "google"},
        {"id": "other-font", "family": "Other", "weights": [400],
         "styles": ["normal"], "license": "OFL-1.1", "type": "other"},
        {"id": "proprietary", "family": "Proprietary", "weights": [400],
         "styles": ["normal"], "license": "Commercial", "type": "google"}
    ]"#;

    /// Serves canned responses and records every requested URL.
    #[derive(Clone, Default)]
    struct FakeDownloader {
        files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
        requests: Arc<Mutex<Vec<String>>>,
    }

    impl FakeDownloader {
        fn serve(&self, url: &str, data: impl Into<Vec<u8>>) {
            self.files.lock().insert(url.into(), data.into());
        }

        fn requests(&self) -> Vec<String> {
            self.requests.lock().clone()
        }
    }

    impl Downloader for FakeDownloader {
        fn stream(
            &self,
            _: &dyn Any,
            url: &str,
        ) -> io::Result<(Option<usize>, Box<dyn Read>)> {
            self.requests.lock().push(url.into());
            let data =
                self.files.lock().get(url).cloned().ok_or(io::ErrorKind::NotFound)?;
            Ok((Some(data.len()), Box::new(io::Cursor::new(data))))
        }
    }

    fn files_url(path: &str) -> String {
        format!("{}/{path}", FontRegistry::FILES_URL)
    }

    fn test_font() -> &'static [u8] {
        typst_dev_assets::fonts().next().unwrap()
    }

    /// A downloader that serves the catalog and Inter.
    fn inter_downloader() -> FakeDownloader {
        let downloader = FakeDownloader::default();
        downloader.serve(FontRegistry::CATALOG_URL, CATALOG);
        downloader.serve(&files_url("ofl/inter/METADATA.pb"), INTER_METADATA);
        downloader.serve(&files_url("ofl/inter/Inter%5Bopsz%2Cwght%5D.ttf"), test_font());
        downloader
    }

    fn variant(style: FontStyle, weight: u16) -> FontVariant {
        FontVariant::new(style, FontWeight::from_number(weight), FontStretch::NORMAL)
    }

    #[test]
    fn test_catalog_keeps_freely_licensed_google_families() {
        let remote = RemoteFonts::new(inter_downloader(), FontRegistry::default(), None);
        let catalog = remote.catalog().unwrap();
        let entries: Vec<_> = catalog
            .iter()
            .map(|(font, info)| {
                (font.family.path.as_str(), info.family.as_str(), info.variant)
            })
            .collect();
        assert_eq!(
            entries,
            [
                ("ofl/inter", "Inter", variant(FontStyle::Normal, 400)),
                ("ofl/inter", "Inter", variant(FontStyle::Normal, 700)),
                ("ofl/inter", "Inter", variant(FontStyle::Italic, 400)),
                ("ofl/inter", "Inter", variant(FontStyle::Italic, 700)),
                ("ofl/notosansjp", "Noto Sans JP", variant(FontStyle::Normal, 400)),
            ]
        );
    }

    #[test]
    fn test_weights_of_a_variable_font_share_one_download() {
        let downloader = inter_downloader();
        let remote = RemoteFonts::new(downloader.clone(), FontRegistry::default(), None);
        let catalog = remote.catalog().unwrap();
        let regular = catalog[0].0.load().unwrap();
        let bold = catalog[1].0.load().unwrap();
        assert_eq!(regular, bold);
        assert_eq!(
            downloader.requests(),
            [
                FontRegistry::CATALOG_URL.to_string(),
                files_url("ofl/inter/METADATA.pb"),
                files_url("ofl/inter/Inter%5Bopsz%2Cwght%5D.ttf"),
            ]
        );
    }

    #[test]
    fn test_downloads_are_cached_on_disk() {
        let cache = tempfile::tempdir().unwrap();
        let first = inter_downloader();
        let remote = RemoteFonts::new(
            first.clone(),
            FontRegistry::default(),
            Some(cache.path().into()),
        );
        assert!(remote.catalog().unwrap()[0].0.load().is_some());
        assert_eq!(first.requests().len(), 3);

        let offline = FakeDownloader::default();
        let remote = RemoteFonts::new(
            offline.clone(),
            FontRegistry::default(),
            Some(cache.path().into()),
        );
        assert!(remote.catalog().unwrap()[0].0.load().is_some());
        assert_eq!(offline.requests(), Vec::<String>::new());
    }

    #[test]
    fn test_stale_catalog_is_used_offline() {
        let cache = tempfile::tempdir().unwrap();
        let remote = RemoteFonts::new(
            inter_downloader(),
            FontRegistry::default(),
            Some(cache.path().into()),
        );
        let expected = remote.catalog().unwrap().len();

        let index = cache.path().join("index.json");
        let old = SystemTime::now() - CATALOG_MAX_AGE * 2;
        fs::File::options()
            .write(true)
            .open(&index)
            .unwrap()
            .set_modified(old)
            .unwrap();

        let warnings = Arc::new(Mutex::new(Vec::new()));
        let sink = warnings.clone();
        let offline = FakeDownloader::default();
        let remote = RemoteFonts::new(
            offline.clone(),
            FontRegistry::default(),
            Some(cache.path().into()),
        )
        .with_warnings(move |message| sink.lock().push(message.to_string()));
        assert_eq!(remote.catalog().unwrap().len(), expected);
        assert_eq!(offline.requests(), [FontRegistry::CATALOG_URL.to_string()]);
        assert_eq!(warnings.lock().len(), 1);
        assert!(warnings.lock()[0].ends_with("using the cached font catalog"));
    }

    #[test]
    fn test_catalog_without_network_or_cache_is_an_error() {
        let remote =
            RemoteFonts::new(FakeDownloader::default(), FontRegistry::default(), None);
        let err = remote.catalog().unwrap_err();
        assert!(err.starts_with("failed to fetch font catalog"), "{err}");
    }

    #[test]
    fn test_failed_download_is_reported() {
        let downloader = FakeDownloader::default();
        downloader.serve(FontRegistry::CATALOG_URL, CATALOG);
        let warnings = Arc::new(Mutex::new(Vec::new()));
        let sink = warnings.clone();
        let remote = RemoteFonts::new(downloader, FontRegistry::default(), None)
            .with_warnings(move |message| sink.lock().push(message.to_string()));
        let catalog = remote.catalog().unwrap();
        assert!(catalog[0].0.load().is_none());
        assert!(catalog[1].0.load().is_none());
        assert_eq!(
            *warnings.lock(),
            ["font family Inter: failed to fetch font metadata (entity not found)"]
        );
    }

    #[test]
    fn test_local_mirror() {
        let mirror = tempfile::tempdir().unwrap();
        let dir = mirror.path().join("ofl").join("inter");
        fs::create_dir_all(&dir).unwrap();
        fs::write(mirror.path().join("index.json"), CATALOG).unwrap();
        fs::write(dir.join("METADATA.pb"), INTER_METADATA).unwrap();
        fs::write(dir.join("Inter-Italic[opsz,wght].ttf"), test_font()).unwrap();

        let registry = FontRegistry::mirror(mirror.path().to_str().unwrap());
        let downloader = FakeDownloader::default();
        let remote = RemoteFonts::new(downloader.clone(), registry, None);
        let catalog = remote.catalog().unwrap();
        assert!(catalog[0].0.load().is_none(), "the upright file is missing");
        assert!(catalog[2].0.load().is_some());
        assert_eq!(downloader.requests(), Vec::<String>::new());
    }

    #[test]
    fn test_web_mirror() {
        let registry = FontRegistry::mirror("https://fonts.example.org/mirror/");
        assert_eq!(
            registry.catalog,
            Location::Web("https://fonts.example.org/mirror/index.json".into())
        );
    }

    #[test]
    fn test_pick_file() {
        let file = |style, weight, filename: &str| FontFile {
            style,
            weight: FontWeight::from_number(weight),
            filename: filename.into(),
        };
        let files = [
            file(FontStyle::Normal, 400, "Lato-Regular.ttf"),
            file(FontStyle::Normal, 700, "Lato-Bold.ttf"),
            file(FontStyle::Italic, 400, "Lato-Italic.ttf"),
        ];
        let pick =
            |style, weight| &pick_file(&files, variant(style, weight)).unwrap().filename;
        assert_eq!(pick(FontStyle::Normal, 400), "Lato-Regular.ttf");
        assert_eq!(pick(FontStyle::Normal, 600), "Lato-Bold.ttf");
        assert_eq!(pick(FontStyle::Italic, 700), "Lato-Italic.ttf");
        assert_eq!(pick(FontStyle::Oblique, 400), "Lato-Italic.ttf");
    }

    #[test]
    fn test_parse_metadata_rejects_paths() {
        let files = parse_metadata(INTER_METADATA);
        assert_eq!(files.len(), 2);
        assert_eq!(files[1].style, FontStyle::Italic);
        assert_eq!(files[1].filename, "Inter-Italic[opsz,wght].ttf");

        let evil =
            "fonts {\n  style: \"normal\"\n  weight: 400\n  filename: \"../x.ttf\"\n}\n";
        assert_eq!(parse_metadata(evil), []);
    }
}
