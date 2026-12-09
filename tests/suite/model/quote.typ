// Test the quote element.

--- quote-dir-author-pos paged pdftags ---
#set pdf(standard: "ua-1")
// Text direction affects author positioning
#set text(font: ("Libertinus Serif", "Noto Sans Arabic"))
And I quote: #quote(attribution: [René Descartes])[cogito, ergo sum].

#set text(lang: "ar")
#quote(attribution: [عالم])[مرحبًا]

--- quote-dir-align paged pdftags ---
#set pdf(standard: "ua-1")
// Text direction affects block alignment
#set text(font: ("Libertinus Serif", "Noto Sans Arabic"))
#set quote(block: true)
#quote(attribution: [René Descartes])[cogito, ergo sum]

#set text(lang: "ar")
#quote(attribution: [عالم])[مرحبًا]

--- quote-block-spacing paged ---
// Spacing with other blocks
#set quote(block: true)
#set text(8pt)

#lines(3)
#quote(lines(3))
#lines(3)

--- quote-inline paged ---
// Inline citation
#set text(8pt)
#quote(attribution: <tolkien54>)[In a hole in the ground there lived a hobbit.]

#show bibliography: none
#bibliography("/assets/bib/works.bib")

--- quote-cite-heading-error paged ---
#set heading(numbering: "1.1")

= Heading <h>
// Error: 2-48 citation key `h` is not present in the bibliography
#quote(attribution: <h>, block: true, lorem(5))

#bibliography(bytes(""))

--- quote-cite-format-label-or-numeric paged ---
// Citation-format: label or numeric
#set text(8pt)
#set quote(block: true)
#quote(attribution: <tolkien54>)[In a hole in the ground there lived a hobbit.]

#show bibliography: none
#bibliography("/assets/bib/works.bib", style: "ieee")

--- quote-cite-format-note paged ---
// Citation-format: note
#set text(8pt)
#set quote(block: true)
#quote(attribution: <tolkien54>)[In a hole in the ground there lived a hobbit.]

#show bibliography: none
#bibliography("/assets/bib/works.bib", style: "chicago-shortened-notes")

--- quote-cite-format-author-date paged ---
// Citation-format: author-date or author
#set text(8pt)
#set quote(block: true)
#quote(attribution: <tolkien54>)[In a hole in the ground there lived a hobbit.]

#show bibliography: none
#bibliography("/assets/bib/works.bib", style: "apa")

--- quote-nesting paged ---
// Test quote selection.
#set page(width: auto)
#set text(lang: "en")
=== EN
#quote[An apostroph'] \
#quote[A #quote[nested] quote] \
#quote[A #quote[very #quote[nested]] quote]

#set text(lang: "de")
=== DE
#quote[Satz mit Apostroph'] \
#quote[Satz mit #quote[Zitat]] \
#quote[A #quote[very #quote[nested]] quote]

#set smartquote(alternative: true)
=== DE Alternative
#quote[Satz mit Apostroph'] \
#quote[Satz mit #quote[Zitat]] \
#quote[A #quote[very #quote[nested]] quote]

--- quote-nesting-custom paged html ---
// With custom quotes.
#set smartquote(quotes: (single: ("<", ">"), double: ("(", ")")))
#quote[A #quote[nested] quote]

--- quote-plato html ---
#set quote(block: true)

#quote(attribution: [Plato])[
  ... ἔοικα γοῦν τούτου γε σμικρῷ τινι αὐτῷ τούτῳ σοφώτερος εἶναι, ὅτι
  ἃ μὴ οἶδα οὐδὲ οἴομαι εἰδέναι.
]
#quote(attribution: [from the Henry Cary literal translation of 1897])[
  ... I seem, then, in just this little thing to be wiser than this man at
  any rate, that what I do not know I do not think I know either.
]

--- quote-nesting-html html ---
When you said that #quote[he surely meant that #quote[she intended to say #quote[I'm sorry]]], I was quite confused.

--- quote-attribution-link html ---
#quote(
  block: true,
  attribution: link("https://typst.app/home")[typst.com]
)[
  Compose papers faster
]

--- quote-attribution-html html ---
A
#quote(block: true, attribution: [C])[B]
D

--- quote-par paged ---
// Ensure that an inline quote is part of a paragraph, but a block quote
// does not result in paragraphs.
#show par: highlight

An inline #quote[quote.]

#quote(block: true, attribution: [The Test Author])[
  A block-level quote.
]

--- issue-5536-quote-inline-quotes-false paged html ---
Lorem #quote(block: false, quotes: false)[dolor].

--- quote-custom-smartquotes-html html ---
// Only double quotes configured; single quotes fall back to language default.
#set smartquote(quotes: "«»")
#quote[A #quote[nested] quote]

--- quote-custom-smartquotes-text-lang-html html ---
// Only single quotes configured with German double quote default.
#set text(lang: "de")
#set smartquote(quotes: (single: "‹›"))
#quote[Ein #quote[verschachteltes] Zitat]

--- quote-custom-smartquotes-escaping-html html ---
// Escaping in CSS strings and HTML attributes.
#set smartquote(quotes: (
    double: ("'\"&<", "\\\n\r\u{0c}\t\u{7f}"),
    single: ("\u{0}a", "«\u{202F}"),
  ))
#quote[Escaped]

--- quote-custom-smartquotes-quotes-false-html html ---
// Explicit `quotes: false` overrides custom smartquote settings.
#set smartquote(quotes: "«»")
#quote(quotes: false)[Unquoted]

--- quote-custom-smartquotes-all-auto-html html ---
// All-auto dictionary does not emit CSS `quotes`.
#{
  set smartquote(quotes: (:))
  quote[Auto dict]
}
#{
  set smartquote(quotes: (double: auto, single: auto))
  quote[Explicit auto dict]
}
