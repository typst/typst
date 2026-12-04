// Test alignment of block equations.
// Test show rules on equations.

--- math-equation-numbering paged html ---
#show: it => context {
  set page(width: 150pt) if target() == "paged"
  it
}
#set math.equation(numbering: "(I)")

We define $x$ in preparation of @fib:
$ phi.alt := (1 + sqrt(5)) / 2 $ <ratio>

With @ratio, we get
$ F_n = round(1 / sqrt(5) phi.alt^n) $ <fib>

--- math-equation-font paged html ---
// Test different font.
#show math.equation: set text(font: "Noto Sans Math")
$ v := vec(1 + 2, 2 - 4, sqrt(3), arrow(x)) + 1 $

--- math-equation-show-rule paged html ---
This is small: $sum_(i=0)^n$

#show math.equation: math.display
This is big: $sum_(i=0)^n$

--- math-equation-align-unnumbered paged html ---
// Test unnumbered
#let eq(alignment) = {
  show math.equation: set align(alignment)
  $ a + b = c $
}

#eq(center)
#eq(left)
#eq(right)

#set text(dir: rtl)
#eq(start)
#eq(end)

--- math-equation-align-numbered paged html ---
// Test numbered
#let eq(alignment) = {
  show math.equation: set align(alignment)
  $ a + b = c $
}

#set math.equation(numbering: "(1)")

#eq(center)
#eq(left)
#eq(right)

#set text(dir: rtl)
#eq(start)
#eq(end)

--- math-equation-number-align paged html ---
#set math.equation(numbering: "(1)")

$ a + b = c $

#show math.equation: set align(center)
$ a + b = c $
#show math.equation: set align(left)
$ a + b = c $
#show math.equation: set align(right)
$ a + b = c $

#set text(dir: rtl)
#show math.equation: set align(start)
$ a + b = c $
#show math.equation: set align(end)
$ a + b = c $

--- math-equation-number-align-start paged html ---
#set math.equation(numbering: "(1)", number-align: start)

$ a + b = c $

#show math.equation: set align(center)
$ a + b = c $
#show math.equation: set align(left)
$ a + b = c $
#show math.equation: set align(right)
$ a + b = c $

#set text(dir: rtl)
#show math.equation: set align(start)
$ a + b = c $
#show math.equation: set align(end)
$ a + b = c $

--- math-equation-number-align-end paged html ---
#set math.equation(numbering: "(1)", number-align: end)

$ a + b = c $

#show math.equation: set align(center)
$ a + b = c $
#show math.equation: set align(left)
$ a + b = c $
#show math.equation: set align(right)
$ a + b = c $

#set text(dir: rtl)
#show math.equation: set align(start)
$ a + b = c $
#show math.equation: set align(end)
$ a + b = c $

--- math-equation-number-align-left paged html ---
#set math.equation(numbering: "(1)", number-align: left)

$ a + b = c $

#show math.equation: set align(center)
$ a + b = c $
#show math.equation: set align(left)
$ a + b = c $
#show math.equation: set align(right)
$ a + b = c $

#set text(dir: rtl)
#show math.equation: set align(start)
$ a + b = c $
#show math.equation: set align(end)
$ a + b = c $

--- math-equation-number-align-right paged html ---
#set math.equation(numbering: "(1)", number-align: right)

$ a + b = c $

#show math.equation: set align(center)
$ a + b = c $
#show math.equation: set align(left)
$ a + b = c $
#show math.equation: set align(right)
$ a + b = c $

#set text(dir: rtl)
#show math.equation: set align(start)
$ a + b = c $
#show math.equation: set align(end)
$ a + b = c $

--- math-equation-number-align-center eval ---
// Error: 52-58 expected `start`, `left`, `right`, or `end`, found center
#set math.equation(numbering: "(1)", number-align: center)

--- math-equation-number-align-center-bottom eval ---
// Error: 52-67 expected `start`, `left`, `right`, or `end`, found center
#set math.equation(numbering: "(1)", number-align: center + bottom)

--- math-equation-number-align-monoline paged html ---
#set math.equation(numbering: "(1)")
$ p = sum_k k ln a $

#set math.equation(numbering: "(1)", number-align: top)
$ p = sum_k k ln a $

#set math.equation(numbering: "(1)", number-align: bottom)
$ p = sum_k k ln a $

--- math-equation-number-align-multiline paged html ---
#set math.equation(numbering: "(1)")

$ p &= ln a b \
    &= ln a + ln b $

--- math-equation-number-align-multiline-top-start paged html ---
#set math.equation(numbering: "(1)", number-align: top+start)

$ p &= ln a b \
    &= ln a + ln b $
$ q &= sum_k k ln a \
    &= sum_k ln A $

