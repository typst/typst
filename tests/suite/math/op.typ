// Test text operators.

--- math-op-predefined paged html ---
// Test predefined.
$ max_(1<=n<=m) n $

--- math-op-call paged html ---
// With or without parens.
$  &sin x + log_2 x \
 = &sin(x) + log_2(x) $

--- math-op-scripts-vs-limits paged html ---
// Test scripts vs limits.
#show: it => context {
  set page(width: auto) if target() == "paged"
  it
}
#set text(font: "New Computer Modern")
Discuss $lim_(n->oo) 1/n$ now.
$ lim_(n->infinity) 1/n = 0 $

--- math-op-custom paged html ---
// Test custom operator.
$ op("myop", limits: #false)_(x:=1) x \
  op("myop", limits: #true)_(x:=1) x $

--- math-op-symbol-baseline paged html ---
// Test baseline of a symbol wrapped in an op.
#let expect = $op(EE)$
$expect A$

--- math-op-large-stretch paged html ---
// Test that math.op's large class setting doesn't modify symbols.
$\/ class("large", \/) op(\/) integral op(integral)$
$ \/ class("large", \/) op(\/) integral op(integral) $

--- math-op-styled paged html ---
// Test styled operator.
$ bold(op("bold", limits: #true))_x y $

--- math-non-math-content paged ---
// With non-text content
$ op(#underline[ul]) a $

--- math-op-font paged html ---
// Test with different font.
#let colim = math.op(
  text(font: "IBM Plex Sans", weight: "regular", size: 0.8em)[colim],
  limits: true,
)
$ colim_(x -> 0) inline(colim_(x -> 0)) $

--- math-op-set-font paged html ---
// Test setting font.
#show math.equation: set text(weight: "regular")
#let lig = math.op("fi")
#let test = $sech(x) mod_(x -> oo) lig_1(X)$
#test
#show math.op: set text(font: "New Computer Modern")
#test

--- math-op-stretch-relative paged html ---
// Test that math.op's large class setting doesn't affect relative stretch
// resolution.
$ op(stretch(|, size: #300%)) stretch(|, size: #300%) $

--- math-op-predefined-new paged html ---
// Test the predefined operators `argmin`, `argmax`, `sgn`, and `span`.
$ argmin_(x in RR) f(x) \
  argmax_x g(x) \
  sgn(x) quad span(v_1, v_2) $
