//! The case registry and the deterministic corpus generators.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::{fs, io};

use crate::world::MAIN;

/// Bump when a generator changes, so cached corpora are regenerated.
const GENERATOR_VERSION: u32 = 1;

/// A line in `main.typ` that is followed by the line `edit` scenarios touch.
pub const EDIT_MARKER: &str = "// bench:edit\n";

/// The word the `edit` scenario inserts and removes.
const EDIT_WORD: &str = "edited ";

/// How large a generated document is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// A few seconds per case in release mode.
    Small,
    /// The numbers from the benchmarking spec.
    Full,
    /// A fraction of the full size.
    Factor(f64),
}

impl Size {
    /// Picks the base parameter of a case for this size.
    pub fn pick(self, small: usize, full: usize) -> usize {
        match self {
            Self::Small => small,
            Self::Full => full,
            Self::Factor(f) => ((full as f64 * f).round() as usize).max(1),
        }
    }

    /// A name that is safe in file names and stable across runs.
    pub fn tag(self) -> String {
        match self {
            Self::Small => "small".into(),
            Self::Full => "full".into(),
            Self::Factor(f) => format!("x{f}"),
        }
    }
}

impl FromStr for Size {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "small" => Ok(Self::Small),
            "full" => Ok(Self::Full),
            _ => match s.parse::<f64>() {
                Ok(f) if f.is_finite() && f > 0.0 => Ok(Self::Factor(f)),
                _ => Err(format!("`{s}` is not `small`, `full` or a positive number")),
            },
        }
    }
}

/// What a measured run does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// A fresh process compiles and exports once.
    Cold,
    /// After a cold compile, the source is edited and recompiled repeatedly,
    /// like `typst watch` does.
    Edit,
}

impl Scenario {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cold => "cold",
            Self::Edit => "edit",
        }
    }
}

impl FromStr for Scenario {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        [Self::Cold, Self::Edit]
            .into_iter()
            .find(|scenario| scenario.name() == s)
            .ok_or_else(|| format!("`{s}` is not `cold` or `edit`"))
    }
}

/// Which output the documentation case builds.
#[derive(Debug, Clone, Copy)]
pub enum DocsFormat {
    Pdf,
    Website,
}

/// How a case produces its input.
pub enum CaseKind {
    /// A generator that writes `main.typ` and its assets into a directory.
    Generated { generate: fn(&Path, Size) -> io::Result<()> },
    /// The Typst documentation, compiled by the `typst-docs` binary.
    Docs(DocsFormat),
}

/// One benchmark case.
pub struct Case {
    pub name: &'static str,
    /// The upstream issue this case reproduces.
    pub issue: Option<&'static str>,
    pub kind: CaseKind,
    pub scenarios: &'static [Scenario],
}

const COLD: &[Scenario] = &[Scenario::Cold];
const COLD_EDIT: &[Scenario] = &[Scenario::Cold, Scenario::Edit];

/// All cases.
pub static CASES: &[Case] = &[
    Case {
        name: "prose",
        issue: None,
        kind: CaseKind::Generated { generate: prose },
        scenarios: COLD_EDIT,
    },
    Case {
        name: "table",
        issue: Some("#8077"),
        kind: CaseKind::Generated { generate: table },
        scenarios: COLD,
    },
    Case {
        name: "paragraph",
        issue: Some("#9076"),
        kind: CaseKind::Generated { generate: paragraph },
        scenarios: COLD,
    },
    Case {
        name: "images",
        issue: Some("#8984"),
        kind: CaseKind::Generated { generate: images },
        scenarios: COLD,
    },
    Case {
        name: "glossary",
        issue: Some("#8611"),
        kind: CaseKind::Generated { generate: glossary },
        scenarios: COLD_EDIT,
    },
    Case {
        name: "glossary-unstable",
        issue: Some("#8611"),
        kind: CaseKind::Generated { generate: glossary_unstable },
        scenarios: COLD,
    },
    Case {
        name: "docs-pdf",
        issue: None,
        kind: CaseKind::Docs(DocsFormat::Pdf),
        scenarios: COLD,
    },
    Case {
        name: "docs-website",
        issue: None,
        kind: CaseKind::Docs(DocsFormat::Website),
        scenarios: COLD,
    },
];

