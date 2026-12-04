// Test overlays.

--- overlay-basic paged ---
// The overlay is as large as its largest layer and later layers are on top.
#set page(width: 120pt, height: auto, margin: 5pt)
#overlay(
  rect(width: 60pt, height: 40pt, fill: aqua),
  rect(width: 30pt, height: 50pt, fill: red.transparentize(50%)),
)
After

--- overlay-align paged ---
// Layers are aligned relative to the whole overlay.
#set page(width: 120pt, height: auto, margin: 5pt)
#overlay(
  rect(width: 80pt, height: 50pt, fill: aqua),
  align(center + horizon)[Middle],
  align(bottom + right, square(size: 8pt, fill: red)),
)

--- overlay-place paged ---
// Placed content is relative to the overlay, not to the page.
#set page(width: 120pt, height: auto, margin: 5pt)
#v(10pt)
#box(overlay(
  rect(width: 60pt, height: 40pt, fill: aqua),
  place(top + left, dx: 5pt, dy: 5pt, square(size: 8pt, fill: red)),
  place(bottom + right, square(size: 8pt, fill: blue)),
))

--- overlay-block-alignment paged ---
// The overlay itself is a block that respects alignment.
#set page(width: 120pt, height: auto, margin: 5pt)
#align(right, overlay(square(size: 20pt, fill: aqua), [A]))

--- overlay-relative paged ---
// Relative sizes in a layer resolve against the available space.
#set page(width: 120pt, height: auto, margin: 5pt)
#overlay(
  rect(width: 100%, height: 30pt, fill: aqua),
  align(right)[Right],
  align(bottom)[Bottom],
)

--- overlay-empty paged ---
#set page(width: 50pt, height: auto, margin: 5pt)
A
#overlay()
B
