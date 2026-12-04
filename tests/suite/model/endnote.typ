// Test endnotes and endnote listings.

--- endnote-basic paged html ---
Dumplings are popular.#endnote[Especially among pirates.]
They come in many shapes.#endnote[Most of them are delicious.]

#endnotes()

--- endnote-space-collapsing paged html ---
A#endnote[A] \
A #endnote[B]

#endnotes(title: none)

--- endnote-per-chapter paged html ---
// Each listing shows the endnotes since the previous listing.
#show heading: it => {
  counter(endnote).update(0)
  it
}

= Arrival
The ship docked.#endnote[In Hamburg.]
It was late.#endnote[Around midnight.]
#endnotes(title: none)

= Departure
It left at dawn.#endnote[At five.]
#endnotes(title: none)

--- endnote-listing-without-notes paged ---
// A listing without notes shows nothing, not even its title.
#endnotes()
Before.#endnote[Note.]
#endnotes(title: [Notes])
#endnotes(title: [Empty])
After.

--- endnote-ref paged html ---
Typst is a typesetting system.#endnote[See typst.app.] <site>
It runs in the browser. @site
It is fast.#endnote(<site>)

#endnotes(title: none)

--- endnote-ref-not-counted paged ---
A#endnote[One] <one>
B#endnote(<one>)
C#endnote[Two]

#endnotes(title: none)

--- endnote-self-ref paged ---
// Error: 2-14 endnote cannot reference itself
#endnote(<a>) <a>

--- endnote-ref-to-other-element paged ---
= Heading <h>
// Error: 2-14 referenced element should be an endnote
#endnote(<h>)

--- endnote-numbering paged ---
#set endnote(numbering: "*")
Stars#endnote[One] and daggers.#endnote[Two]

#endnotes(title: none)

--- endnote-counter-display paged ---
#set endnote(numbering: "i")
A#endnote[One] B#endnote[Two]
#context counter(endnote).display()

#endnotes(title: none)

--- endnote-entry-set-and-show paged ---
#show endnote: set text(red)
#show endnote.entry: set text(8pt, style: "italic")
#set endnote.entry(indent: 0pt)

Beautiful endnotes.#endnote[Wonderful, aren't they?]

#endnotes(title: none)

--- endnote-entry-show-rule paged html ---
#show endnote.entry: it => {
  let loc = it.note.location()
  counter(endnote).display(at: loc, "1. ")
  it.note.body
}

A plain#endnote[Hello] listing.#endnote[World]

#endnotes(title: none)

--- endnote-title-lang paged ---
#set text(lang: "de")
Ein Satz.#endnote[Die Erklärung.]

#endnotes()

--- endnote-title-custom paged html ---
#set heading(numbering: "1.")
= Chapter
Text.#endnote[Note.]

#endnotes(title: [Chapter notes])

--- endnote-target paged html ---
// Explicit targets take precedence over the following auto listing.
#let aside(body) = block(
  stroke: (left: 1.5pt + blue),
  inset: (left: 1em),
  context {
    body
    endnotes(title: none, target: selector(endnote).within(here()))
  },
)

Main text.#endnote[A main note.]
#aside[An aside.#endnote[Listed in the aside.]]
More text.#endnote[Another main note.]

#endnotes(title: none)

--- endnote-target-first-wins paged ---
// When two targets select the same note, the first listing shows it.
A#endnote[One]
#endnotes(title: [First], target: selector(endnote))
#endnotes(title: [Second], target: selector(endnote))

--- endnote-target-ignores-other-elements paged ---
= Heading
A#endnote[One]
#endnotes(title: none, target: heading)
#endnotes(title: [Auto])

--- endnote-unlisted paged ---
// Warning: 2-25 endnote is not shown in any endnote listing
// Hint: 2-25 add `#endnotes()` after this endnote to show it
#endnote[Nobody sees me]

--- endnote-unlisted-after-last-listing paged ---
A#endnote[Listed]
#endnotes(title: none)
// Warning: 3-16 endnote is not shown in any endnote listing
// Hint: 3-16 add `#endnotes()` after this endnote to show it
B#endnote[Lost]

--- endnote-nested paged ---
// An endnote within an endnote goes to the next listing.
A#endnote[B#endnote[C]]
#endnotes(title: [First])
#endnotes(title: [Second])

--- endnote-with-footnote paged ---
#set page(height: 120pt)
A#endnote[With a footnote.#footnote[Down here.]]
#endnotes(title: none)

--- endnote-break-across-pages paged ---
#set page(height: 80pt)
#for i in range(6) [Text #i.#endnote[Note #i.] ]
#endnotes(title: none)

--- endnote-bundle bundle ---
// Each document lists only its own endnotes.
// Warning: 23-37 endnote is not shown in any endnote listing
// Hint: 23-37 add `#endnotes()` after this endnote to show it
#document("a.html")[A#endnote[In A.]]
#document("b.html")[B#endnote[In B.] #endnotes(title: none)]
