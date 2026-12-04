// Test math groups.

--- math-group paged html ---
$ f(x) = lr(\{ group(
    x &"if" x >= 0,
    -x &"otherwise",
  )) $

--- math-group-linebreak paged html ---
$ sum_(group(0 <= i <= m \ 0 < j < n)) P(i, j) $

--- math-group-align paged html ---
$ x = group(a \ b \ c, align: #top)
  = group(a \ b \ c)
  = group(a \ b \ c, align: #bottom) $

--- math-group-alignment-local paged html ---
// Alignment points in a group don't affect the outer lines.
$ a &= group(x &= 1, y + z &= 2) \
  b + c &= 3 $

--- math-group-single paged html ---
// A group with a single line is like the content itself.
$ group(a + b) = a + b $

--- math-group-inline paged html ---
#set par(leading: 1.2em)
Text $x = group(a \ b, align: #top) + y$ text.

--- math-group-empty eval ---
// Error: 2-14 missing argument: body
#math.group()

