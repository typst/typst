--- math-size paged html ---
// Test forcing math size
$a/b, display(a/b), display(a)/display(b), inline(a/b), script(a/b), sscript(a/b) \
 mono(script(a/b)), script(mono(a/b))\
 script(a^b, cramped: #true), script(a^b, cramped: #false)$

--- issue-3658-math-size paged ---
$ #rect[$1/2$] $
$#rect[$1/2$]$

--- math-choose paged html ---
// Test choosing content by math size.
#let ch = math.choose([D], inline: [T], script: [S], sscript: [SS])
$ ch, ch^ch^ch, inline(ch), frac(ch, ch) $
Inline $ch, ch^ch^ch$

--- math-choose-fallback paged html ---
// Smaller sizes fall back to the next larger variant.
#let ch = math.choose([D], script: [S])
$ ch, inline(ch), ch^ch^ch $
#let op = math.choose($limits(union.big)$, inline: $union$)
$ op_(i in I) A_i $
Inline $op_(i in I) A_i$

--- math-choose-set paged html ---
// The variants can be set.
#set math.choose(inline: [T])
$ #math.choose[D] $ Inline $#math.choose[D]$