/// Finds a case by name.
pub fn find(name: &str) -> Option<&'static Case> {
    CASES.iter().find(|case| case.name == name)
}

/// The root of the workspace this crate was built from.
pub fn workspace_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(2)
        .expect("crate is two levels deep")
        .to_path_buf()
}

/// The directory for build artifacts of the benchmark, `target/bench`.
pub fn bench_dir() -> PathBuf {
    workspace_root().join("target/bench")
}

/// The directory holding the generated files of a case.
pub fn corpus_dir(case: &Case, size: Size) -> PathBuf {
    bench_dir()
        .join("corpus")
        .join(format!("{}-{}", case.name, size.tag()))
}

/// Generates a case into `dir`, unless an up-to-date copy is already there.
pub fn ensure(case: &Case, size: Size, dir: &Path) -> io::Result<()> {
    let CaseKind::Generated { generate } = case.kind else {
        return Err(io::Error::other(format!("`{}` has no generated input", case.name)));
    };
    let stamp = dir.join(".stamp");
    let expected = format!("generator {GENERATOR_VERSION}, size {}\n", size.tag());
    if fs::read_to_string(&stamp).is_ok_and(|found| found == expected) {
        return Ok(());
    }
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    fs::create_dir_all(dir)?;
    generate(dir, size)?;
    fs::write(stamp, expected)
}

/// Produces the text of the `index`-th edit of the main file.
///
/// Even edits insert a word after the [`EDIT_MARKER`], odd edits restore the
/// original, so consecutive edits always differ and the text alternates
/// between two states. Returns `None` if the marker is missing.
pub fn apply_edit(base: &str, index: usize) -> Option<String> {
    let at = base.find(EDIT_MARKER)? + EDIT_MARKER.len();
    if index % 2 == 1 {
        return Some(base.to_string());
    }
    let mut text = base.to_string();
    text.insert_str(at, EDIT_WORD);
    Some(text)
}

/// A small deterministic random number generator (splitmix64).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n`.
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    /// A number in `[0, 1)`.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn word(&mut self) -> String {
        const SYLLABLES: &[&str] = &[
            "ka", "lo", "mi", "ne", "ru", "sa", "to", "vel", "dor", "an", "ex", "il",
            "or", "um", "pra", "sti", "cre", "bu", "fa", "gi", "ha", "jo", "ten", "wyn",
        ];
        (0..=self.below(3))
            .map(|_| SYLLABLES[self.below(SYLLABLES.len())])
            .collect()
    }

    fn sentence(&mut self) -> String {
        let count = 6 + self.below(9);
        let mut text = String::new();
        for i in 0..count {
            if i > 0 {
                text.push(' ');
            }
            text.push_str(&self.word());
        }
        let first = text.remove(0).to_ascii_uppercase();
        text.insert(0, first);
        text.push('.');
        text
    }

    fn paragraph(&mut self, sentences: usize) -> String {
        let mut text = String::new();
        for i in 0..sentences {
            if i > 0 {
                text.push(' ');
            }
            text.push_str(&self.sentence());
        }
        text
    }
}

fn write(dir: &Path, name: &str, text: &str) -> io::Result<()> {
    fs::write(dir.join(name), text)
}

