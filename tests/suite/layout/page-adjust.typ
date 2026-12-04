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

--- page-this-horizontal-margin eval ---
// Error: 20-31 the `left` margin cannot change without a page break
// Hint: 20-31 use a `page` set rule to change it from the next page on
#page.this(margin: (left: 1cm))

--- page-this-unknown-margin eval ---
// Error: 20-31 unexpected key "side", valid keys are "top", "bottom", and "y"
#page.this(margin: (side: 1cm))

--- page-this-margin-not-dict eval ---
// Error: 20-23 expected dictionary, found length
#page.this(margin: 1cm)

--- page-this-html html ---
Hi
// Warning: 2-27 page adjustment was ignored during HTML export
#page.this(numbering: "1")
there
