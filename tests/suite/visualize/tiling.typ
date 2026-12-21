// Test tilings.

--- tiling-line paged ---
// Tests that simple tilings work.
#set page(width: auto, height: auto, margin: 0pt)
#let t = tiling(size: (10pt, 10pt), line(stroke: 4pt, start: (0%, 0%), end: (100%, 100%)))
#rect(width: 50pt, height: 50pt, fill: t)

--- tiling-lines paged ---
#set page(width: auto, height: auto, margin: 0pt)

#let t = tiling(size: (10pt, 10pt), {
    place(line(stroke: 4pt, start: (0%, 0%), end: (100%, 100%)))
    place(line(stroke: 4pt, start: (100%,0%), end: (200%, 100%)))
    place(line(stroke: 4pt, start: (0%,100%), end: (100%, 200%)))
    place(line(stroke: 4pt, start: (-100%,0%), end: (0%, 100%)))
    place(line(stroke: 4pt, start: (0%,-100%), end: (100%, 0%)))
})
#rect(width: 50pt, height: 50pt, fill: t)

--- tiling-relative-self paged ---
// Test with relative set to `"self"`
#let t(..args) = tiling(size: (30pt, 30pt), ..args)[
  #set line(stroke: green)
  #place(top + left, line(start: (0%, 0%), end: (100%, 100%), stroke: 1pt))
  #place(top + left, line(start: (0%, 100%), end: (100%, 0%), stroke: 1pt))
]

#set page(fill: t(), width: 100pt, height: 100pt)
#rect(
  width: 100%,
  height: 100%,
  fill: t(relative: "self"),
  stroke: 1pt + green,
)

--- tiling-relative-parent paged ---
// Test with relative set to `"parent"`
#let t(fill, ..args) = tiling(size: (30pt, 30pt), ..args)[
  #rect(width: 100%, height: 100%, fill: fill, stroke: none)
  #place(top + left, line(start: (0%, 0%), end: (100%, 100%), stroke: 1pt))
  #place(top + left, line(start: (0%, 100%), end: (100%, 0%), stroke: 1pt))
]

#set page(fill: t(white), width: 100pt, height: 100pt)

#rect(fill: t(none, relative: "parent"), width: 100%, height: 100%, stroke: 1pt)

--- tiling-relative-polygon paged ---
#polygon(
  fill: tiling(relative: "parent", circle(radius: 10pt)),
  stroke: blue,
  (20%, 0pt),
  (60%, 0pt),
  (80%, 20pt),
  (0%,  20pt),
)

--- tiling-relative-stack paged ---
#set rect(
  width: 100%,
  height: 20pt,
  fill: tiling(relative: "parent", circle(radius: 10pt)),
)
#stack(spacing: 5pt, rect(), rect())

--- tiling-small paged ---
// Tests small tilings for pixel accuracy.
#box(
  width: 8pt,
  height: 1pt,
  fill: tiling(size: (1pt, 1pt), square(size: 1pt, fill: black))
)
#v(-1em)
#box(
  width: 8pt,
  height: 1pt,
  fill: tiling(size: (2pt, 1pt), square(size: 1pt, fill: black))
)

--- tiling-zero-sized eval ---
// Error: 15-52 tile size must be non-zero
// Hint: 15-52 try setting the size manually
#line(stroke: tiling(curve(curve.move((1em, 0pt)))))

--- tiling-spacing-negative paged ---
// Test with spacing set to `(-10pt, -10pt)`
#let t(..args) = tiling(size: (30pt, 30pt), ..args)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(spacing: (-10pt, -10pt)), width: 100%, height: 100%, stroke: 1pt)

--- tiling-spacing-zero paged ---
// Test with spacing set to `(0pt, 0pt)`
#let t(..args) = tiling(size: (30pt, 30pt), ..args)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(spacing: (0pt, 0pt)), width: 100%, height: 100%, stroke: 1pt)

--- tiling-spacing-positive paged ---
// Test with spacing set to `(10pt, 10pt)`
#let t(..args) = tiling(size: (30pt, 30pt), ..args)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(spacing: (10pt, 10pt,)), width: 100%, height: 100%, stroke: 1pt)

--- tiling-offset-negative paged ---
// Test with offset set to `(-10pt, -10pt)`
#let t(..args) = tiling(size: (30pt, 30pt), ..args)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(offset: (-10pt, -10pt)), width: 100%, height: 100%, stroke: 1pt)

--- tiling-offset-zero paged ---
// Test with offset set to `(0pt, 0pt)`
#let t(..args) = tiling(size: (30pt, 30pt), ..args)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(offset: (0pt, 0pt)), width: 100%, height: 100%, stroke: 1pt)

--- tiling-offset-positive paged ---
// Test with offset set to `(10pt, 10pt)`
#let t(..args) = tiling(size: (30pt, 30pt), ..args)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(offset: (10pt, 10pt)), width: 100%, height: 100%, stroke: 1pt)

--- tiling-offset-relative paged ---
// Test with offset set to `(10pt, 10pt)`
#let t(..args) = tiling(size: (30pt, 30pt), spacing: (10pt, 10pt), ..args)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(offset: (50%, -50%)), width: 100%, height: 100%, stroke: 1pt)