/// Fixed-seed words, headings, paragraphs and footnotes behind an outline.
fn prose(dir: &Path, size: Size) -> io::Result<()> {
    let sections = size.pick(30, 300);
    let mut rng = Rng::new(1);
    let mut out = String::from(
        "#set page(paper: \"a4\", margin: 2.5cm, numbering: \"1\")\n\
         #set par(justify: true)\n\
         #set heading(numbering: \"1.1\")\n\
         #outline()\n\
         #pagebreak()\n\n",
    );
    for section in 0..sections {
        if section % 10 == 0 {
            writeln!(out, "= Chapter {}\n", section / 10 + 1).unwrap();
        }
        writeln!(out, "== {}\n", rng.sentence().trim_end_matches('.')).unwrap();
        if section == sections / 2 {
            out.push_str(EDIT_MARKER);
            writeln!(out, "{}\n", rng.sentence()).unwrap();
        }
        for paragraph in 0..8 {
            let sentences = 5 + rng.below(3);
            out.push_str(&rng.paragraph(sentences));
            if paragraph % 2 == 1 {
                write!(out, "#footnote[{}]", rng.sentence()).unwrap();
            }
            out.push_str("\n\n");
        }
    }
    write(dir, MAIN, &out)
}

/// A CSV file shown as one long table.
fn table(dir: &Path, size: Size) -> io::Result<()> {
    let rows = size.pick(3_000, 100_000);
    let mut rng = Rng::new(2);
    let mut csv = String::from("id,name,category,amount,price,note\n");
    for id in 0..rows {
        let (a, b) = (rng.word(), rng.word());
        let category = rng.word();
        let amount = rng.below(10_000);
        let price = rng.unit() * 1000.0;
        let note = rng.sentence();
        writeln!(csv, "{id},{a} {b},{category},{amount},{price:.2},{note}").unwrap();
    }
    write(dir, "data.csv", &csv)?;
    write(
        dir,
        MAIN,
        "#set page(paper: \"a4\", margin: 1.5cm)\n\
         #set text(size: 8pt)\n\
         #let rows = csv(\"data.csv\")\n\
         #table(\n  \
           columns: (auto, 1fr, 1fr, auto, auto, 2fr),\n  \
           table.header(..rows.first()),\n  \
           ..rows.slice(1).flatten(),\n\
         )\n",
    )
}

/// One huge paragraph with many style changes.
fn paragraph(dir: &Path, size: Size) -> io::Result<()> {
    let words = size.pick(3_000, 30_000);
    let mut rng = Rng::new(3);
    let mut out =
        String::from("#set page(paper: \"a4\", margin: 2cm)\n#set par(justify: true)\n");
    let mut line = 0;
    for i in 0..words {
        let word = rng.word();
        let styled = match i % 4 {
            0 => word,
            1 => format!("*{word}*"),
            2 => format!("_{word}_"),
            _ => format!("#text(fill: rgb(\"#a33\"))[{word}]"),
        };
        line += styled.len() + 1;
        out.push_str(&styled);
        if line > 80 {
            out.push('\n');
            line = 0;
        } else {
            out.push(' ');
        }
    }
    out.push('\n');
    write(dir, MAIN, &out)
}

/// Smooth, noisy pictures that compress like photographs.
fn images(dir: &Path, size: Size) -> io::Result<()> {
    let count = size.pick(6, 50);
    let (width, height) = match size {
        Size::Full => (4000, 3000),
        Size::Factor(f) if f >= 1.0 => (4000, 3000),
        Size::Factor(f) if f < 0.1 => (320, 240),
        _ => (1600, 1200),
    };
    let mut out = String::from("#set page(paper: \"a4\", margin: 1cm)\n");
    for i in 0..count {
        let name = format!("photo-{i}.jpg");
        let file = fs::File::create(dir.join(&name))?;
        let pixels = photo(i as u64, width, height);
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
            io::BufWriter::new(file),
            85,
        );
        encoder
            .encode(&pixels, width as u32, height as u32, image::ExtendedColorType::Rgb8)
            .map_err(io::Error::other)?;
        if i > 0 {
            out.push_str("#pagebreak()\n");
        }
        writeln!(out, "#image(\"{name}\", width: 100%)").unwrap();
    }
    write(dir, MAIN, &out)
}

