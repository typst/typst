// Test drop caps.

--- drop-cap paged ---
#set page(width: 140pt)
#drop-cap[O]nce upon a time, there was a paragraph that started with a large
initial letter. It sank three lines deep into the text.

--- drop-cap-justify paged ---
// The optimized line breaker accounts for the narrower first lines.
#set page(width: 140pt)
#set par(justify: true)
#drop-cap[T]he first three lines leave room for the initial, and the lines
after them use the full width of the region again.

--- drop-cap-lines paged ---
#set page(width: 140pt)
#drop-cap(lines: 2)[T]wo lines next to the initial, then the text continues at
the full width of the page.

#drop-cap(lines: 4, gap: 0pt)[F]our lines next to the initial without any gap,
then the text continues at the full width of the page.

--- drop-cap-styled paged ---
// The body keeps its styles and a show-set rule applies.
#set page(width: 140pt)
#show drop-cap: set text(fill: eastern, weight: "bold")
#drop-cap[#emph[W]]hen the initial is styled, it is still scaled to span the
first three lines of the paragraph.

--- drop-cap-leading paged ---
// The drop cap follows the leading and the text size.
#set page(width: 140pt)
#set par(leading: 1em)
#set text(8pt)
#drop-cap[L]arger leading spreads the lines apart, so the initial grows with
them to reach the baseline of the third line.

--- drop-cap-indent paged ---
// The drop cap replaces the first-line indent. A hanging indent applies to the
// lines after it.
#set page(width: 140pt)
#set par(first-line-indent: (amount: 1em, all: true), hanging-indent: 1em)
#drop-cap[H]anging indent applies only to the lines after the drop cap, and
there is no first-line indent in this paragraph.

--- drop-cap-rtl paged ---
#set page(width: 140pt)
#set text(lang: "he", font: ("Libertinus Serif", "Noto Serif Hebrew"))
#drop-cap[ב]ראשית ברא אלהים את השמים ואת הארץ. והארץ היתה תהו ובהו וחשך על פני
תהום ורוח אלהים מרחפת על פני המים.

--- drop-cap-short paged ---
// The paragraph after a short one flows around the drop cap.
#set page(width: 140pt)
#drop-cap[S]hort.

The next paragraph makes room for the rest of the drop cap, and then uses the
full width again.

--- drop-cap-short-blocks paged ---
// A heading next to the drop cap becomes narrower. A list that would reach
// below the drop cap moves below it.
#set page(width: 140pt)
#drop-cap(lines: 5)[S]hort.
= Heading
- One
- Two
- Three
- Four

--- drop-cap-short-alone paged ---
// The block encloses the drop cap.
#set page(width: 140pt, height: auto)
#block(stroke: 0.5pt, inset: 2pt, par[#drop-cap[S]hort.])
After the block.

--- drop-cap-short-justify paged ---
#set page(width: 140pt)
#set par(justify: true)
#drop-cap(lines: 4)[S]hort.

A justified paragraph next to the rest of the drop cap, whose lines break for
the narrower space and then for the full width.

--- drop-cap-short-grid paged ---
#set page(width: 140pt, height: 120pt, margin: (x: 8pt, top: 10pt, bottom: 8pt), baseline-grid: 10pt)
#set text(size: 8pt, top-edge: 0.8em, bottom-edge: -0.2em)
#set par(leading: 10pt - 1em, spacing: 10pt - 1em)
#drop-cap[S]hort.

The next paragraph flows around the drop cap on the baseline grid.

--- drop-cap-not-first paged ---
// Warning: 7-18 drop cap is not at the start of a paragraph
// Hint: 7-18 it is laid out like normal text
Text #drop-cap[X] after.

--- drop-cap-box paged ---
// Inline content that isn't a paragraph has no drop cap.
// Warning: 7-18 drop cap is not at the start of a paragraph
// Hint: 7-18 it is laid out like normal text
#box[#drop-cap[B]ox]

--- drop-cap-html html ---
#drop-cap[O]nce upon a time.

#drop-cap(lines: 2, gap: 2pt)[T]wice.