--- tiling-angle paged ---
// Test with 45deg
#let t(..args) = tiling(size: (30pt, 30pt), ..args)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(angle: 45deg), width: 100%, height: 100%, stroke: 1pt)

--- tiling-angle-with-offset paged ---
#let t(..args) = tiling(
  size: (30pt, 30pt),
  offset: (7.5pt * calc.sqrt(2), 15pt * calc.sqrt(2)),
  ..args,
)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(angle: 45deg), width: 100%, height: 100%, stroke: 1pt)

--- tiling-angle-with-relative-offset-and-spacing paged ---
#let t(..args) = tiling(
  size: (30pt, 30pt),
  spacing: (10pt, 5pt),
  offset: (50%, -50%),
  ..args,
)[
  #square(width: 100%, height: 100%, stroke: 1pt, fill: blue)
]

#set page(width: 100pt, height: 100pt)

#rect(fill: t(angle: -45deg), width: 100%, height: 100%, stroke: 1pt)

--- tiling-stroke paged ---
// Test tiling on strokes
#align(
  center + top,
  square(
    size: 50pt,
    fill: tiling(
      size: (5pt, 5pt),
      align(horizon + center, circle(fill: blue, radius: 2.5pt))
    ),
    stroke: 7.5pt + tiling(
      size: (5pt, 5pt),
      align(horizon + center, circle(fill: red, radius: 2.5pt))
    )
  )
)

--- tiling-stroke-relative-parent paged ---
// Test tiling on strokes with relative set to `"parent"`
// The tiling on the circle should align with the tiling on the square.
#align(
  center + top,
  block(
    width: 50pt,
    height: 50pt,
    fill: tiling(size: (5pt, 5pt), circle(radius: 2.5pt, fill: blue)),
    align(center + horizon, circle(
      radius: 15pt,
      stroke: 7.5pt + tiling(
        size: (5pt, 5pt), circle(radius: 2.5pt, fill: red), relative: "parent"
      ),
    ))
  )
)

--- tiling-text paged ---
// Test a tiling on some text. You shouldn't be able to see the text, if you can
// then that means that the transform matrices are not being applied to the text
// correctly.
#let t = tiling(
  size: (30pt, 30pt),
  relative: "parent",
  square(size: 30pt, fill: gradient.conic(..color.map.rainbow))
);

#set page(
  width: 140pt,
  height: 140pt,
  fill: t
)

#rotate(45deg, scale(x: 50%, y: 70%, rect(
  width: 100%,
  height: 100%,
  stroke: 1pt,
)[
  #lorem(10)

  #set text(fill: t)
  #lorem(10)
]))

--- tiling-text-offset-angle paged ---
// The text should be filled so that it seems invisible on the page.
#let t = tiling(
  size: (30pt, 30pt),
  offset: (7pt, 11pt),
  angle: 40deg,
  relative: "parent",
  square(size: 30pt, fill: gradient.conic(..color.map.rainbow)),
)

#set page(width: 140pt, height: 80pt, margin: 0pt, fill: t)
#set text(size: 28pt, fill: t)

OFFSET OFFSET

--- tiling-text-fill paged ---
#let t = tiling(
  size: (30pt, 30pt),
  relative: "parent",
  square(size: 30pt, fill: gradient.conic(..color.map.rainbow))
);
#set text(fill: t)

#lorem(20)

--- tiling-text-container-negative-dimensions paged ---
#let t = tiling(
  size: (4pt, 4pt),
  relative: "parent",
  {
    square(size: 4pt, fill: blue.lighten(60%))
    place(top + left, line(stroke: 1pt, start: (2pt, 0pt), end: (2pt, 100%)))
    place(top + left, line(stroke: 1pt, start: (0pt, 2pt), end: (100%, 2pt)))
  },
)

#pad(
  top: 10pt,
  left: 20pt,
  box(
    width: -20pt,
    height: -10pt,
    fill: t,
    text(fill: t, size: 8pt)[abc],
  )
)

--- tiling-with-different-size paged ---
#let content = place(dx: 5pt, dy: 5pt, circle(radius: 5pt, fill: blue))
#let pat1 = tiling(size: (20pt, 20pt), content)
// Second tiling, only the size attribute changes
#let pat2 = tiling(size: (40pt, 20pt), content)

#rect(fill: pat1, width: 100pt, height: 20pt, stroke: 1pt)
#rect(fill: pat2, width: 100pt, height: 20pt, stroke: 1pt)

--- tiling-with-different-spacing paged ---
#let content = place(dx: 5pt, dy: 5pt, circle(radius: 5pt, fill: blue))
#let pat1 = tiling(size: (20pt, 20pt), content)
// Second tiling, only the spacing attribute changes
#let pat2 = tiling(size: (20pt, 20pt), spacing: (20pt, 0pt), content)

#rect(fill: pat1, width: 100pt, height: 20pt, stroke: 1pt)
#rect(fill: pat2, width: 100pt, height: 20pt, stroke: 1pt)

--- tiling-negative-area pdf ---
#rect(fill: tiling(size: (-2pt, -2pt))[Hello])

--- tiling-shape-with-text paged ---
#set page(width: 30pt, height: 30pt, margin: 0pt)
#rect(fill: tiling[a])
