--- html-align html ---
#align(center)[Centered text]
#align(right, image("/assets/images/tiger.jpg", width: 20%))
#align(horizon)[Only vertical alignment]

--- html-pad html ---
#pad(x: 1em, y: 4pt)[Padded]
#pad(10%)[Uniformly padded]

--- html-stack html ---
#stack(dir: ltr, spacing: 1em, [A], [B], [C])
#stack(dir: btt, [Bottom], [Top])

--- html-stack-explicit-spacing html ---
#stack(dir: ltr, spacing: 4pt, [A], [B], 1fr, [C], 2em, [D])

--- html-grid html ---
#grid(
  columns: (1fr, auto, 30%),
  gutter: 4pt,
  [a], grid.cell(fill: aqua, inset: 2pt)[b], [c],
  grid.cell(colspan: 2, align: center + horizon)[d], grid.cell(rowspan: 2)[e],
  [f], [g],
)

--- html-grid-rows-and-gutter html ---
#grid(
  columns: 2,
  rows: (2em, auto),
  column-gutter: 1em,
  inset: (x: 3pt),
  [a], [b], [c], [d],
)

--- html-columns html ---
#columns(3, gutter: 1em)[Flowing text in three columns.]

--- html-place html ---
#place(top + right, dx: -4pt)[Placed]
#place(left, float: true)[Floating]
Text after.

--- html-transforms html ---
#move(dx: 2pt, dy: 10%)[Moved]
#rotate(-10deg, origin: top + left)[Rotated]
#scale(x: 150%)[Scaled]
#scale(50%)[Uniformly scaled]
#skew(ax: 10deg)[Skewed]

--- html-transforms-scale-length html ---
// Warning: 2-37 scaling to a length was ignored during HTML export
#scale(x: 2cm, reflow: true)[Scaled]

--- html-hide html ---
Visible #hide[hidden] visible.

--- html-shapes-with-body html ---
#rect(fill: aqua)[Filled]
#rect(stroke: (left: 2pt + blue, rest: 0.5pt), radius: 4pt, width: 50%)[Stroked]
#square(stroke: red, inset: 0pt)[Square]
#ellipse(width: 4em, fill: yellow)[Ellipse]
#circle(stroke: (dash: "dashed"))[Circle]

--- html-shapes-as-svg html ---
#rect()
#circle(radius: 5pt, fill: red)
#polygon.regular(vertices: 5, size: 10pt)
#curve(curve.move((0pt, 0pt)), curve.line((10pt, 10pt)))

--- html-line html ---
#line(length: 100%)
#line(length: 50%, stroke: 2pt + red)
#line(length: 2cm, angle: 30deg)

--- html-spacing html ---
A #h(1em) B #h(-4pt) C
#v(1em)
D
#v(-1em)
E

--- html-spacing-fractional html ---
// Warning: 7-13 fractional spacing was replaced by a space during HTML export
Left #h(1fr) Right
