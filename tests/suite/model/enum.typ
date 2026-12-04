// Test enumerations.

--- enum-function-call paged ---
#enum[Embrace][Extend][Extinguish]

--- enum-number-override-nested paged pdftags ---
#set pdf(standard: "ua-1")
0. Before first!
1. First.
   2. Indented

+ Second

--- enum-built-in-loop paged ---
// Test automatic numbering in summed content.
#for i in range(5) {
   [+ #numbering("I", 1 + i)]
}

--- list-mix paged ---
// Mix of different lists
- Bullet List
+ Numbered List
/ Term: List

--- enum-syntax-at-start paged ---
// In the line.
1.2 \
This is 0. \
See 0.3. \

--- enum-syntax-edge-cases paged ---
// Edge cases.
+
Empty \
+Nope \
a + 0.

--- enum-syntax-number-length paged ---
// Ensure that indentation works from the beginning of a number, not the end.

10. a
   11. b
 12. c // same level as b
  13. d // indented past c
14. e

--- enum-in-align-in-block paged ---
// The marker doesn't move as the list body expands and aligns itself.
// However, with `block`, the list body does not expand, so the marker is also
// aligned.
+ a
+ b
#align(right)[+ c]
#align(right, block[+ d])

--- enum-in-align-centering paged ---
+ $ x $
#align(right)[+ $ y $]
#align(right, block[+ $ z $])

--- enum-number-override paged ---
// Test item number overriding.
1. first
+ second
5. fifth

#enum(
   enum.item(1)[First],
   [Second],
   enum.item(5)[Fifth]
)

--- enum-item-number-optional paged ---
#enum.item[First]
#enum.item[Second]

--- enum-numbering-pattern paged ---
// Test numbering pattern.
#set enum(numbering: "(1.a.*)")
+ First
+ Second
  2. Nested
     + Deep
+ Normal

--- enum-numbering-full paged ---
// Test full numbering.
#set enum(numbering: "1.a.", full: true)
+ First
  + Nested

--- enum-numbering-reversed paged ---
// Test reverse numbering.
#set enum(reversed: true)
+ Coffee
+ Tea
+ Milk

--- enum-numbering-reversed-overridden paged ---
// Test reverse numbering with overridden numbers.
#set enum(reversed: true)
+ A
+ B
+ C
9. D
+ E
+ F

--- enum-numbering-closure paged ---
// Test numbering with closure.
#enum(
  start: 3,
  spacing: 0.65em - 3pt,
  tight: false,
  numbering: n => text(
    fill: (red, green, blue).at(calc.rem(n, 3)),
    numbering("A", n),
  ),
  [Red], [Green], [Blue], [Red],
)

--- enum-start html ---
#enum(
  start: 3,
  [Skipping],
  [Ahead],
)

--- enum-numbering-closure-nested paged ---
// Test numbering with closure and nested lists.
#set enum(numbering: n => super[#n])
+ A
  + B
+ C

--- enum-numbering-closure-nested-complex paged ---
// Test numbering with closure and nested lists.
#set text(font: "New Computer Modern")
#set enum(numbering: (..args) => math.mat(args.pos()), full: true)
+ A
  + B
  + C
    + D
+ E
+ F

--- enum-numbering-pattern-empty eval ---
// Error: 22-24 invalid numbering pattern
#set enum(numbering: "")

--- enum-numbering-pattern-invalid eval ---
// Error: 22-28 invalid numbering pattern
#set enum(numbering: "(())")

--- enum-numbering-huge paged ---
// Test values greater than 32-bits
100000000001. A
+             B

--- enum-number-align-unaffected paged ---
// Alignment shouldn't affect number
#set align(horizon)

+ ABCDEF\ GHIJKL\ MNOPQR
   + INNER\ INNER\ INNER
+ BACK\ HERE

--- enum-number-align-default paged ---
// Enum number alignment should be 'end' by default
1. a
10. b
100. c

--- enum-number-align-specified paged ---
#set enum(number-align: start)
1.  a
8.  b
16. c

--- enum-number-align-2d paged ---
#set enum(number-align: center + horizon)
1.  #box(fill: teal, inset: 10pt )[a]
8.  #box(fill: teal, inset: 10pt )[b]
16. #box(fill: teal,inset: 10pt )[c]

--- enum-number-align-unfolded paged ---
// Number align option should not be affected by the context.
#set align(center)
#set enum(number-align: start)

4.  c
8.  d
16. e\ f
   2.  f\ g
   32. g
   64. h

--- enum-number-align-unfolded-mixed paged ---
// Verify whether overriding vertical alignment causes horizontal alignment to
// be inherited from the context.
#set align(center)
#set enum(
  number-align: top,
  numbering: n => "1" * n,
)

+ abc
+ abc
+ abc

--- enum-number-align-values paged empty ---
// Test valid number align values (horizontal and vertical)
#set enum(number-align: start)
#set enum(number-align: end)
#set enum(number-align: left)
#set enum(number-align: center)
#set enum(number-align: right)
#set enum(number-align: top)
#set enum(number-align: horizon)
#set enum(number-align: bottom)

--- enum-par paged html ---
// Check whether the contents of enum items become paragraphs.
#show par: it => if target() != "html" { highlight(it) } else { it }

// No paragraphs.
#block[
  + Hello
  + World
]

#block[
  + Hello // Paragraphs

    From
  + World // No paragraph because it's a tight enum
]

#block[
  + Hello // Paragraphs

    From

    The

  + World // Paragraph because it's a wide enum
]

--- issue-2530-enum-item-panic paged ---
// Enum item (pre-emptive)
#enum.item(auto)[Hello]
#enum.item(17)[Hello]