--- math-equation-number-align-multiline-bottom paged html ---
#show math.equation: set align(left)
#set math.equation(numbering: "(1)", number-align: bottom)

$ p &= ln a b \
    &= ln a + ln b $
$ q &= sum_k ln A \
    &= sum_k k ln a $

--- math-equation-number-align-multiline-expand paged html ---
// Tests that if the numbering's layout box vertically exceeds the box of
// the equation frame's boundary, the latter's frame is resized correctly
// to encompass the numbering. #box() below delineates the resized frame.
//
// A row with "-" only has a height that's smaller than the height of the
// numbering's layout box. Note we use pattern "1" here, not "(1)", since
// the parenthesis exceeds the numbering's layout box, due to the default
// settings of top-edge and bottom-edge of the TextElem that laid it out.
#let equations = [
  #box($ - - - $, fill: silver)
  #box(
  $ - - - \
    a = b $,
  fill: silver)
  #box(
  $ a = b \
    - - - $,
  fill: silver)
]

#set math.equation(numbering: "1", number-align: top)
#equations

#set math.equation(numbering: "1", number-align: horizon)
#equations

#set math.equation(numbering: "1", number-align: bottom)
#equations

--- math-equation-number-align-multiline-no-expand paged ---
// Tests that if the numbering's layout box doesn't vertically exceed the
// box of the equation frame's boundary, the latter's frame size remains.
// So, in the grid below, frames in each row should have the same height.
// The columns leave room for the numbers so that they stay beside the
// equations instead of moving onto lines of their own.
#set page(width: 200pt)
#set math.equation(numbering: "1")
#grid(
  columns: 4 * (1fr,),
  column-gutter: 3 * (2pt,),
  row-gutter: 2pt,
  align: horizon,
  [
    #set math.equation(number-align: horizon)
    #box($ - - \ a \ sum $, fill: silver)
  ],
  [
    #set math.equation(number-align: bottom)
    #box($ - - \ a \ sum $, fill: silver)
  ],
  [
    #set math.equation(number-align: horizon)
    #box($ sum \ a \ - - $, fill: silver)
  ],
  [
    #set math.equation(number-align: top)
    #box($ sum \ a \ - - $, fill: silver)
  ],

  [
    #set math.equation(number-align: horizon)
    #box($ - - $, fill: silver)
  ],
  [
    #set math.equation(number-align: top)
    #box($ - - $, fill: silver)
  ],
  [
    #set math.equation(number-align: bottom)
    #box($ - - $, fill: silver)
  ],
)

--- math-equation-number-empty paged ---
// Test numbering on empty equations.
#math.equation(numbering: "1", block: true, [])

--- math-equation-tag-affects-row-height paged ---
// Tags should not affect the row height of equations.
#set stack(dir: ltr, spacing: 0.5em)
#stack(
  box($ - - $, fill: silver),
  box($ #metadata(none) - - $, fill: silver),
)

#stack(
  box($ a \ - - $, fill: silver),
  box($ a \ #metadata(none) - - $, fill: silver),
  box($ - - \ a $, fill: silver),
  box($ #metadata(none) - - \ a $, fill: silver),
)

--- issue-4187-alignment-point-affects-row-height paged ---
// In this bug, a row of "-" only should have a very small height; but
// after adding an alignment point "&", the row gains a larger height.
// We need to test alignment point "&" does not affect a row's height.
#set stack(dir: ltr, spacing: 0.5em)
#stack(
  box($ - - $, fill: silver),
  box($ - - $, fill: silver)
)

#stack(
  box($ a \ - - $, fill: silver),
  box($ &- - \ &a $, fill: silver),
  box($ &a \ &- - $, fill: silver)
)

--- issue-numbering-hint paged html ---
// In this bug, the hint and error messages for an equation
// being reference mentioned that it was a "heading" and was
// lacking the proper path.
#show: it => context {
  set page(width: 70pt) if target() == "paged"
  it
}

$
    Delta = b^2 - 4 a c
$ <quadratic>

// Error: 14-24 cannot reference equation without numbering
// Hint: 14-24 you can enable equation numbering with `#set math.equation(numbering: "1.")`
Looks at the @quadratic formula.

--- issue-3696-equation-rtl paged html ---
#show: it => context {
  set page(width: 150pt) if target() == "paged"
  it
}
#set text(lang: "he")
תהא סדרה $a_n$: $[a_n: 1, 1/2, 1/3, dots]$

--- issue-6170-equation-stroke paged html ---
// In this bug stroke settings did not apply to math content.
// We expect all of these to have a green stroke.
#set text(stroke: green + 0.5pt)

A $B^2$ $ grave(C)' $

