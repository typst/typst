// Test page-scoped placement.

--- place-page-corners paged ---
// Alignment and offsets refer to the page including its margins.
#set page(width: 100pt, height: 80pt, margin: 20pt)
#let dot(fill) = square(size: 8pt, fill: fill)
#place(scope: "page", top + left, dot(red))
#place(scope: "page", top + right, dx: -2pt, dy: 2pt, dot(green))
#place(scope: "page", bottom + left, dot(blue))
#place(scope: "page", bottom + right, dx: -50%, dot(eastern))
Text

--- place-page-current-y paged ---
// Without vertical alignment, the anchor's vertical position is kept.
#set page(width: 100pt, height: 100pt, margin: 20pt)
First
#place(scope: "page", left, rect(width: 10pt, height: 10pt, fill: aqua))
Second
#place(scope: "page", right, dy: -2pt, rect(width: 10pt, height: 10pt, fill: red))
Third

--- place-page-anchor-page paged ---
// The placement appears on the page where its anchor lands.
#set page(width: 100pt, height: 70pt, margin: 15pt)
#lorem(30)
#place(scope: "page", top + center, rect(fill: aqua)[Here])
#lorem(5)

--- place-page-columns paged ---
// Page-scoped placement ignores columns.
#set page(width: 120pt, height: 80pt, margin: 10pt, columns: 2)
#lorem(10)
#place(scope: "page", center + horizon, circle(radius: 10pt, fill: red))
#lorem(10)

--- place-page-relative-size paged ---
// Relative sizes resolve against the page.
#set page(width: 100pt, height: 60pt, margin: 20pt)
#place(scope: "page", top, rect(width: 100%, height: 50%, fill: aqua))
Text

--- place-page-styled paged ---
// Local styles apply to the placed content.
#set page(width: 100pt, height: 50pt, margin: 10pt)
#[
  #set text(fill: red)
  #place(scope: "page", bottom + right)[Red]
]
Black

--- place-page-float paged ---
// Error: 2-47 page-scoped placement cannot be floating
// Hint: 2-47 try using `scope: "parent"` instead
#place(scope: "page", top, float: true)[Hello]

--- place-page-in-container paged ---
// Error: 8-40 page-scoped placement is only available at the top level
// Hint: 8-40 try moving the `place` call out of its container
#block(place(scope: "page", top)[Hello])

--- place-page-figure paged ---
// Error: 2-45 page-scoped placement is not available for figures
// Hint: 2-45 try placing the figure with `place(scope: "page", ..)`
#figure(scope: "page", rect(), caption: [A])
