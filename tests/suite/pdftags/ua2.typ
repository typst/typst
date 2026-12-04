--- ua2-tags-structure-destinations pdftags ---
#set pdf(standard: "ua-2")
#set heading(numbering: "1.")
#outline()

= Introduction <intro>
See @intro and #link(<data>)[the data].

= Data <data>

--- ua2-tags-footnote pdftags ---
#set pdf(standard: "ua-2")
Text with a note.#footnote[The note.]

--- ua2-tags-containment pdftags ---
#set pdf(standard: "ua-2")
/ Term: Description

#figure(
  table(columns: 2, [A], [B]),
  caption: [A table],
)

#quote(block: true)[A quote]

--- ua2-link-position pdftags ---
#set pdf(standard: "ua-2")
// Error: 10-44 PDF/UA-2 error: links must point to an element
// Hint: 10-44 PDF/UA-2 requires links within the document to lead to the tag of an element
// Hint: 10-44 link to a label or a location instead of a position
#context link(here().position())[somewhere]

--- ua2-link-untagged-target pdftags ---
#set pdf(standard: "ua-2")
A random location <somewhere>

// Error: 2-38 PDF/UA-2 error: link target has no tag
// Hint: 2-38 PDF/UA-2 requires links within the document to lead to the tag of an element
// Hint: 2-38 link to an element such as a heading, figure, table, or equation
#link(<somewhere>)[link to somewhere]