--- issue-5503-enum-in-align paged ---
// `align` is block-level and should interrupt an enum.
+ a
+ b
#align(right)[+ c]
+ d

--- issue-5719-enum-nested paged ---
// Enums can be immediately nested.
1. A
2. 1. B
   2. C
+ + D
  + E
+ = F
  G

--- issue-529-enum-center-alignment paged ---
#set page(width: 2cm)
+ A
+ #align(center)[B]
+ $ C $

--- issue-1204-enum-baseline-alignment paged ---
+ A
+ $ sum_(i = 1)^n overbrace(x^6, y) $
+ #box(baseline: 1cm)[C]
+ #v(1cm) D
+ #text(48pt)[E]
+ #block(inset: 10pt, stroke: red)[Hello world!]
+ #rect[Hello world!]

--- issue-905-enum-numbering-braced-separators paged ---
// Braced patterns end each level with the text up to the next counting symbol.
#set enum(numbering: "{1}.{a})")
+ First
  + Nested
    + Deep
+ Second
#set enum(full: true)
+ Full
  + Nested

--- enum-resume paged html ---
+ Preheat the oven
+ Grease the pan

Prepare the batter.

#set enum(resume: true)
+ Pour in the batter
+ Bake

Let it cool.

+ Serve

--- enum-resume-without-predecessor paged ---
// Without a preceding enumeration, numbering starts as usual.
#set enum(resume: true)
+ First
+ Second

--- enum-resume-nested paged ---
// Nested enumerations continue the closest preceding one on the same level,
// and enumerations on other levels in between don't interrupt.
+ Top
  + Nested
  + Nested
+ Top
  #set enum(resume: true)
  + Continued

Text

#enum(resume: true)[Continued top][Continued top]

--- enum-resume-after-nested paged ---
// A nested enumeration in the preceding one doesn't interrupt resuming.
+ One
  + Nested
+ Two
Text
#set enum(resume: true)
+ Three

--- enum-resume-after-nested-call paged ---
+ One
  + Nested
+ Two
Text
#enum(resume: true)[Three]

--- enum-resume-nested-after-deeper paged ---
// The same holds when the resumed enumeration is nested itself.
+ Top
  + One
    + Nested
  + Two
  Text
  #set enum(resume: true)
  + Three
  Text
  #enum(resume: true)[Four]

--- enum-resume-start paged ---
// An explicit start takes precedence over resuming. Later enumerations resume
// after it and explicit item numbers carry over, too.
+ One
+ Two

#enum(start: 10, resume: true)[Ten][Eleven]

#set enum(resume: true)
+ Twelve
7. Seven
+ Eight

Text

+ Nine

--- enum-resume-reversed paged ---
// A reversed enumeration continues counting down.
#set enum(reversed: true)
#enum(start: 5)[Five][Four][Three]

#enum(resume: true)[Two][One]

--- enum-resume-chain paged ---
// A long chain of resumed enumerations converges.
#set enum(resume: true)
#for i in range(8) [
  + Item
  #parbreak()
  Text
]

--- enum-ref paged html ---
+ Weigh the flour <weigh>
+ Knead the dough

Skip @weigh at your own risk.

#set enum(supplement: [Step])
+ Rest the dough <rest>

See @rest and @rest[Stage].

--- enum-ref-nested paged html ---
+ Preparation
  + Weigh <weigh>
    + Sift <sift>
+ Baking
  + Preheat <preheat>

@weigh, @sift, @preheat

#set enum(numbering: "1.a)")
+ Mix
  + Stir <stir>

@stir

--- enum-ref-numbering-function paged ---
// A numbering function receives the same numbers as in the list itself.
#set enum(numbering: n => [(#n)])
+ A
  + B <b>

#set enum(numbering: (..n) => n.pos().map(str).join("-"), full: true)
+ C
  + D <d>

@b, @d

--- enum-ref-label-on-item paged ---
// Labels can be attached to the item itself, too.
#enum(
  enum.item[A],
  enum.item(5)[B],
)

+ C
#enum.item[D] <d>

@d

--- enum-ref-start-and-resume paged ---
// References show the numbers that the list shows.
#enum(start: 3)[A][B <b>]
#set enum(resume: true)
+ C
9. D <d>
+ E <e>

@b, @d, @e

--- enum-ref-supplement-function paged ---
#set enum(supplement: it => if it.number == 1 [Stage] else [Step])
+ First <first>
+ Second <second>

@first, @second

--- enum-ref-in-bullet-item paged ---
// An enumeration within a bullet list item can be referenced.
- Bullet
  + Numbered <numbered>

@numbered

--- enum-ref-bullet-list paged ---
- Bullet <bullet>

// Error: 1-8 cannot reference an item of a bullet list
// Hint: 1-8 only items of numbered lists (`enum`) have a number
@bullet

--- enum-ref-bullet-list-in-enum paged ---
+ Numbered
  - Bullet <bullet>

// Error: 1-8 cannot reference an item of a bullet list
// Hint: 1-8 only items of numbered lists (`enum`) have a number
@bullet

--- enum-ref-bullet-list-item paged ---
#list.item[Bullet] <bullet>

// Error: 1-8 cannot reference an item of a bullet list
// Hint: 1-8 only items of numbered lists (`enum`) have a number
@bullet

--- enum-ref-term-list paged ---
/ Term: Description <term>

// Error: 1-6 cannot reference an item of a term list
// Hint: 1-6 only items of numbered lists (`enum`) have a number
@term

--- enum-ref-figurable paged ---
// Figurable elements keep their hint, even within an item.
+ #table[A] <table>

// Error: 1-7 cannot reference table directly, try putting it into a figure
@table
