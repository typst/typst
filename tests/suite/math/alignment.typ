// Test implicit alignment math.

--- math-align-weird paged html ---
// Test alignment step functions.
#show: it => context {
  set page(width: 225pt) if target() == "paged"
  it
}
$
a &= c \
  &= c + 1 & "By definition" \
  &= d + 100 + 1000 \
  &= x && "Even longer" \
$

--- math-align-post-fix paged html ---
// Test post-fix alignment.
$
& "right" \
"a very long line" \
"left" \
$

--- math-align-implicit paged html ---
// Test no alignment.
$
"right" \
"a very long line" \
"left" \
$

--- math-align-toggle paged html ---
// Test #460 equations.
$
a &=b & quad c&=d \
e &=f & g&=h
$

--- issue-3973-math-equation-align paged html ---
// In this bug, the alignment set with "show math.equation: set align(...)"
// overrides the left-right alternating behavior of alignment points.
#let equations = [
$ a + b &= c \
      e &= f + g + h $
$         a &= b + c \
  e + f + g &= h $
]
#equations

#show math.equation: set align(start)
#equations

#show math.equation: set align(end)
#equations

--- math-align-column-gap paged html ---
// The column gap separates pairs of aligned columns.
#show: it => context {
  set page(width: auto) if target() == "paged"
  it
}
$ a &= b + c & d &= e \
  x + y &= z & w &= 1 $
#set math.equation(column-gap: 2em)
$ a &= b + c & d &= e & f &= g \
  x + y &= z & w &= 1 & v &= 2 $

--- math-align-column-gap-group paged html ---
// The column gap also applies to groups.
#set math.equation(column-gap: 1em)
$ f = group(a &= 1 & b &= 2, c &= 3 & d &= 4) $
