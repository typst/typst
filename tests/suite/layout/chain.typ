// Test chains of linked layout regions.

--- chain-basic paged ---
#set page(width: 120pt, height: 100pt, margin: 5pt)
#set chain.slot(width: 50pt)
#chain("story")[#lorem(15)]
#place(top + left, chain.slot("story", height: 90pt))
#place(top + right, chain.slot("story", height: 40pt))

--- chain-document-order paged ---
// Slots are filled in document order, not in visual order.
#set page(width: 120pt, height: 100pt, margin: 5pt)
#set chain.slot(width: 50pt)
#chain("story")[#lorem(15)]
#place(bottom + right, rect(inset: 0pt, chain.slot("story", height: 40pt)))
#place(top + left, rect(inset: 0pt, chain.slot("story", height: 90pt)))

--- chain-across-pages paged ---
#set page(width: 80pt, height: 80pt, margin: 5pt)
#chain("story")[#lorem(12)]
#place(bottom, chain.slot("story", width: 70pt, height: 30pt))
#pagebreak()
#chain.slot("story", width: 70pt, height: 70pt)

--- chain-in-containers paged ---
// Slots are blocks and work without placement, too.
#set page(width: 140pt, height: auto, margin: 5pt)
#set chain.slot(width: 60pt)
#chain("story")[#lorem(12)]
#grid(
  columns: 2,
  gutter: 10pt,
  rect(inset: 0pt, chain.slot("story", height: 60pt)),
  rect(inset: 0pt, chain.slot("story", height: 30pt)),
)

--- chain-styles paged ---
// The content is styled where the chain is written, not where its slots are.
#set page(width: 120pt, height: 80pt, margin: 5pt)
#set text(fill: eastern)
#show strong: set text(red)
#chain("story")[*Text* in the chain: #lorem(5)]
#set text(fill: black, size: 6pt)
#show strong: set text(blue)
#chain.slot("story", width: 110pt, height: 45pt)
*Text* after the slot.

--- chain-colbreak paged ---
// A column break moves to the next slot.
#set page(width: 120pt, height: 60pt, margin: 5pt)
#set chain.slot(width: 50pt, height: 50pt)
#chain("story")[First #colbreak() Second]
#place(top + left, rect(inset: 0pt, chain.slot("story")))
#place(top + right, rect(inset: 0pt, chain.slot("story")))

--- chain-alignment paged ---
// Slots are regions with a fixed size, so the content can align in them.
#set page(width: 120pt, height: 60pt, margin: 5pt)
#set chain.slot(width: 50pt, height: 50pt)
#chain("story")[
  #align(center)[Top]
  #v(1fr)
  #align(right)[Bottom]
  #colbreak()
  #align(center + horizon)[Middle]
]
#place(top + left, rect(inset: 0pt, chain.slot("story")))
#place(top + right, rect(inset: 0pt, chain.slot("story")))

--- chain-introspection paged ---
// Elements in a chain are located in the slot that shows them.
#set page(width: 100pt, height: 80pt, margin: 5pt, numbering: "1")
#set heading(numbering: "1.")
#outline(title: none)
#chain("story")[
  = Alpha
  #colbreak()
  = Beta
  On page #context here().page().
]
#chain.slot("story", width: 90pt, height: 15pt)
#pagebreak()
#chain.slot("story", width: 90pt, height: 50pt)

--- chain-multiple paged ---
// Several chains are independent of each other.
#set page(width: 120pt, height: 70pt, margin: 5pt)
#set chain.slot(width: 50pt, height: 25pt)
#chain("a")[#text(red, lorem(4))]
#chain("b")[#text(blue, lorem(4))]
#place(top + left, chain.slot("a"))
#place(top + right, chain.slot("b"))
#place(bottom + left, chain.slot("a"))
#place(bottom + right, chain.slot("b"))

--- chain-empty paged ---
#set page(width: 60pt, height: 40pt, margin: 5pt)
#chain("story")[]
#rect(inset: 0pt, chain.slot("story", width: 50pt, height: 20pt))

--- chain-overflow paged ---
// The content that does not fit is not shown, but its elements still exist.
#set page(width: 80pt, height: 60pt, margin: 5pt)
// Warning: 1:2-3:2 content of chain "story" does not fit into its slots
// Hint: 1:2-3:2 the content that does not fit is not shown
// Hint: 1:2-3:2 add another `chain.slot` or enlarge the existing ones
#chain("story")[#lorem(20)
  = Hidden
]
#chain.slot("story", width: 70pt, height: 30pt)
#context query(heading).len()

--- chain-no-slots paged empty ---
// Warning: 2-24 chain "story" has no slots
// Hint: 2-24 its content is not shown
// Hint: 2-24 show it with `chain.slot("story", width: .., height: ..)`
#chain("story")[Hidden]

--- chain-missing paged ---
// Error: 2-48 chain "story" does not exist
// Hint: 2-48 create it with `#chain("story")[..]`
#chain.slot("story", width: 20pt, height: 20pt)

--- chain-duplicate paged ---
#chain("story")[A]
// Error: 2-19 chain "story" is defined multiple times
// Hint: 2-19 chain names must be unique
#chain("story")[B]
#chain.slot("story", width: 20pt, height: 20pt)

--- chain-different-widths paged ---
// The paragraph breaks into lines anew for each slot.
#set page(width: 160pt, height: 140pt)
#set par(justify: true)
#chain("story")[#lorem(20)]
#chain.slot("story", width: 60pt, height: 40pt)
#chain.slot("story", width: 140pt, height: 30pt)
#chain.slot("story", width: 90pt, height: 40pt)

--- chain-different-widths-side-by-side paged ---
#set page(width: 200pt, height: 100pt)
#chain("story")[
  = Heading
  #lorem(18)
]
#grid(
  columns: (50pt, 1fr),
  gutter: 10pt,
  chain.slot("story", width: 50pt, height: 80pt),
  chain.slot("story", width: 120pt, height: 80pt),
)

--- chain-different-widths-list paged ---
// A breakable block keeps the width of the slot it starts in.
#set page(width: 160pt, height: 120pt)
#chain("story")[#list(..range(6).map(i => [Item #i]))]
#chain.slot("story", width: 60pt, height: 40pt)
#chain.slot("story", width: 120pt, height: 40pt)

--- chain-slot-without-width paged ---
#chain("story")[A]
// Error: 2-35 chain slot needs a width
// Hint: 2-35 pass `width` to `chain.slot` or set it with `#set chain.slot(width: ..)`
#chain.slot("story", height: 20pt)

--- chain-slot-em-width paged ---
// Em lengths resolve where the slot is, so these widths are equal.
#set page(width: 100pt, height: 80pt, margin: 5pt)
#chain("story")[#lorem(3)]
#chain.slot("story", width: 4em, height: 25pt)
#text(size: 5pt, chain.slot("story", width: 8em, height: 25pt))

--- chain-html html ---
// In HTML, the content stays where the chain is written.
#chain("story")[= Story]
#chain.slot("story", width: 20pt, height: 20pt)

--- chain-footnote paged ---
// Footnotes in a chain move to the page of the slot that shows them.
#set page(width: 120pt, height: 100pt, margin: 5pt)
#chain("story")[Text#footnote[Note] in a chain.]
#place(top + right, chain.slot("story", width: 50pt, height: 40pt))
