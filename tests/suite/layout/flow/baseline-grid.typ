// Every test draws the grid lines (every 10pt from the top of the page) in the
// background. The top margin is a multiple of the grid step, so the lines
// coincide with the baseline grid of the page's body.

--- baseline-grid-paragraphs paged ---
#set page(
  width: 120pt,
  height: 120pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

= Heading
The first paragraph has two lines on the grid.

The paragraph spacing is not a multiple of the grid step.

--- baseline-grid-larger-text paged ---
#set page(
  width: 120pt,
  height: 120pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

Small text.
#text(14pt)[Larger text takes two steps per line.]
Small text again.

--- baseline-grid-skip paged ---
// Lines further apart than one grid step skip to the next free grid line.
#set page(
  width: 120pt,
  height: 120pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt)
#set par(leading: 1em)
These lines are a bit more than one grid step apart.

--- baseline-grid-blocks paged ---
#set page(
  width: 120pt,
  height: 200pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

Text
- First
- Second
#block(fill: aqua.lighten(60%), inset: 3pt)[A block with inset]
#figure(rect(width: 60%, height: 13pt), caption: [Caption])
$ sum_(i=1)^n i = (n (n + 1)) / 2 $
After the equation.

--- baseline-grid-columns paged ---
// Lines in both columns share the grid even though the content differs.
#set page(
  width: 160pt,
  height: 120pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  columns: 2,
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

= Title
#lorem(8)
#rect(width: 100%, height: 17pt)

#colbreak()
#lorem(14)
#v(3pt)
#lorem(4)

--- baseline-grid-float paged ---
// The space taken by floats at the top shifts the grid of the remaining
// region, so text below them stays on the page's grid.
#set page(
  width: 160pt,
  height: 120pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  columns: 2,
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

#place(top, float: true, scope: "parent", clearance: 4pt, rect(width: 100%, height: 13pt))
#place(top, float: true, clearance: 3pt, rect(width: 100%, height: 9pt))
#place(bottom, float: true, rect(width: 100%, height: 11pt))
#lorem(20)

--- baseline-grid-fr paged ---
// Fractional spacing and bottom alignment move content by whole grid steps.
#set page(
  width: 120pt,
  height: 115pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

Top
#v(1fr)
Middle
#v(2fr)
Bottom

#pagebreak()
#align(bottom)[At the bottom]

--- baseline-grid-breakable paged ---
// The part of a breakable block that continues on the next page is snapped,
// too.
#set page(
  width: 120pt,
  height: 60pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

#block(fill: aqua.lighten(60%), inset: 3pt, lorem(14))

--- baseline-grid-balanced paged ---
#set page(
  width: 160pt,
  height: 120pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)
#set page(columns: 2)
#set columns(balanced: true)

= Balanced
#lorem(20)

--- baseline-grid-inline-math paged ---
// A line with tall inline math moves down to the next free grid line instead
// of overlapping the previous line.
#set page(
  width: 120pt,
  height: 80pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

First line of text. Then a line with $display(sum_(i=0)^n i/2)$ in it.

--- baseline-grid-footnote paged ---
#set page(
  width: 120pt,
  height: 80pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

Text with a note#footnote[The note.] and more text.

--- baseline-grid-sticky paged ---
// A heading that would end a page moves to the next page with the text after
// it.
#set page(
  width: 120pt,
  height: 60pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
  background: rect(width: 100%, height: 100%, fill: tiling(
    size: (4pt, 10pt),
    line(length: 2pt, stroke: 0.5pt + aqua),
  )),
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)

Text \
Text
= Heading
Text after it.

--- baseline-grid-disabled paged ---
// A grid step that is not positive disables the grid.
#set page(width: 120pt, height: 40pt, baseline-grid: 0pt)
Text

--- baseline-grid-drop-cap paged ---
// A drop cap spans the grid's line pitch, not the paragraph's natural one.
#set page(width: 120pt, height: auto, baseline-grid: 16pt)
#drop-cap(lines: 3)[L]orem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod.
