// Test recursive function calls.

--- recursion-named eval ---
// Test with named function.
#let fib(n) = {
  if n <= 2 {
    1
  } else {
    fib(n - 1) + fib(n - 2)
  }
}

#test(fib(10), 55)

--- recursion-unnamed-invalid eval ---
// Test with unnamed function.
// Error: 17-18 unknown variable `f`
#let f = (n) => f(n - 1)
#f(10)

--- recursion-named-returns-itself eval ---
// Test capturing with named function.
#let f = 10
#let f() = f
#test(type(f()), function)

--- recursion-unnamed-does-not-return-itself eval ---
// Test capturing with unnamed function.
#let f = 10
#let f = () => f
#test(type(f()), int)

--- recursion-shadowing eval ---
// Test redefinition.
#let f(x) = "hello"
#let f(x) = if x != none { f(none) } else { "world" }
#test(f(1), "world")

--- recursion-depth-below-max-call eval ---
#let count(n) = if n == 0 { 0 } else { count(n - 1) + 1 }
#test(79, count(79))

--- recursion-depth-max-call eval ---
// Error: 40-52 maximum function call depth exceeded
#let count(n) = if n == 0 { 0 } else { count(n - 1) + 1 }
#count(80)

--- recursion-depth-below-max-field-call eval ---
#let count(n) = if n == 0 { 0 } else { (n - 1,).map(count).at(0) + 1 }
#test(79, count(79))

--- recursion-depth-max-field-call eval ---
// Error: 40-59 maximum function call depth exceeded
#let count(n) = if n == 0 { 0 } else { (n - 1,).map(count).at(0) + 1 }
#count(80)

--- recursion-depth-below-max-math-call eval ---
#let count(n) = if n == 0 { 0 } else {
  int($std.str(count(#(n - 1)))$.body.text) + 1
}
#test(79, count(79))

--- recursion-depth-max-math-call eval ---
#let count(n) = if n == 0 { 0 } else {
  // Error: 16-31 maximum function call depth exceeded
  int($std.str(count(#(n - 1)))$.body.text) + 1
}
#count(80)

--- recursion-depth-below-max-math-call-unparsing eval ---
#let nonfunc = none
#let count(n) = if n == 0 { 0 } else {
  let prev = $nonfunc(nonfunc(nonfunc(std.str(count(#(n - 1))))))$.body
  for _ in range(3) {
    prev = prev.children.last().body.children.at(1)
  }
  int(prev.text) + 1
}
#test(79, count(79))

--- recursion-depth-max-math-call-unparsing eval ---
#let nonfunc = none
#let count(n) = if n == 0 { 0 } else {
  // Error: 47-62 maximum function call depth exceeded
  let prev = $nonfunc(nonfunc(nonfunc(std.str(count(#(n - 1))))))$.body
  for _ in range(3) {
    prev = prev.children.last().body.children.at(1)
  }
  int(prev.text) + 1
}
#count(80)

--- recursion-via-include-in-layout paged ---
// Test cyclic imports during layout.
// Error: 2-38 maximum show rule depth exceeded
// Hint: 2-38 maybe a show rule matches its own output
// Hint: 2-38 maybe there are too deeply nested elements
#layout(_ => include "recursion.typ")

--- recursion-show-math paged ---
// Test recursive show rules.
// Error: 22-25 maximum show rule depth exceeded
// Hint: 22-25 maybe a show rule matches its own output
// Hint: 22-25 maybe there are too deeply nested elements
#show math.equation: $x$
$ x $

--- recursion-show-math-realize paged ---
// Error: 22-33 maximum show rule depth exceeded
// Hint: 22-33 maybe a show rule matches its own output
// Hint: 22-33 maybe there are too deeply nested elements
#show heading: it => heading[it]
$ #heading[hi] $

--- recursion-show-math-realize-indirect paged ---
// This wasn't handled before due to the indirection of the rendered math
// element (i.e. `math.cancel`) leaving us solely in the math IR.
#show math.equation: it => {
  // Found while halfway through writing an actual show rule.
  show rect: it
  it
}
// Error: 10-20 maximum show rule depth exceeded
// Hint: 10-20 maybe a show rule matches its own output
// Hint: 10-20 maybe there are too deeply nested elements
$ cancel(std.rect()) $