/// Renders RGB pixels: a diagonal gradient plus two octaves of value noise and
/// a little per-pixel grain.
fn photo(seed: u64, width: usize, height: usize) -> Vec<u8> {
    const OCTAVES: [(usize, f64); 2] = [(300, 70.0), (40, 25.0)];
    let mut rng = Rng::new(0x5EED + seed);
    let from: [f64; 3] = std::array::from_fn(|_| 40.0 + rng.unit() * 120.0);
    let to: [f64; 3] = std::array::from_fn(|_| 80.0 + rng.unit() * 140.0);

    // One lattice per octave and channel.
    let lattices: Vec<(usize, f64, usize, Vec<f64>)> = OCTAVES
        .iter()
        .map(|&(cell, amplitude)| {
            let columns = width / cell + 2;
            let rows = height / cell + 2;
            let values = (0..columns * rows * 3).map(|_| rng.unit() - 0.5).collect();
            (cell, amplitude, columns, values)
        })
        .collect();

    let mut pixels = vec![0_u8; width * height * 3];
    let mut grain = Rng::new(0xC0FFEE + seed);
    for y in 0..height {
        for x in 0..width {
            let t = (x as f64 / width as f64 + y as f64 / height as f64) / 2.0;
            let mut color: [f64; 3] =
                std::array::from_fn(|c| from[c] + (to[c] - from[c]) * t);
            for &(cell, amplitude, columns, ref values) in &lattices {
                let (gx, gy) = (x / cell, y / cell);
                let fx = smooth((x % cell) as f64 / cell as f64);
                let fy = smooth((y % cell) as f64 / cell as f64);
                for (c, value) in color.iter_mut().enumerate() {
                    let at = |ix: usize, iy: usize| values[(iy * columns + ix) * 3 + c];
                    let top = at(gx, gy) * (1.0 - fx) + at(gx + 1, gy) * fx;
                    let bottom = at(gx, gy + 1) * (1.0 - fx) + at(gx + 1, gy + 1) * fx;
                    *value += (top * (1.0 - fy) + bottom * fy) * amplitude;
                }
            }
            let noise = (grain.next() & 0xF) as f64 - 7.5;
            let at = (y * width + x) * 3;
            for (c, value) in color.iter().enumerate() {
                pixels[at + c] = (value + noise).clamp(0.0, 255.0) as u8;
            }
        }
    }
    pixels
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// Glossary sizes: (terms, body paragraphs, uses per paragraph).
fn glossary_shape(size: Size) -> (usize, usize, usize) {
    (size.pick(60, 800), size.pick(1_080, 21_500), 5)
}

fn glossary(dir: &Path, size: Size) -> io::Result<()> {
    write(dir, MAIN, &glossary_source(size, false))
}

fn glossary_unstable(dir: &Path, size: Size) -> io::Result<()> {
    write(dir, MAIN, &glossary_source(size, true))
}

/// A glossary in the style of `glossarium` at the front of a document, with
/// mutual references between entries and back-references to the pages on
/// which each term is used. Every use is a context-dependent introspection,
/// as are the page lists, so the number of introspections per layout iteration
/// grows with the number of uses. The glossary precedes the body, so its length
/// depends on body page numbers and layout needs several iterations, but it
/// converges.
///
/// With `unstable`, a state that flips on every iteration is added, so layout
/// reaches the iteration limit and runs the convergence analysis.
fn glossary_source(size: Size, unstable: bool) -> String {
    let (terms, paragraphs, uses) = glossary_shape(size);
    let mut rng = Rng::new(if unstable { 5 } else { 4 });
    let mut out = String::from(
        "#set page(paper: \"a4\", margin: 2cm, numbering: \"1\")\n\
         #set par(justify: true)\n\
         #set heading(numbering: \"1.1\")\n\n",
    );

    out.push_str("#let gloss = (\n");
    let shorts: Vec<String> = (0..terms)
        .map(|i| format!("{}{i}", rng.word().to_ascii_uppercase()))
        .collect();
    let longs: Vec<String> = (0..terms).map(|_| rng.paragraph(1)).collect();
    for i in 0..terms {
        let long = longs[i].trim_end_matches('.');
        writeln!(out, "  t{i}: (\"{}\", \"{}\"),", shorts[i], long).unwrap();
    }
    out.push_str(")\n\n");

    out.push_str(
        "#let style = state(\"gls-style\", \"long\")\n\
         #let caps = state(\"gls-caps\", false)\n\
         #let links = state(\"gls-links\", true)\n\
         #let lang = state(\"gls-lang\", \"en\")\n\n\
         #let gls(key) = {\n  \
           let (short, long) = gloss.at(key)\n  \
           let seen = counter(\"gls-\" + key)\n  \
           seen.step()\n  \
           context {\n    \
             let n = seen.get().first()\n    \
             let total = seen.final().first()\n    \
             let at = here().page()\n    \
             let current = counter(page).get().first()\n    \
             let (mode, upper, linked, language) = (style.get(), caps.get(), links.get(), lang.get())\n    \
             if n == 1 and mode == \"long\" [#long (#short)] else [#short]\n    \
             if total > 1 and at == current and upper and linked and language == \"de\" [#sym.dagger]\n  \
           }\n  \
           [#metadata(key)#label(\"gls-\" + key)]\n\
         }\n\n\
         #let backrefs(key) = context {\n  \
           let pages = query(label(\"gls-\" + key)).map(m => m.location().page()).dedup()\n  \
           let shown = pages.slice(0, calc.min(pages.len(), 8)).map(str).join(\", \")\n  \
           if pages.len() == 0 [(unused)] else [(used on #shown#if pages.len() > 8 [, ...])]\n\
         }\n\n",
    );

    if unstable {
        out.push_str(
            "#let flip = state(\"flip\", 0)\n\
             #context flip.update(1 - flip.final())\n\n",
        );
    }

    out.push_str("= Abbreviations\n\n");
    for i in 0..terms {
        write!(
            out,
            "== {} <entry-{i}>\n{}, see",
            shorts[i],
            longs[i].trim_end_matches('.')
        )
        .unwrap();
        let refs = 2 + rng.below(4);
        for r in 0..refs {
            let other = rng.below(terms);
            let sep = if r == 0 { " " } else { ", " };
            write!(out, "{sep}@entry-{other}").unwrap();
        }
        writeln!(out, ". #backrefs(\"t{i}\")\n").unwrap();
    }

    for paragraph in 0..paragraphs {
        if paragraph % 40 == 0 {
            writeln!(out, "= Part {}\n", paragraph / 40 + 1).unwrap();
        }
        if paragraph == paragraphs / 2 {
            out.push_str(EDIT_MARKER);
            writeln!(out, "{}\n", rng.sentence()).unwrap();
        }
        for use_ in 0..uses {
            // Squaring skews the choice, so a few terms are used very often.
            let skew = rng.unit();
            let key = (skew * skew * terms as f64) as usize;
            write!(out, "{} #gls(\"t{key}\") ", rng.sentence().trim_end_matches('.'))
                .unwrap();
            if use_ + 1 == uses {
                out.push('.');
            }
        }
        out.push_str("\n\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_parsing_and_scaling() {
        assert_eq!("small".parse::<Size>(), Ok(Size::Small));
        assert_eq!("full".parse::<Size>(), Ok(Size::Full));
        assert_eq!("0.5".parse::<Size>(), Ok(Size::Factor(0.5)));
        assert!("-1".parse::<Size>().is_err());
        assert!("huge".parse::<Size>().is_err());
        assert_eq!(Size::Factor(0.01).pick(5, 100), 1);
        assert_eq!(Size::Factor(0.5).pick(5, 100), 50);
    }

    #[test]
    fn edits_alternate_and_always_change_the_text() {
        let base = format!("a\n{EDIT_MARKER}Body text.\n");
        let first = apply_edit(&base, 0).unwrap();
        let second = apply_edit(&base, 1).unwrap();
        assert_ne!(first, base);
        assert_ne!(first, second);
        assert_eq!(second, base);
        assert!(first.contains("edited Body text."));
        assert!(apply_edit("no marker", 0).is_none());
    }
}
