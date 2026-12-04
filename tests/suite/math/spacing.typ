// Test spacing in math formulas.

--- math-spacing-basic paged html ---
// Test spacing cases.
$ä, +, c, (, )$ \
$=), (+), {times}$ \
$⟧<⟦, abs(-), [=$ \
$a=b, a==b$ \
$-a, +a$ \
$a not b$ \
$a+b, a*b$ \
$sum x, sum(x)$ \
$sum product x$ \
$f(x), zeta(x), "frac"(x)$ \
$a+dots.c+b$
$f(x) sin(y)$

--- math-spacing-kept-spaces paged html ---
// Test ignored vs non-ignored spaces.
$f (x), f(x)$ \
$[a|b], [a | b]$ \
$a"is"b, a "is" b$ \
$A"B"C, A "B" C$

--- math-spacing-predefined paged html ---
// Test predefined spacings.
$a thin b, a med b, a thick b, a quad b$ \
$a = thin b$ \
$a - b equiv c quad (mod 2)$

--- math-spacing-set-comprehension paged html ---
// Test spacing for set comprehension.
#show: it => context {
  set page(width: auto) if target() == "paged"
  it
}
$ { x in RR | x "is natural" and x < 10 } $

--- math-spacing-decorated paged ---
// Test spacing for operators with decorations and modifiers on them
#set page(width: auto)
$a equiv b + c - d => e log 5 op("ln") 6$ \
$a cancel(equiv) b overline(+) c arrow(-) d hat(=>) e cancel(log) 5 dot(op("ln")) 6$ \
$a overbrace(equiv) b underline(+) c grave(-) d underbracket(=>) e circle(log) 5 caron(op("ln")) 6$ \
\
$a attach(equiv, tl: a, tr: b) b attach(limits(+), t: a, b: b) c tilde(-) d breve(=>) e attach(limits(log), t: a, b: b) 5 attach(op("ln"), tr: a, bl: b) 6$

--- math-spacing-weak paged html ---
// Test weak spacing
$integral f(x) dif x$,
// Not weak
$integral f(x) thin dif x$,
// Both are weak, collide
$integral f(x) #h(0.166em, weak: true)dif x$

--- math-spacing-weak-script paged html ---
// Test weak spacing in script size
$a #h(0.9em, weak: true) sscript(#h(1em, weak: true)) b$ \
$a #h(0.9em) b$

--- math-spacing-script paged html ---
// Test spacing in script size
$x^(a #h(1em) b) + x^x^(a #h(1em) b) + sscript(a #h(1em) b)$

--- math-spacing-ignorant paged ---
// Test spacing with ignorant elements
$#metadata(none) "text"$ \
$#place(dx: 5em)[Placed] "text"$ \
// Operator spacing
$#counter("test").update(3) + b$ \
$#place(dx: 5em)[a] + b$
// Validate that ignorant elements are layouted
#context test(counter("test").get(), (3,))

--- issue-1052-math-number-spacing paged html ---
// Test spacing after numbers in math.
$
10degree \
10 degree \
10.1degree \
10.1 degree
$

--- math-spacing-negative paged html ---
// Test predefined negative spacings.
$a thin negthin b, a med negmed b, a thick negthick b$ \
$a negthin b, a negmed b, a negthick b$ \
$integral integral f, integral negthin integral f$

--- math-spacing-relative paged html ---
// Relative spacing is relative to the container width.
#box(width: 100pt, stroke: 0.5pt, $a #h(50%) b$) \
#box(width: 100pt, stroke: 0.5pt, $a #h(50% + 1em) b$) \
#box(width: 100pt, stroke: 0.5pt, $a #h(100%) b$)

--- math-spacing-fractional paged ---
// Fractional spacing fills the line in inline math.
Text $a #h(1fr) b$ text. \
Text $a #h(1fr) b #h(2fr) c$ text. \
Text $frac(a #h(1fr) b, c)$ text.
$ a #h(1fr) b $

--- math-spacing-fractional-weak paged ---
// Weak spacings collapse to the largest one.
Text $a #h(1cm, weak: true) #h(1fr, weak: true) b$ text. \
Text $a #h(2fr, weak: true) #h(1cm, weak: true) b$ text.