--- math-equation-inconsistent-spacing eval ---
// Warning: 13-17 inconsistent spacing next to opening and closing dollar signs
// Hint: 13-17 a block-level equation requires whitespace both after the opening dollar sign and before the closing dollar sign
// Hint: 13-17 an inline equation should not have whitespace on either side
// Hint: 13-17 this is being treated as an inline equation
#assert(not $x $.block)
// Warning: 13-17 inconsistent spacing next to opening and closing dollar signs
// Hint: 13-17 a block-level equation requires whitespace both after the opening dollar sign and before the closing dollar sign
// Hint: 13-17 an inline equation should not have whitespace on either side
// Hint: 13-17 this is being treated as an inline equation
#assert(not $ x$.block)
// Warning: 1:13-2:2 inconsistent spacing next to opening and closing dollar signs
// Hint: 1:13-2:2 a block-level equation requires whitespace both after the opening dollar sign and before the closing dollar sign
// Hint: 1:13-2:2 an inline equation should not have whitespace on either side
// Hint: 1:13-2:2 this is being treated as an inline equation
#assert(not $x
$.block)

--- math-equation-consistent-spacing eval ---
// No warning for consistent spacing, empty equations, or a trailing line
// break, which needs its space.
#assert(not $x$.block)
#assert($ x $.block)
#assert($
  x
$.block)
#assert(not $$.block)
#assert(not $ $.block)
#assert(not $x \ $.block)

--- math-equation-weight-auto paged ---
// Test that equations follow the surrounding weight with `auto`.
#let demo = [
  #heading(outlined: false)[Heading $a + b$]
  Text $a + b$, *strong $a + b$*
]
#demo
#set math.equation(weight: auto)
#demo

--- math-equation-weight-absolute paged ---
// Test that an absolute weight ignores the surroundings, except for strong.
#set math.equation(weight: "bold")
#heading(outlined: false)[Heading $a + b$]
Text $a + b$, *strong $a + b$*

--- issue-5385-math-equation-weight-show-set paged ---
// Test that a weight set through a show-set rule takes precedence.
#set math.equation(weight: auto)
#show math.equation: set text(weight: "regular")
#heading(outlined: false)[Heading $a + b$]
Text $a + b$

--- math-equation-text-font paged ---
// Test that text within equations can use the text font, while letters,
// numbers, and operators keep the math font.
#set page(width: auto)
#set math.equation(numbering: "(1)")
#let demo = $ "profit" = sum_i x_i + sin 2 quad "if" #[margin] > 0, #box[box] $
#demo
#set math.equation(text-font: auto)
#demo

--- math-equation-text-font-custom paged ---
// Test a custom text font, which keeps the weight of the surroundings.
#set math.equation(text-font: "DejaVu Sans")
#heading(outlined: false)[Heading $"profit" + x$]
Text $"profit" + x$, *strong $"profit" + x$*

--- math-equation-text-font-nested paged ---
// Test that nested equations resolve the text font of the outer equation.
#set math.equation(text-font: auto)
$ "outer" + #box[box $"inner" + x$] $

--- issue-8732-math-equation-text-font-fallback paged ---
// Test that math falls back to the text font before other fonts.
#set text(font: ("Libertinus Serif", "Noto Serif CJK JP"))
骨直 $骨 直 + "骨直"$
#set math.equation(text-font: auto)
骨直 $骨 直 + "骨直"$

--- math-equation-number-collision-shift paged ---
// A centered equation that would come too close to its number moves away from
// it as far as the region allows.
#set page(width: 100pt)
#set math.equation(numbering: "(1)")
#box(fill: silver, $ a + b + c = d $)

#set math.equation(number-align: start)
#box(fill: silver, $ a + b + c = d $)

--- math-equation-number-collision-detach paged ---
// If moving the equation does not make room either, the number goes onto a
// line of its own. It goes below the equation unless it is aligned to the top
// or to the start and the vertical center.
#set page(width: 100pt)
#set math.equation(numbering: "(1)")
#box(fill: silver, $ a + b + c + d = e $)

#set math.equation(number-align: start)
#box(fill: silver, $ a + b + c + d = e $)

#set math.equation(number-align: end + top)
#box(fill: silver, $ a + b + c + d = e $)

--- math-equation-number-collision-overflow paged ---
// An equation wider than the region puts its number below it instead of on
// top of it.
#set page(width: 80pt)
#set math.equation(numbering: "(1)")
$ a + b + c + d + e + f $

--- math-equation-number-collision-rows paged ---
// Only the rows beside the number count as colliding with it.
#set page(width: 100pt)
#set math.equation(numbering: "(1)", number-align: bottom)
#box(fill: silver, $ a + b + c + d = e \ = f $)

#set math.equation(number-align: top)
#box(fill: silver, $ a + b + c + d = e \ = f $)
