// Test that setting font features in math.equation has an effect.

--- math-font-fallback paged html ---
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
// Test fallback with grapheme clusters.
#let bird = symbol("🐦‍⬛")
#bird or 🐦‍⬛
$bird "or" 🐦‍⬛$

#set text(font: "Noto Color Emoji")
#show math.equation: set text(font: "Noto Color Emoji")
#bird or 🐦‍⬛
// Warning: 1-16 font family is not designed for math: Noto Color Emoji
// Hint: 1-16 the math layout constants are taken from the first font in the list without `covers`
// Hint: 1-16 rendering may be poor, add a math font such as New Computer Modern Math to the font list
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
#show math.equation: set text(font: "Libertinus Serif")
// Warning: 1-14 font family is not designed for math: Libertinus Serif
// Hint: 1-14 the math layout constants are taken from the first font in the list without `covers`
// Hint: 1-14 rendering may be poor, add a math font such as New Computer Modern Math to the font list
$ x + y = z $

--- math-font-error paged ---
// Warning: 37-51 unknown font family: cambria math
#show math.equation: set text(font: "Cambria Math", fallback: false)
// Error: 1-39 no font could be found
$ brace.stroked.l -1 brace.stroked.r $

--- math-font-fallback-class paged ---
// Test that math class is preserved even when the result is a tofu.
#show math.equation: set text(font: "Garamond-Math", fallback: false)
// Warning: 3-18 no font could render "⦃" (U+2983)
// Hint: 3-18 font fallback is disabled, enabling it might help
// Warning: 22-37 no font could render "⦄" (U+2984)
// Hint: 22-37 font fallback is disabled, enabling it might help
$ brace.stroked.l -1 brace.stroked.r $
// Warning: 6-21 no font could render "⦃" (U+2983)
// Hint: 6-21 font fallback is disabled, enabling it might help
// Warning: 25-40 no font could render "⦄" (U+2984)
// Hint: 25-40 font fallback is disabled, enabling it might help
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

--- math-font-tofu-warning paged ---
// Test that characters no font can render are reported in math.
// Warning: 3-4 no font could render "ዲ" (U+12F2)
// Hint: 3-4 add a font that covers these characters to the font list
// Warning: 7-8 no font could render "ዲ" (U+12F2)
// Hint: 7-8 add a font that covers these characters to the font list
// Warning: 9-10 no font could render "ሞ" (U+121E)
// Hint: 9-10 add a font that covers these characters to the font list
// Warning: 11-12 no font could render "ዲ" (U+12F2)
// Hint: 11-12 add a font that covers these characters to the font list
// Warning: 15-18 no font could render "ሞ" (U+121E)
// Hint: 15-18 add a font that covers these characters to the font list
$ ዲ + ዲ ሞ_ዲ + "ሞ" + 1 $

--- issue-6737-math-font-constants paged ---
// Test that a math font provides the math constants if the first font without
// `covers` is not designed for math.
#show math.equation: set text(font: (
  (name: "New Computer Modern Math", covers: regex("[^文]")),
  "Noto Serif CJK SC",
))
$ f := cases(x, y) quad x^2_i/2 = 文 $
#show math.equation: set text(
  font: ("Libertinus Serif", "New Computer Modern Math"),
)
$ f := cases(x, y) quad x^2_i/2 $
