// Test math stretch.

--- math-stretch-basic paged html ---
// Test basic stretch.
$ P -> Q stretch(->, size: #200%) R \
  R stretch(->) S stretch(->, size: #50%)^"epimorphism" T $

--- math-stretch-complex paged html ---
// Test complex stretch.
$ H stretch(=)^"define" U + p V \
  x stretch(harpoons.ltrb, size: #3em) y
    stretch(\[, size: #150%) z \
  f : X stretch(arrow.hook, size: #150%)_"injective" Y \
  V stretch(->, size: #(100% + 1.5em))^("surjection") ZZ $

--- math-stretch-horizontal-attach paged html ---
// Test horizontal stretch interactions with attachments.
#show: it => context {
  set page(width: auto) if target() == "paged"
  it
}

$stretch(stretch(=, size: #4em))_A$
$stretch(arrow.hook, size: #5em)^"injective map"$
$stretch(arrow.hook, size: #200%)^"injective map"$

$ P = Q
    stretch(=)^(k = 0)_(forall i) R
    stretch(=, size: #150%)^(k = 0)_(forall i) S
    stretch(=, size: #2mm)^(k = 0)_(forall i) T \
  U stretch(equiv)^(forall i)_"Chern-Weil" V
    stretch(equiv, size: #(120% + 2mm))^(forall i)_"Chern-Weil" W $

--- math-stretch-horizontal-attach-constants paged html ---
#show math.equation: set text(font: "Asana Math")
$ a stretch(->)^a b ->^a c $
$ a stretch(->)_p b ->_p c $

--- math-stretch-vertical-attach paged html ---
// Test vertical stretch interactions with attachments.
$arrow.t$
$stretch(arrow.t)^"map"$
$stretch(arrow.t, size: #2em)^"map"$
$stretch(arrow.t, size: #200%)^"map"$

--- math-stretch-vertical-large-class paged html ---
// Test vertical stretch of large math class characters that are stretched in
// display size automatically.
$integral
 stretch(integral, size: #3em)
 stretch(integral, size: #0em)
 stretch(integral, size: #50%)
 stretch(integral, size: #200%)$
$ integral
  stretch(integral, size: #3em)
  stretch(integral, size: #0em)
  stretch(integral, size: #50%)
  stretch(integral, size: #200%) $

--- math-stretch-nested-vertical-attach paged html ---
// Test nested vertical stretch interactions with attachments.
$ stretch(stretch(\[, size: #4em))
  stretch(stretch(\[, size: #4em), size: #0em)
  stretch(stretch(\[, size: #200%))
  stretch(stretch(\[, size: #200%), size: #50%)
  =
  stretch(stretch(\[, size: #4em))_A
  stretch(stretch(\[, size: #4em), size: #0em)_A
  stretch(stretch(\[, size: #200%))_A
  stretch(stretch(\[, size: #200%), size: #50%)_A $

--- math-stretch-nested-horizontal-attach paged html ---
// Test nested horizontal stretch interactions with attachments.
$ stretch(stretch(->, size: #4em)) >> stretch(stretch(->, size: #4em))_A \
  stretch(stretch(->, size: #4em), size: #0em) = stretch(stretch(->, size: #4em), size: #0em)_A \
  stretch(stretch(->, size: #500%)) >>> stretch(stretch(->, size: #500%))_A \
  stretch(stretch(->, size: #500%), size: #50%) > stretch(stretch(->, size: #500%), size: #50%)_A \
  stretch(stretch(->, size: #4em), size: #50%) > stretch(stretch(->, size: #4em), size: #50%)_"blah" $

--- math-stretch-lr-nested-vertical paged html ---
// Test stretch and lr nested vertical interactions.
$ stretch(lr(arrow.t, size: #3em))
  stretch(lr(arrow.t, size: #3em), size: #0em)
  stretch(lr(arrow.t, size: #3em), size: #50%)
  stretch(lr(arrow.t, size: #3em), size: #200%),
  lr(stretch(arrow.t, size: #3em))
  lr(stretch(arrow.t, size: #3em), size: #0em)
  lr(stretch(arrow.t, size: #3em), size: #50%)
  lr(stretch(arrow.t, size: #3em), size: #200%),
  stretch(lr(arrow.t), size: #3em)
  stretch(lr(arrow.t, size: #0em), size: #3em)
  stretch(lr(arrow.t, size: #50%), size: #3em)
  stretch(lr(arrow.t, size: #200%), size: #3em),
  lr(stretch(arrow.t), size: #3em)
  lr(stretch(arrow.t, size: #0em), size: #3em)
  lr(stretch(arrow.t, size: #50%), size: #3em)
  lr(stretch(arrow.t, size: #200%), size: #3em) $

--- math-stretch-lr-nested-vertical-attach paged html ---
// Test stretch and lr nested vertical interactions with attachments.
$ stretch(lr(arrow.t, size: #3em))^A
  stretch(lr(arrow.t, size: #3em), size: #0em)^A
  stretch(lr(arrow.t, size: #3em), size: #50%)^A
  stretch(lr(arrow.t, size: #3em), size: #200%)^A,
  lr(stretch(arrow.t, size: #3em))^A
  lr(stretch(arrow.t, size: #3em), size: #0em)^A
  lr(stretch(arrow.t, size: #3em), size: #50%)^A
  lr(stretch(arrow.t, size: #3em), size: #200%)^A,
  stretch(lr(arrow.t), size: #3em)^A
  stretch(lr(arrow.t, size: #0em), size: #3em)^A
  stretch(lr(arrow.t, size: #50%), size: #3em)^A
  stretch(lr(arrow.t, size: #200%), size: #3em)^A,
  lr(stretch(arrow.t), size: #3em)^A
  lr(stretch(arrow.t, size: #0em), size: #3em)^A
  lr(stretch(arrow.t, size: #50%), size: #3em)^A
  lr(stretch(arrow.t, size: #200%), size: #3em)^A $

--- math-stretch-lr-nested-horizontal paged html ---
// Test stretch and lr nested horizontal interactions.
$ stretch(lr(=, size: #2em))
  stretch(lr(=, size: #2em), size: #0em)
  stretch(lr(=, size: #2em), size: #50%)
  stretch(lr(=, size: #2em), size: #200%) \
  lr(stretch(=, size: #2em))
  lr(stretch(=, size: #2em), size: #0em)
  lr(stretch(=, size: #2em), size: #50%)
  lr(stretch(=, size: #2em), size: #200%) \
  stretch(lr(=), size: #2em)
  stretch(lr(=, size: #0em), size: #2em)
  stretch(lr(=, size: #50%), size: #2em)
  stretch(lr(=, size: #200%), size: #2em) \
  lr(stretch(=), size: #2em)
  lr(stretch(=, size: #0em), size: #2em)
  lr(stretch(=, size: #50%), size: #2em)
  lr(stretch(=, size: #200%), size: #2em) $

--- math-stretch-lr-nested-horizontal-attach paged html ---
// Test stretch and lr nested horizontal interactions with attachments.
$ stretch(lr(=, size: #2em))_A
  stretch(lr(=, size: #2em), size: #0em)_A
  stretch(lr(=, size: #2em), size: #50%)_A
  stretch(lr(=, size: #2em), size: #200%)_A \
  lr(stretch(=, size: #2em))_A
  lr(stretch(=, size: #2em), size: #0em)_A
  lr(stretch(=, size: #2em), size: #50%)_A
  lr(stretch(=, size: #2em), size: #200%)_A \
  stretch(lr(=), size: #2em)_A
  stretch(lr(=, size: #0em), size: #2em)_A
  stretch(lr(=, size: #50%), size: #2em)_A
  stretch(lr(=, size: #200%), size: #2em)_A \
  lr(stretch(=), size: #2em)_A
  lr(stretch(=, size: #0em), size: #2em)_A
  lr(stretch(=, size: #50%), size: #2em)_A
  lr(stretch(=, size: #200%), size: #2em)_A $

--- math-stretch-vertical-scripts paged html ---
// Test vertical stretch interactions with script attachments.
#let big = $stretch(|, size: #4em)$
$ big_0^1 stretch(|, size: #1.5em)_0^1
  stretch(big, size: #1em)_0^1 |_0^1 $

--- math-stretch-horizontal paged html ---
// Test stretching along horizontal axis.
#let ext(sym) = math.stretch(sym, size: 2em)
$ ext(arrow.r) quad ext(arrow.l.double.bar) \
  ext(harpoon.rb) quad ext(harpoons.ltrb) \
  ext(paren.t) quad ext(shell.b) \
  ext(eq) quad ext(equiv) $

--- math-stretch-vertical paged html ---
// Test stretching along vertical axis.
#let ext(sym) = math.stretch(sym, size: 2em)
$ ext(bar.v) quad ext(bar.v.double) quad
  ext(chevron.l) quad ext(chevron.r) quad
  ext(paren.l) quad ext(paren.r) \
  ext(bracket.l.stroked) quad ext(bracket.r.stroked) quad
  ext(brace.l) quad ext(brace.r) quad
  ext(bracket.l) quad ext(bracket.r) $

--- math-stretch-shorthand paged html ---
// Test stretch when base is given with shorthand.
$stretch(||, size: #2em)$
$stretch(\(, size: #2em)$
$stretch(⟧, size: #2em)$
$stretch(|, size: #2em)$
$stretch(->, size: #2em)$
$stretch(↣, size: #2em)$

--- math-stretch-nested paged html ---
// Test nested stretch calls.
$ stretch(=, size: #2em) \
  stretch(stretch(=, size: #4em), size: #50%) $

#let base = math.stretch($=$, size: 4em)
$ stretch(base, size: #50%) $

#let base = $stretch(=, size: #4em) $
$ stretch(base, size: #50%) $

--- math-stretch-attach-nested-equation paged html ---
// Test stretching with attachments when nested in an equation.
#let body = $stretch(=)$
$ body^"text" $

#{
  let body = $stretch(=)$
  for i in range(24) {
    body = $body$
  }
  $body^"long text"$
}

--- math-stretch-min-overlap-exceeds-max paged ---
// Test that glyph assembly doesn't end up with negative lengths if the max
// overlap calculated is less than the minConnectorOverlap.
#show math.equation: set text(font: "STIX Two Math")
// Warning: glyph has assembly parts with overlap less than minConnectorOverlap
// Hint: its rendering may appear broken - this is probably a font bug
// Hint: please file an issue at https://github.com/typst/typst/issues
$ stretch(->)^"Gauss-Jordan Elimination" $

--- math-stretch-size-min-overlap-exceeds-max paged ---
// Test that glyph assembly is drawn to its actual size if the max overlap
// calculated is less than the minConnectorOverlap.
#show math.equation: set text(font: "Libertinus Math")
// Warning: 3-30 glyph has assembly parts with overlap less than minConnectorOverlap
// Hint: 3-30 its rendering may appear broken - this is probably a font bug
// Hint: 3-30 please file an issue at https://github.com/typst/typst/issues
$ sqrt(mat(1; 2; 3; 4; 5; 6)) $

--- math-stretch-assembly-no-growth paged ---
// Test that an assembly which doesn't grow when repeating its extenders isn't
// used if the largest variant is larger.
#show math.equation: set text(font: "New Computer Modern Math", weight: "bold")
// Warning: 11-12 glyph has assembly parts with overlap less than minConnectorOverlap
// Hint: 11-12 its rendering may appear broken - this is probably a font bug
// Hint: 11-12 please file an issue at https://github.com/typst/typst/issues
$ stretch(⇑, size: #400%) $

--- math-stretch-assembly-no-extenders paged ---
// Test that an assembly without extenders is still used if it is larger than
// the largest variant.
#show math.equation: set text(font: "Garamond-Math")
$ stretch(=, size: #300%) $

--- math-stretch-explicit-mixed paged html ---
$ stretch(size: #200%, \/) quad
  \/ quad
  class("large", \/) quad
  class("large", stretch(size: #200%, \/)) quad
  stretch(size: #200%, class("large", \/)) $

--- math-stretch-fallback paged ---
// Test that stretching works in fonts with ssty variants.
#show math.equation: set text(font: "STIX Two Math")
$ lr(a / b|)_sqrt(c / d) $
$ integral_(-oo)^oo e^(-(m omega)/(2 planck) (x^2 + (2 i p)/(m omega) x)) dif x $

--- math-stretch-fallback-explicit paged ---
// Test stretching fallback when features are applied.
#show math.equation: set text(font: "STIX Two Math")
$ sscript(sqrt(a / b) quad (c / d)) $

--- math-no-stretch-fallback paged ---
// Test that stretching fallback doesn't happen if the original size suffices.
#show math.equation: set text(font: "STIX Two Math")
$ script(sqrt(x) (a)) $
