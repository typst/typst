// Test numbering modes and line settings of block-level equations.

--- math-numbering-by-line paged ---
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
$ a &= b + c \
    &= d \
    &= e $
$ f = g $

--- math-numbering-by-line-single paged ---
// A single-line equation looks the same in the `by-line` and `by-equation`
// modes.
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
$ a = b $
#set math.equation(number-align: start)
$ sum_k k^2 $

--- math-numbering-by-equation-single paged ---
// Compare with `math-numbering-by-line-single`.
#set math.equation(numbering: "(1)")
$ a = b $
#set math.equation(number-align: start)
$ sum_k k^2 $

--- math-numbering-by-line-start paged ---
// Line numbers at the start keep to the baselines of their lines.
#set math.equation(numbering: "(1)", numbering-mode: "by-line", number-align: start + top)
$ a &= b \
    &= sum_k k \
    &= c $

--- math-numbering-line-number paged ---
// Lines can opt out of numbering or show a tag instead. A line marker ends
// its line.
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
#let nonumber = math.equation.line(number: none)
#let tag(body) = math.equation.line(number: body)
$ a &= b #nonumber
    &= c \
    &= d #tag[(\*)] $
$ e = f $

--- math-numbering-by-label paged ---
// Only labelled equations and lines have numbers.
#set math.equation(numbering: "(1)", numbering-mode: "by-label")
$ a = b $
$ c = d $ <whole>
$ e &= f #<first> \
    &= g \
    &= h #<last> $
See @whole, @first, and @last.

--- math-numbering-by-label-tag paged ---
// In the `by-label` mode, a tag numbers a line without a label.
#set math.equation(numbering: "(1)", numbering-mode: "by-label")
$ a &= b \
    &= c #math.equation.line(number: [(T)]) $
$ d = e $ <after>
@after

--- math-numbering-sub paged ---
// A numbering with two levels counts the lines of an equation below a number
// for the whole equation, if more than one of its lines counts.
#set math.equation(numbering: "(1a)", numbering-mode: "by-line")
$ a &= b \
    &= c $ <group>
$ d = e $ <single>
$ f &= g #<line> \
    &= h #math.equation.line(number: none) \
    &= i $
See @group, @single, and @line.

--- math-numbering-ref-by-line paged ---
// A reference to an equation whose lines are numbered shows the number of
// its first numbered line.
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
$ a &= b #math.equation.line(number: none)
    &= c #<step> \
    &= d $ <eq>
See @eq and @step.

--- math-numbering-ref-by-equation paged ---
// In the `by-equation` mode, a reference to a line shows the number of its
// equation.
#set math.equation(numbering: "(1)")
$ a &= b #<step> \
    &= c $
See @step.

--- math-numbering-ref-unnumbered-line paged ---
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
$ a = b #math.equation.line(number: none) #<x> $
// Error: 1-3 cannot reference an equation line without a number
// Hint: 1-3 in the `by-line` numbering mode, lines are numbered unless they opt out; in the `by-label` mode, only labelled lines are numbered
@x

--- math-numbering-ref-no-numbering paged ---
#set math.equation(numbering-mode: "by-line")
$ a = b #<x> $
// Error: 1-3 cannot reference equation without numbering
// Hint: 1-3 you can enable equation numbering with `#set math.equation(numbering: "1.")`
@x

--- math-numbering-line-marker-nested paged ---
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
// Warning: 15-47 line marker has no effect here
// Hint: 15-47 line labels and `math.equation.line` only apply to the lines of the equation itself, not to lines within nested math
$ a = frac(b #math.equation.line(number: none), c) $

--- math-numbering-line-marker-inline paged ---
// Inline equations ignore line markers.
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
Inline $a #<x> b$ equation.

--- math-numbering-breakable paged ---
// Each line keeps its number when an equation breaks across pages.
#set page(height: 60pt)
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
#show math.equation: set block(breakable: true)
$ a &= b \
    &= c \
    &= d \
    &= e \
    &= f $

--- math-numbering-collision paged ---
// Line numbers keep clear of their lines like equation numbers do.
#set page(width: 100pt)
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
#box(fill: silver, $ a &= b \ &= c + d + e $)
#box(fill: silver, $ a &= b + c + d + e + f \ &= g $)

--- math-numbering-outline paged ---
#set math.equation(numbering: "(1)", numbering-mode: "by-label")
#outline(target: math.equation)
$ a = b $
$ c = d $ <labelled>
$ e &= f #<line> \ &= g $

--- math-numbering-html html ---
// Line numbering does not break HTML export.
#set math.equation(numbering: "(1)", numbering-mode: "by-line")
$ a &= b #math.equation.line(number: none)
    &= c #<x> $
