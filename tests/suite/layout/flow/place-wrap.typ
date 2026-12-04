// Tests for floats that text wraps around.

--- place-wrap-here paged ---
#set page(width: 150pt, height: 160pt)
#set par(justify: true)
#lorem(12)

#place(
  right,
  float: true,
  wrap: true,
  clearance: 6pt,
  rect(width: 50pt, height: 50pt, fill: aqua),
)
#lorem(40)

--- place-wrap-top-left paged ---
#set page(width: 150pt, height: 130pt)
#lorem(10)
#place(
  top + left,
  float: true,
  wrap: true,
  clearance: 6pt,
  rect(width: 40pt, height: 40pt, fill: aqua),
)
#lorem(25)

--- place-wrap-bottom paged ---
#set page(width: 150pt, height: 130pt)
#lorem(15)
#place(
  bottom + right,
  float: true,
  wrap: true,
  clearance: 6pt,
  rect(width: 50pt, height: 40pt, fill: aqua),
)
#lorem(20)

--- place-wrap-both-sides paged ---
#set page(width: 160pt, height: 150pt)
#set par(justify: true)
#place(
  top + left,
  float: true,
  wrap: true,
  clearance: 4pt,
  rect(width: 30pt, height: 30pt, fill: aqua),
)
#place(
  top + right,
  float: true,
  wrap: true,
  clearance: 4pt,
  rect(width: 40pt, height: 60pt, fill: eastern),
)
#place(
  top + left,
  float: true,
  wrap: true,
  clearance: 4pt,
  rect(width: 20pt, height: 20pt, fill: teal),
)
#lorem(45)

--- place-wrap-blocks paged ---
// Blocks next to the float become narrower if they fit beside it. A list that
// would reach below it moves below it.
#set page(width: 160pt, height: 200pt)
#place(
  left,
  float: true,
  wrap: true,
  clearance: 6pt,
  rect(width: 40pt, height: 70pt, fill: aqua),
)
= A heading
#block(width: 100%, fill: silver, inset: 4pt)[A box next to the float.]
#list(..range(6).map(i => [Item #i]))

--- place-wrap-next-column paged ---
// The float doesn't fit below the first paragraph and goes to the top of the
// second column.
#set page(width: 200pt, height: 120pt, columns: 2)
#lorem(20)
#place(
  right,
  float: true,
  wrap: true,
  clearance: 4pt,
  rect(width: 30pt, height: 60pt, fill: aqua),
)
#lorem(25)

--- place-wrap-across-pages paged ---
// The second float doesn't fit beside the first one and goes to the top of the
// next page. The paragraph that breaks across the pages flows around both.
#set page(width: 150pt, height: 100pt)
#place(
  top + left,
  float: true,
  wrap: true,
  clearance: 4pt,
  rect(width: 30pt, height: 50pt, fill: aqua),
)
#place(
  top + left,
  float: true,
  wrap: true,
  clearance: 4pt,
  rect(width: 30pt, height: 30pt, fill: eastern),
)
#lorem(45)

--- place-wrap-rtl paged ---
#set page(width: 150pt, height: 110pt)
#set text(dir: rtl, font: "Noto Sans Arabic")
#place(
  start,
  float: true,
  wrap: true,
  clearance: 4pt,
  rect(width: 40pt, height: 40pt, fill: aqua),
)
#lorem(30)

--- place-wrap-baseline-grid paged ---
#set page(
  width: 150pt,
  height: 120pt,
  margin: (x: 8pt, top: 10pt, bottom: 8pt),
  baseline-grid: 10pt,
)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)
#place(
  top + right,
  float: true,
  wrap: true,
  clearance: 4pt,
  rect(width: 40pt, height: 36pt, fill: aqua),
)
= Heading
#lorem(30)

--- place-wrap-in-block paged ---
// The block encloses the float.
#set page(width: 150pt, height: auto)
#block(stroke: 0.5pt, inset: 4pt)[
  #place(
    left,
    float: true,
    wrap: true,
    clearance: 4pt,
    rect(width: 30pt, height: 50pt, fill: aqua),
  )
  Short text.
]

--- place-wrap-not-float paged ---
// Error: 2-43 text can only wrap around floating placement
// Hint: 2-43 you can enable floating placement with `place(float: true, ..)`
#place(left, wrap: true, rect(width: 1cm))

--- place-wrap-center paged ---
// Error: 2-58 wrapping placement must be aligned to the left or right
// Hint: 2-58 text only flows around one side of the placed content
#place(center, float: true, wrap: true, rect(width: 1cm))

--- place-wrap-parent paged ---
// Error: 2-73 wrapping placement must be column-scoped
#place(left, float: true, wrap: true, scope: "parent", rect(width: 1cm))

--- place-wrap-horizon paged ---
// Error: 2-66 vertical floating placement must be `auto`, `top`, or `bottom`
#place(left + horizon, float: true, wrap: true, rect(width: 1cm))
