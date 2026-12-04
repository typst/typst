--- logical-children-tags-place-within-artifact pdftags ---
#set pdf(standard: "ua-1")
// Error: 2:4-4:4 PDF/UA-1 error: PDF artifacts may not contain links
// Hint: 2:4-4:4 references, citations, and footnotes are also considered links in PDF
#pdf.artifact[
  #link("tel:123")[
    #place(float: true, top + left, rect(fill: red))
  ]
]

--- logical-children-tags-link-within-place-within-artifact pdftags ---
#set pdf(standard: "ua-1")
// Error: 3:6-5:6 PDF/UA-1 error: PDF artifacts may not contain links
// Hint: 3:6-5:6 references, citations, and footnotes are also considered links in PDF
#pdf.artifact[
  #place(float: true, top + left)[
    #link("tel:123")[
      #rect(fill: red)
    ]
  ]
]

--- logical-children-tags-footnote-in-tiling pdftags ---
#set pdf(standard: "ua-1")
// Error: PDF/UA-1 error: PDF artifacts may not contain links
// Hint: a link was used within a tiling
// Hint: references, citations, and footnotes are also considered links in PDF
#rect(width: 90pt, height: 90pt, fill: tiling(size: (30pt, 30pt))[
  #footnote[hi]
])

--- logical-children-tags-place-in-tiling pdftags empty ---
#set pdf(standard: "ua-1")
#rect(width: 90pt, height: 90pt, fill: tiling(size: (30pt, 30pt))[
  #place(float: true, top + right)[hi]
])

--- logical-children-tags-decorations-in-broken-grid-cell pdftags ---
#set pdf(standard: "ua-1")
#set page(height: 50pt)
#grid(
  columns: 2,
  underline[
    #lorem(10)
  ],
  overline[
    #lorem(10)
  ],
)

--- logical-children-tags-hide-around-footnote pdftags ---
#set pdf(standard: "ua-1")
#hide[
  Some text #footnote[explanation].
]

Some other text.

--- logical-children-tags-hide-around-place pdftags ---
#set pdf(standard: "ua-1")
#hide[
  Some text #place(float: true, bottom + right)[explanation].
]

Some other text.


--- logical-children-tags-underline-around-footnote pdftags ---
#set pdf(standard: "ua-1")
#underline[
  Some text #footnote[explanation].
]

Some other text.

--- logical-children-tags-underline-around-place paged pdftags ---
#set pdf(standard: "ua-1")
#underline[
  Some text #place(float: true, bottom + right)[explanation].
]

Some other text.

--- logical-children-tags-place-page pdftags ---
#set pdf(standard: "ua-1")
First paragraph.

#place(scope: "page", bottom + right, dx: -1cm, dy: -1cm)[Corner]
Second paragraph.

--- logical-children-tags-margin-note pdftags ---
#set pdf(standard: "ua-1")
#set page(margin: (right: 3cm))
Some text#margin-note[A note.] and more text.

Another paragraph.
