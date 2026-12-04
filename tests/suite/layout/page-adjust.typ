// Test `page.this` and `page.next`.

--- page-this-chapter paged ---
#set page(height: 100pt, header: [Header], numbering: "1")
= Chapter
#page.this(header: none, margin: (top: 40pt))
#lorem(30)

--- page-this-later-page paged ---
#set page(height: 80pt, footer: [Footer])
#lorem(20)
#page.this(footer: [Special], fill: aqua.lighten(60%))
#lorem(10)

--- page-this-numbering paged ---
#set page(height: 60pt, numbering: "1")
#lorem(8)
#page.this(numbering: "(i)")
#lorem(16)

--- page-this-background-foreground paged ---
#set page(height: 60pt, background: rect(width: 100%, height: 100%, fill: green.lighten(80%)))
#page.this(
  background: none,
  foreground: align(right + bottom, text(red)[Top]),
)
#lorem(8)
#pagebreak()
#lorem(8)

--- page-this-margin-y paged ---
#set page(height: 80pt, margin: (y: 30pt))
#page.this(margin: (y: auto))
#lorem(12)
#page.next(margin: (top: 5pt, bottom: 10pt))
#lorem(12)

--- page-this-relative-margin paged ---
#set page(height: 100pt)
#page.this(margin: (top: 50%))
#lorem(10)

--- page-this-latest-wins paged ---
#set page(height: 60pt, header: [Header])
#page.this(header: [First])
Text.
#page.this(header: [Second])

--- page-this-and-next paged ---
#set page(height: 60pt, header: [Header])
#page.next(header: [Next])
#lorem(20)
#page.this(header: [This])
#lorem(10)

--- page-next-until-pagebreak paged ---
#set page(height: 50pt, footer: [Footer])
#page.next(footer: [Next])
#lorem(14)
#pagebreak()
After the break.

--- page-this-auto-height paged ---
#set page(height: auto, header: [Header])
#page.this(header: none, margin: (top: 10pt))
Short page.

--- page-this-columns paged ---
#set page(height: 80pt, columns: 2, header: [Header])
#page.this(header: none, margin: (top: 10pt))
#lorem(30)

--- page-this-moves-itself paged ---
#set page(height: 80pt, header: [Header])
#lorem(11)
// Warning: 2-32 page adjustment has no effect
// Hint: 2-32 it moves its own call to another page
// Hint: 2-32 try moving the call
#page.this(margin: (top: 60pt))
#lorem(5)

--- page-this-in-container paged ---
// Error: 9-32 `page.this` is only available at the top level
// Hint: 9-32 try moving the `page.this` call out of its container
#block[#page.this(header: none)]

--- page-next-in-columns paged ---
// Error: 14-37 `page.next` is only available at the top level
// Hint: 14-37 try moving the `page.next` call out of its container
#columns(2)[#page.next(header: none)]

--- page-this-unknown-margin eval ---
// Error: 20-31 unexpected key "side", valid keys are "left", "top", "right", "bottom", "outside", "inside", "x", "y", and "rest"
#page.this(margin: (side: 1cm))

--- page-this-margin-x paged ---
// The paragraph breaks into lines anew for the wider second page.
#set page(width: 160pt, height: 100pt)
#page.this(margin: (x: 40pt))
#lorem(50)

--- page-next-margin-x paged ---
// The paragraph breaks into lines anew for the narrower pages.
#set page(width: 160pt, height: 100pt)
#set par(justify: true)
#page.next(margin: (left: 50pt, right: 10pt))
#lorem(70)

--- page-this-margin-all paged ---
#set page(width: 160pt, height: 100pt, header: [Header])
#page.this(margin: 8pt, header: none)
#lorem(25)

--- page-this-margin-relative-x paged ---
#set page(width: 160pt, height: 100pt)
#page.this(margin: (x: 25%))
#lorem(20)

--- page-next-margin-two-sided paged ---
// Inside and outside margins alternate with the page number.
#set page(width: 160pt, height: 80pt, fill: aqua.lighten(80%))
#page.next(margin: (inside: 40pt, outside: 10pt))
#lorem(60)

--- page-this-columns-count paged ---
#set page(width: 200pt, height: 100pt)
#page.this(columns: 2)
#lorem(30)

#lorem(30)

--- page-next-columns-count paged ---
// The paragraph continues from one column into two.
#set page(width: 200pt, height: 100pt, columns: 2)
#page.next(columns: 1)
#lorem(70)

--- page-next-columns-balanced paged ---
#set page(width: 200pt, height: 100pt)
#set columns(balanced: true)
#page.next(columns: 3)
#lorem(60)

--- page-next-margin-block paged ---
// A breakable block keeps the width of the page it starts on.
#set page(width: 160pt, height: 80pt)
#page.next(margin: (x: 40pt))
#block(fill: aqua.lighten(60%), inset: 4pt, width: 100%, lorem(30))
#lorem(15)

--- page-next-margin-list paged ---
#set page(width: 160pt, height: 80pt)
#page.next(margin: (left: 40pt))
#list(..range(10).map(i => [Item #i]))

--- page-next-margin-baseline-grid paged ---
#set page(width: 160pt, height: 90pt, margin: (x: 10pt, y: 10pt), baseline-grid: 10pt)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em)
#page.next(margin: (x: 30pt))
#lorem(60)

--- page-this-html html ---
Hi
// Warning: 2-27 page adjustment was ignored during HTML export
#page.this(numbering: "1")
there
