use typst_library::layout::Abs;

/// The shape of a paragraph: how far each of its lines is inset from the start
/// and end edges of the region.
///
/// A paragraph's first few lines may each have their own insets (for a
/// hanging indent or a drop cap). All later lines share the same insets.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ParShape {
    /// The insets of the leading lines, one entry per line.
    pub leading: Vec<LineInsets>,
    /// The insets of all lines after the leading ones.
    pub rest: LineInsets,
}

impl ParShape {
    /// The insets of the line with the given index.
    pub fn line(&self, index: usize) -> LineInsets {
        self.leading.get(index).copied().unwrap_or(self.rest)
    }

    /// The number of leading lines with their own insets. All lines from this
    /// index on have the same insets.
    pub fn uniform_from(&self) -> usize {
        self.leading.len()
    }

    /// The width available to the line with the given index in a region of
    /// the given width.
    pub fn available(&self, index: usize, region: Abs) -> Abs {
        let insets = self.line(index);
        region - insets.start - insets.end
    }
}

/// How far a line is inset from the start and end edges of the region.
#[derive(Debug, Default, Copy, Clone, PartialEq)]
pub struct LineInsets {
    /// The inset from the start edge (left in LTR, right in RTL).
    pub start: Abs,
    /// The inset from the end edge.
    pub end: Abs,
}
