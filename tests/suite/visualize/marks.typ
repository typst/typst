// Test marks at the ends of lines and curves.

--- marks-kinds paged ---
#set page(width: 180pt, height: auto)
#let kinds = ("arrow", "stealth", "triangle", "bar", "circle")
#grid(
  columns: 3,
  column-gutter: 20pt,
  row-gutter: 24pt,
  ..for kind in kinds {
    for thickness in (0.5pt, 1pt, 3pt) {
      (line(length: 40pt, stroke: thickness, marks: (start: kind, end: kind)),)
    }
  }
)

--- marks-scale paged ---
#set line(length: 50pt)
#stack(
  spacing: 12pt,
  line(marks: (end: (kind: "stealth", scale: 50%))),
  line(marks: (end: "stealth")),
  line(marks: (end: (kind: "stealth", scale: 200%))),
  line(marks: (start: (kind: "bar", scale: 150%), end: (kind: "arrow"))),
)

--- marks-direction paged ---
// Marks point away from the line in every direction.
#set page(width: 80pt, height: 80pt)
#set line(stroke: 1pt, marks: (start: "bar", end: "stealth"))
#for angle in range(0, 360, step: 45) {
  place(
    dx: 35pt,
    dy: 35pt,
    line(length: 30pt, angle: angle * 1deg),
  )
}

--- marks-set-rule paged ---
#set line(length: 50pt, marks: (end: "arrow"))
#stack(
  spacing: 8pt,
  line(),
  line(stroke: red),
  // Marks given at the element replace the set ones.
  line(marks: (start: "circle")),
  line(marks: none),
)

--- marks-dash paged ---
// Marks are always drawn solid.
#set line(length: 100%)
#stack(
  spacing: 14pt,
  line(stroke: (dash: "dashed"), marks: (start: "circle", end: "stealth")),
  line(stroke: (thickness: 2pt, dash: "dotted"), marks: (start: "bar", end: "arrow")),
)

--- marks-cap paged ---
// The stroke does not poke through arrow heads, whatever its cap.
#set line(length: 50pt)
#stack(
  spacing: 14pt,
  ..for cap in ("butt", "round", "square") {
    for kind in ("arrow", "stealth", "triangle") {
      (line(stroke: (thickness: 2pt, cap: cap), marks: (end: kind)),)
    }
  }
)

--- marks-transparent paged ---
// Shortening keeps the overlap of stroke and mark small.
#set line(length: 50pt)
#stack(
  spacing: 16pt,
  ..for kind in ("arrow", "stealth", "triangle", "bar", "circle") {
    (line(stroke: 3pt + blue.transparentize(50%), marks: (end: kind)),)
  }
)

--- marks-gradient paged ---
// A gradient spans the whole stroke, including its marks, as it would
// without marks.
#set line(length: 100%)
#let g = gradient.linear(red, blue)
#stack(
  spacing: 14pt,
  line(stroke: 3pt + g),
  line(stroke: 3pt + g, marks: (start: "circle", end: "stealth")),
  line(stroke: 3pt + g.sharp(5), marks: (start: "triangle", end: "triangle")),
  line(stroke: 3pt + g.sharp(5)),
)

--- marks-gradient-parent paged ---
// A gradient relative to the parent stays relative to the parent.
#let g = gradient.linear(red, blue, relative: "parent")
#block(width: 100%, height: 30pt, {
  place(line(start: (0%, 50%), end: (50%, 50%), stroke: 3pt + g, marks: (end: "stealth")))
  place(line(start: (50%, 50%), end: (100%, 50%), stroke: 3pt + g))
})

--- marks-gradient-curve paged ---
#let g = gradient.linear(red, blue, angle: 45deg)
#curve(
  stroke: 2pt + g,
  marks: (start: "bar", end: "stealth"),
  curve.move((0pt, 40pt)),
  curve.cubic(none, (50pt, -30pt), (100pt, 40pt)),
)

--- marks-tiling paged ---
#let t = tiling(size: (4pt, 4pt), square(size: 2pt, fill: blue))
#line(length: 100%, stroke: 4pt + t, marks: (end: (kind: "triangle", scale: 150%)))

