// Test that setting font features in math.equation has an effect.

--- math-font-fallback paged html ---
#set text(fallback: true)
// Test font fallback.
$ よ and 🏳️‍🌈 $

--- math-text-color paged html ---
// Test text properties.
$text(#red, "time"^2) + sqrt("place")$

--- math-text-single-grapheme-cluster paged html ---
// Test that single graph clusters are considered a single character in math.
$ 𝒟 𝒟︀ 𝒟︁ $
#show math.equation: set text(font: "Noto Sans Math")
$ 𝒟 𝒟︀ 𝒟︁ $

--- math-text-grapheme-cluster-fallback paged ---
#set text(fallback: true)
// Test fallback with grapheme clusters.
#let bird = symbol("🐦‍⬛")
#bird or 🐦‍⬛
$bird "or" 🐦‍⬛$

#set text(font: "Noto Color Emoji")
#show math.equation: set text(font: "Noto Color Emoji")
#bird or 🐦‍⬛
// Warning: 1-16 the current math font is Noto Color Emoji, but it is not designed for math
// Hint: 1-16 to avoid poor rendering, use an OpenType math font instead
// Hint: 1-16 to use it only for specific characters, specify the covers
$bird "or" 🐦‍⬛$

--- math-text-styled-num paged html ---
// Test that styled numbers are treated the same as unstyled ones.
$ a"123.4"b quad a "123.4" b $
#show text: math.bold
$ a"123.4"b quad a "123.4" b $

--- math-font-features paged html ---
$ nothing $
$ "hi ∅ hey" $
$ sum_(i in NN) 1 + i $
#show math.equation: set text(features: ("cv02",), fallback: false)
$ nothing $
$ "hi ∅ hey" $
$ sum_(i in NN) 1 + i $

--- math-font-features-switch paged html ---
#let scr(it) = text(stylistic-set: 1, $cal(it)$)
$cal(P)_i != scr(P)_i$, $cal(bold(I))_l != bold(scr(I))_l$
$ product.co_(B in scr(B))^(B in scr(bold(B))) cal(B)(X) $

--- math-font-covers paged html ---
#show math.equation: set text(
  font: (
    // Ignore that this regex actually misses some of the script glyphs...
    (name: "XITS Math", covers: regex("[\u{1D49C}-\u{1D503}]")),
    "New Computer Modern Math"
  ),
  stylistic-set: 1,
)
$ cal(P)_i (X) * cal(C)_1 $

--- math-font-warning paged ---
#set text(fallback: true)
#show math.equation: set text(font: "Libertinus Serif")
// Warning: 1-14 the current math font is Libertinus Serif, but it is not designed for math
// Hint: 1-14 to avoid poor rendering, use an OpenType math font instead
// Hint: 1-14 to use it only for specific characters, specify the covers
$ x + y = z $

--- math-font-error paged ---
// Warning: 37-51 unknown font family: cambria math
#show math.equation: set text(font: "Cambria Math", fallback: false)
// Error: 1-39 no font could be found
$ brace.stroked.l -1 brace.stroked.r $

--- math-font-fallback-class paged html ---
// Test that math class is preserved even when the result is a tofu.
#show math.equation: set text(font: "Garamond-Math", fallback: false)
$ brace.stroked.l -1 brace.stroked.r $
$ lr(brace.stroked.l -1 brace.stroked.r) $

--- math-optical-size-nested-scripts paged html ---
// Test transition from script to scriptscript.
#[
#set text(size:20pt)
$  e^(e^(e^(e))) $
]
A large number: $e^(e^(e^(e)))$.

--- math-optical-size-primes paged html ---
//  Test prime/double prime via scriptsize
#let prime = [ \u{2032} ]
#let dprime = [ \u{2033} ]
#let tprime = [ \u{2034} ]
$ y^dprime-2y^prime + y = 0 $
$y^dprime-2y^prime + y = 0$
$ y^tprime_3 + g^(prime 2) $

--- math-optical-size-prime-large-operator paged html ---
// Test prime superscript on large symbol
$ scripts(sum_(k in NN))^prime 1/k^2 $
$sum_(k in NN)^prime 1/k^2$

--- math-optical-size-frac-script-script paged html ---
// Test script-script in a fraction.
$ 1/(x^A) $
#[#set text(size:18pt); $1/(x^A)$] vs. #[#set text(size:14pt); $x^A$]

--- math-par paged ---
// Ensure that math does not produce paragraphs.
#show par: highlight
$ a + "bc" + #[c] + #box[d] + #block[e] $

--- issue-6090-math-overhang paged html ---
$ f(t) = cases(
    1 quad & "if" 0 < t < 1\,,
    0 quad & "otherwise"
) $
$ f(t) = cases(
    1 quad & "if" 0 < t < 1\,,
    0 quad & "otherwise.",
) $
$ f(t) = cases(
    1 quad & "if" 0 < t < 1\,,
    0 quad & "otherwise,",
) $
$ f(t) = cases(
    1 quad & "if" 0 < t < 1\,,
    0 quad & "otherwise!",
) $

--- issue-8261-string-as-empty paged html ---
// Testing that empty strings produce no element in MathML
$ "" " " $

--- issue-8261-string-as-ellipsis paged html ---
// Testing that ellipses produce `<mtext>` in MathML, not `<mn>`
$ "..." $

--- issue-8261-string-as-non-numeric paged html ---
// Testing that various "bogus" strings produce `<mtext>` in MathML, not `<mn>`
$ "1..1" ".1.1" "1.1." "1..1..1" "1.1.1" ".." $