--- marks-curve paged ---
// Arrow heads follow the bend of the curve.
#set curve(stroke: 1pt)
#curve(
  marks: (start: "arrow", end: "arrow"),
  curve.move((0pt, 40pt)),
  curve.cubic(none, (20pt, -20pt), (40pt, 40pt)),
)
#curve(
  marks: (start: "stealth", end: "stealth"),
  curve.move((0pt, 20pt)),
  curve.quad((20pt, 0pt), (40pt, 20pt)),
  curve.quad(auto, (80pt, 20pt)),
)
#curve(
  marks: (start: "circle", end: "triangle"),
  curve.move((0pt, 0pt)),
  curve.line((20pt, 30pt)),
  curve.line((40pt, 0pt)),
  curve.line((40pt, 30pt)),
)

--- marks-curve-degenerate-control paged ---
// A control point on the end point falls back to the other one.
#curve(
  stroke: 1pt,
  marks: (start: "bar", end: "bar"),
  curve.move((0pt, 0pt)),
  curve.cubic((0pt, 0pt), (60pt, 0pt), (60pt, 30pt)),
)

--- marks-curve-components paged ---
// Marks sit at the start of the first and the end of the last component.
#curve(
  stroke: 1pt,
  marks: (start: "stealth", end: "stealth"),
  curve.move((0pt, 0pt)),
  curve.line((40pt, 0pt)),
  curve.move((0pt, 20pt)),
  curve.line((40pt, 20pt)),
  curve.move((0pt, 40pt)),
  curve.line((40pt, 40pt)),
)

--- marks-curve-closed paged ---
// A closed component has no ends.
#curve(
  stroke: 1pt,
  marks: (start: "stealth", end: "stealth"),
  curve.move((0pt, 0pt)),
  curve.line((40pt, 0pt)),
  curve.line((40pt, 30pt)),
  curve.close(),
)
#curve(
  stroke: 1pt,
  marks: (start: "circle", end: "stealth"),
  curve.move((0pt, 0pt)),
  curve.line((40pt, 0pt)),
  curve.close(),
  curve.move((0pt, 20pt)),
  curve.line((40pt, 20pt)),
)

--- marks-curve-fill paged ---
// The fill covers the whole curve, the stroke stops at the arrow head.
#curve(
  fill: aqua,
  stroke: 2pt + blue.transparentize(30%),
  marks: (end: "stealth"),
  curve.move((0pt, 40pt)),
  curve.line((50pt, 40pt)),
  curve.cubic(none, (80pt, 0pt), (0pt, 0pt)),
)

--- marks-curve-no-stroke paged ---
// Without a stroke, there are no marks.
#curve(
  fill: aqua,
  marks: (end: "stealth"),
  curve.move((0pt, 30pt)),
  curve.line((50pt, 30pt)),
  curve.line((25pt, 0pt)),
)

--- marks-short paged ---
// A line shorter than its arrow heads only shows the heads.
#set line(stroke: 2pt)
#stack(
  dir: ltr,
  spacing: 20pt,
  line(length: 4pt, marks: (start: "stealth", end: "stealth")),
  line(length: 4pt, marks: (end: "arrow")),
  line(length: 0pt, marks: (start: "stealth", end: "bar")),
  curve(
    stroke: 2pt,
    marks: (end: "stealth"),
    curve.move((0pt, 0pt)),
    curve.line((2pt, 2pt)),
  ),
)

--- marks-zero-thickness paged ---
// A stroke without thickness has no marks.
#line(length: 50pt, stroke: 0pt, marks: (end: "stealth"))

--- marks-repr eval ---
#test(line(marks: (end: "arrow")).marks, (start: none, end: "arrow"))
#test(
  line(marks: (start: (kind: "bar", scale: 200%))).marks,
  (start: (kind: "bar", scale: 200%), end: none),
)
#test(line(marks: (end: (kind: "bar"))).marks.end, "bar")
#test(line(marks: none).marks, (start: none, end: none))

--- marks-unknown-key eval ---
// Error: 14-31 unexpected key "middle", valid keys are "start" and "end"
#line(marks: (middle: "arrow"))

--- marks-unknown-kind eval ---
// Error: 14-28 expected "arrow", "stealth", "triangle", "bar", "circle", dictionary, or none
#line(marks: (end: "spear"))

--- marks-missing-kind eval ---
// Error: 14-33 dictionary does not contain key "kind"
#line(marks: (end: (scale: 50%)))

--- marks-bad-scale eval ---
// Error: 14-49 mark scale must be positive
#line(marks: (end: (kind: "arrow", scale: -50%)))
