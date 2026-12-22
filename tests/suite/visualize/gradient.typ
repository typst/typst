--- gradient-linear-angled paged ---
// Test gradients with direction.
#set page(width: 90pt)
#grid(
  gutter: 3pt,
  columns: 4,
  ..range(0, 360, step: 15).map(i => box(
    height: 15pt,
    width: 15pt,
    fill: gradient.linear(angle: i * 1deg, (red, 0%), (blue, 100%)),
  ))
)

--- gradient-linear-spaces paged ---
// CMYK is excluded here and tested separately below because it's currently not
// 100% reproducible for SVG with the colors used in this test. (The color value
// is off by one on macOS. This might be due to different SIMD instruction sets
// being used by CMYK conversion in moxcms. We should investigate whether we can
// somehow fix this in the future.)
#set page(height: auto, margin: 0pt)
#set block(spacing: 0pt)
#let spaces = (
  ("HSV", color.hsv),
  ("HSL", color.hsl),
  ("Oklch", color.oklch),
  ("Oklab", color.oklab),
  ("sRGB", color.rgb),
  ("linear-RGB", color.linear-rgb),
  ("Luma", color.luma),
)
#for (name, space) in spaces {
  block(
    width: 100%,
    inset: 4pt,
    fill: gradient.linear(yellow, blue, space: space),
    name,
  )
}

--- gradient-linear-cmyk paged ---
// Test that CMYK works on gradients
#set page(margin: 0pt, width: 100pt, height: auto)

#let violet = cmyk(75%, 80%, 0%, 0%)
#let blue = cmyk(75%, 30%, 0%, 0%)

#rect(
  width: 100%,
  height: 10pt,
  fill: gradient.linear(violet, blue)
)

#rect(
  width: 100%,
  height: 10pt,
  fill: gradient.linear(rgb(violet), rgb(blue))
)

// In PDF format, this gradient can look different from the others.
// This is because PDF readers do weird things with CMYK.
#rect(
  width: 100%,
  height: 10pt,
  fill: gradient.linear(violet, blue, space: cmyk)
)

--- gradient-linear-relative-parent paged ---
// The image should look as if there is a single gradient that is being used for
// both the page and the rectangles.
#let grad = gradient.linear(red, blue, green, purple, relative: "parent")
#let my-rect = rect(width: 50%, height: 50%, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 2.5pt,
  fill: grad,
  background: place(top + left, my-rect),
)
#place(top + right, my-rect)
#place(bottom + center, rotate(45deg, my-rect))

--- gradient-linear-relative-self paged ---
// The image should look as if there are multiple gradients, one for each
// rectangle.
#let grad = gradient.linear(red, blue, green, purple, relative: "self")
#let my-rect = rect(width: 50%, height: 50%, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 2.5pt,
  fill: grad,
  background: place(top + left, my-rect),
)
#place(top + right, my-rect)
#place(bottom + center, rotate(45deg, my-rect))

--- gradient-linear-relative-parent-block paged ---
// The image should look as if there are two nested gradients, one for the page
// and one for a nested block. The rotated rectangles are not visible because
// they are relative to the block.
#let grad = gradient.linear(red, blue, green, purple, relative: "parent")
#let my-rect = rect(width: 50%, height: 50%, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 5pt,
  fill: grad,
  background: place(top + left, my-rect),
)
#block(
  width: 40pt,
  height: 40pt,
  inset: 2.5pt,
  fill: grad,
)[
  #place(top + right, my-rect)
  #place(bottom + center, rotate(45deg, my-rect))
]

--- gradient-linear-relative-parent-nested-block paged ---
// The image should look as if there are three nested gradients, one for the page
// and two for nested blocks. The innermost gradient is top-left aligned with the middle gradient.
// The rotated rectangles are not visible because they are relative to the block.

#let grad = gradient.linear(red, blue, green, purple, relative: "parent")
#let my-rect = rect(width: 50%, height: 50%, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 5pt,
  fill: grad,
  background: place(top + left, my-rect),
)
#block(
  width: 40pt,
  height: 40pt,
  inset: 0pt,
  fill: grad,
)[
  #block(
    width: 20pt,
    height: 20pt,
    fill: grad,
  )[
    #place(top + right, my-rect)
    #place(bottom + center, dy: -2.5pt, rotate(45deg, my-rect))
  ]
]


--- gradient-linear-repeat-and-mirror-1 paged ---
// Test repeated gradients.
#rect(
  height: 40pt,
  width: 100%,
  fill: gradient.linear(..color.map.inferno).repeat(2, mirror: true)
)

--- gradient-linear-repeat-and-mirror-2 paged ---
#rect(
  height: 40pt,
  width: 100%,
  fill: gradient.linear(..color.map.rainbow).repeat(2, mirror: true),
)

--- gradient-linear-repeat-and-mirror-3 paged ---
#rect(
  height: 40pt,
  width: 100%,
  fill: gradient.linear(..color.map.rainbow).repeat(5, mirror: true)
)

--- gradient-linear-sharp-and-repeat paged ---
#rect(
  height: 40pt,
  width: 100%,
  fill: gradient.linear(..color.map.rainbow).sharp(10).repeat(5, mirror: false)
)

--- gradient-linear-sharp-repeat-and-mirror paged ---
#rect(
  height: 40pt,
  width: 100%,
  fill: gradient.linear(..color.map.rainbow).sharp(10).repeat(5, mirror: true)
)

--- gradient-linear-sharp paged ---
#square(
  size: 100pt,
  fill: gradient.linear(..color.map.rainbow, space: color.hsl).sharp(10),
)
#square(
  size: 100pt,
  fill: gradient.radial(..color.map.rainbow, space: color.hsl).sharp(10),
)
#square(
  size: 100pt,
  fill: gradient.conic(..color.map.rainbow, space: color.hsl).sharp(10),
)

--- gradient-linear-sharp-and-smooth paged ---
#square(
  size: 100pt,
  fill: gradient.linear(..color.map.rainbow, space: color.hsl).sharp(10, smoothness: 40%),
)
#square(
  size: 100pt,
  fill: gradient.radial(..color.map.rainbow, space: color.hsl).sharp(10, smoothness: 40%),
)
#square(
  size: 100pt,
  fill: gradient.conic(..color.map.rainbow, space: color.hsl).sharp(10, smoothness: 40%),
)

--- gradient-linear-stroke paged ---
#align(center + top, square(size: 50pt, fill: black, stroke: 5pt + gradient.linear(red, blue)))

--- gradient-fill-and-stroke paged ---
#set page(width: auto)
#let stroke = 10pt + gradient.linear(green, yellow, blue).sharp(5)
#let fill = gradient.linear(lime, yellow.lighten(60%), aqua).sharp(5)
#let scale = gradient.linear(black, white, black, white, black).sharp(5)
#let marked = (shape) => {
  shape
  place(center + top, line(length: 60pt, stroke: scale))
  place(center + horizon, line(length: 50pt, stroke: scale))
}
#grid(columns: 2, gutter: 15pt,
  marked(rect(width: 50pt, height: 50pt, radius: 0pt, stroke: stroke, fill: fill)),
  marked(rect(width: 50pt, height: 50pt, radius: 20pt, stroke: stroke, fill: fill)),
  marked(curve(stroke: stroke, fill: fill, curve.line((50pt, 0pt)), curve.line((50pt, 50pt)), curve.line((0pt, 50pt)), curve.close())),
  marked(circle(radius: 25pt, stroke: stroke, fill: fill)),
)

--- gradient-linear-stroke-relative-parent paged ---
// The image should look as if there is a single gradient that is being used for
// both the circle stroke and the block fill.
#align(
  center + horizon,
  block(
    width: 50pt,
    height: 50pt,
    fill: gradient.linear(red, blue).sharp(4),
    circle(
      radius: 18pt,
      stroke: 5pt + gradient.linear(red, blue, relative: "parent").sharp(4),
    )
  )
)

--- gradient-linear-line paged ---
// Test gradient on lines
#set page(width: 100pt, height: 100pt)
#line(length: 100%, stroke: 1pt + gradient.linear(red, blue))
#line(length: 100%, angle: 10deg, stroke: 1pt + gradient.linear(red, blue))
#line(length: 100%, angle: 10deg, stroke: 1pt + gradient.linear(red, blue, relative: "parent"))

--- gradient-radial-hsl paged ---
#square(
  size: 100pt,
  fill: gradient.radial(..color.map.rainbow, space: color.hsl),
)

--- gradient-radial-center paged ---
#grid(
  columns: 2,
  square(
    size: 50pt,
    fill: gradient.radial(..color.map.rainbow, space: color.hsl, center: (0%, 0%)),
  ),
  square(
    size: 50pt,
    fill: gradient.radial(..color.map.rainbow, space: color.hsl, center: (0%, 100%)),
  ),
  square(
    size: 50pt,
    fill: gradient.radial(..color.map.rainbow, space: color.hsl, center: (100%, 0%)),
  ),
  square(
    size: 50pt,
    fill: gradient.radial(..color.map.rainbow, space: color.hsl, center: (100%, 100%)),
  ),
)

--- gradient-radial-radius paged ---
#square(
  size: 50pt,
  fill: gradient.radial(..color.map.rainbow, space: color.hsl, radius: 10%),
)
#square(
  size: 50pt,
  fill: gradient.radial(..color.map.rainbow, space: color.hsl, radius: 72%),
)

--- gradient-radial-focal-center-and-radius paged ---
#circle(
  radius: 25pt,
  fill: gradient.radial(white, rgb("#8fbc8f"), focal-center: (35%, 35%), focal-radius: 5%),
)
#circle(
  radius: 25pt,
  fill: gradient.radial(white, rgb("#8fbc8f"), focal-center: (75%, 35%), focal-radius: 5%),
)

--- gradient-radial-relative-parent paged ---
// The image should look as if there is a single gradient that is being used for
// both the page and the rectangles.
#let grad = gradient.radial(red, blue, green, purple, relative: "parent");
#let my-rect = rect(width: 50%, height: 50%, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 2.5pt,
  fill: grad,
  background: place(top + left, my-rect),
)
#place(top + right, my-rect)
#place(bottom + center, rotate(45deg, my-rect))

--- gradient-radial-relative-self paged ---
// The image should look as if there are multiple gradients, one for each
// rectangle.
#let grad = gradient.radial(red, blue, green, purple, relative: "self");
#let my-rect = rect(width: 50%, height: 50%, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 2.5pt,
  fill: grad,
  background: place(top + left, my-rect),
)
#place(top + right, my-rect)
#place(bottom + center, rotate(45deg, my-rect))

--- gradient-radial-text paged ---
// Test that gradient fills on text.
// The solid bar gradients are used to make sure that all transforms are
// correct: if you can see the text through the bar, then the gradient is
// misaligned to its reference container.
#set page(width: 200pt, height: auto, margin: 10pt)
#set par(justify: true)
#set text(fill: gradient.radial(red, blue))
#lorem(30)

--- gradient-conic paged ---
#square(
  size: 50pt,
  fill: gradient.conic(..color.map.rainbow, space: color.hsv),
)

--- gradient-conic-center-shifted-1 paged ---
#square(
  size: 50pt,
  fill: gradient.conic(..color.map.rainbow, space: color.hsv, center: (10%, 10%)),
)

--- gradient-conic-center-shifted-2 paged ---
#square(
  size: 50pt,
  fill: gradient.conic(..color.map.rainbow, space: color.hsv, center: (90%, 90%)),
)

--- gradient-conic-angled paged ---
#square(
  size: 50pt,
  fill: gradient.conic(..color.map.rainbow, space: color.hsv, angle: 90deg),
)

--- gradient-conic-angled-negative-dimensions paged ---
#let grad = gradient.conic(center: (20%, 20%), angle: 90deg, ..color.map.rainbow)
#let negative-rect(width, height) = block(
  width: calc.abs(width),
  height: calc.abs(height),
  pad(
    left: calc.max(-width, 0pt),
    top: calc.max(-height, 0pt),
    rect(
      width: width,
      height: height,
      fill: grad
    ),
  ),
)
#grid(
  columns: 2,
  gutter: 5pt,
  negative-rect(-70pt, -70pt),
  negative-rect(25pt, -70pt),
  negative-rect(-70pt, 25pt),
)

--- gradient-linear-angled-aspect-ratio paged ---
#let grad = gradient.linear(angle: 135deg, ..color.map.inferno).sharp(6)
#grid(
  columns: 2,
  gutter: 5pt,
  rect(width: 70pt, height: 70pt, fill: grad),
  rect(width: 25pt, height: 70pt, fill: grad),
  rect(width: 70pt, height: 25pt, fill: grad),
)

--- gradient-conic-angled-aspect-ratio paged ---
#let grad = gradient.conic(center: (70%, 30%), angle: 135deg, ..color.map.inferno)
#grid(
  columns: 2,
  gutter: 5pt,
  rect(width: 70pt, height: 70pt, fill: grad),
  rect(width: 25pt, height: 70pt, fill: grad),
  rect(width: 70pt, height: 25pt, fill: grad),
)

--- gradient-radial-aspect-ratio paged ---
#let grad = gradient.radial(
  center: (70%, 30%),
  focal-center: (50%, 50%),
  focal-radius: 10%,
  ..color.map.inferno
).sharp(5)
#grid(
  columns: 2,
  gutter: 5pt,
  rect(width: 70pt, height: 70pt, fill: grad),
  rect(width: 25pt, height: 70pt, fill: grad),
  rect(width: 70pt, height: 25pt, fill: grad),
)

--- gradient-conic-oklab paged ---
// Test in Oklab space for reference.
#set page(
  width: 100pt,
  height: 100pt,
  fill: gradient.conic(red, purple, space: oklab)
)

--- gradient-conic-oklch paged ---
// Test in OkLCH space.
#set page(
  width: 100pt,
  height: 100pt,
  fill: gradient.conic(red, purple, space: oklch)
)

--- gradient-conic-hsv paged ---
// Test in HSV space.
#set page(
  width: 100pt,
  height: 100pt,
  fill: gradient.conic(red, purple, space: color.hsv)
)

--- gradient-conic-hsl paged ---
// Test in HSL space.
#set page(
  width: 100pt,
  height: 100pt,
  fill: gradient.conic(red, purple, space: color.hsl)
)

--- gradient-conic-relative-parent paged ---
// The image should look as if there is a single gradient that is being used for
// both the page and the rectangles.
#let grad = gradient.conic(red, blue, green, purple, relative: "parent");
#let my-rect = rect(width: 50%, height: 50%, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 2.5pt,
  fill: grad,
  background: place(top + left, my-rect),
)
#place(top + right, my-rect)
#place(bottom + center, rotate(45deg, my-rect))

--- gradient-conic-relative-self paged ---
// The image should look as if there are multiple gradients, one for each
// rectangle.
#let grad = gradient.conic(red, blue, green, purple, relative: "self");
#let my-rect = rect(width: 50%, height: 50%, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 2.5pt,
  fill: grad,
  background: place(top + left, my-rect),
)
#place(top + right, my-rect)
#place(bottom + center, rotate(45deg, my-rect))

--- gradient-conic-stroke paged ---
#align(
  center + bottom,
  square(
    size: 50pt,
    fill: black,
    stroke: 10pt + gradient.conic(red, blue)
  )
)

--- gradient-conic-text paged ---
#set page(width: 200pt, height: auto, margin: 10pt)
#set par(justify: true)
#set text(fill: gradient.conic(red, blue, angle: 45deg))
#lorem(30)

--- gradient-text-bad-relative-fill eval ---
// Make sure they don't work when `relative: "self"`.
// Hint: 17-61 make sure to set `relative: auto` on your text fill
// Error: 17-61 gradients and tilings on text must be relative to the parent
#set text(fill: gradient.linear(red, blue, relative: "self"))

--- gradient-text-bad-relative-stroke eval ---
// Make sure they don't work when `relative: "self"`.
// Hint: 19-63 make sure to set `relative: auto` on your text stroke
// Error: 19-63 gradients and tilings on text must be relative to the parent
#set text(stroke: gradient.linear(red, blue, relative: "self"))

--- gradient-text-global paged ---
// Test that gradient fills on text work for globally defined gradients.
#set page(width: 200pt, height: auto, margin: 10pt, background: {
  rect(width: 100%, height: 30pt, fill: gradient.linear(red, blue))
})
#set par(justify: true)
#set text(fill: gradient.linear(red, blue))
#lorem(30)

--- gradient-text-dir paged ---
// Sanity check that the direction works on text.
#set page(width: 200pt, height: auto, margin: 10pt, background: {
  // Warning: 62-65 the `dir` parameter is deprecated
  // Hint: 62-65 use the `angle` parameter instead, which also accepts a direction
  rect(height: 100%, width: 30pt, fill: gradient.linear(dir: btt, red, blue))
})
#set par(justify: true)
// Warning: 38-41 the `dir` parameter is deprecated
// Hint: 38-41 use the `angle` parameter instead, which also accepts a direction
#set text(fill: gradient.linear(dir: btt, red, blue))
#lorem(30)

--- gradient-text-in-container paged ---
// Test that gradient fills on text work for locally defined gradients.
#set page(width: auto, height: auto, margin: 10pt)
#show box: set text(fill: gradient.linear(..color.map.rainbow))
Hello, #box[World]!

--- gradient-text-rotate paged ---
// Test that gradients fills on text work with transforms.
#set page(width: auto, height: auto, margin: 10pt)
#show box: set text(fill: gradient.linear(..color.map.rainbow))
#rotate(45deg, box[World])

--- gradient-text-decoration paged ---
#set text(fill: gradient.linear(red, blue))

Hello #underline[World]! \
Hello #overline[World]! \
Hello #strike[World]! \

--- gradient-text-container-negative-dimensions paged ---
#pad(
  top: 10pt,
  left: 20pt,
  box(
    width: -20pt,
    height: -10pt,
    fill: gradient.linear(red, blue),
    text(fill: gradient.linear(red, blue), size: 8pt)[abc],
  )
)

--- gradient-transformed paged ---
// Test whether gradients work well when they are contained within a transform.
#let grad = gradient.linear(red, blue, green, purple, relative: "parent");
#let my-rect = rect(width: 50pt, height: 50pt, fill: grad)
#set page(
  height: 50pt,
  width: 50pt,
  margin: 2.5pt,
)
#place(top + right, scale(x: 200%, y: 130%, my-rect))
#place(bottom + center, rotate(45deg, my-rect))
#place(horizon + center, scale(x: 200%, y: 130%, rotate(45deg, my-rect)))

--- gradient-presets paged ---
// Test all gradient presets.
#set page(width: 100pt, height: auto, margin: 0pt)
#set text(fill: white, size: 18pt)
#set text(top-edge: "bounds", bottom-edge: "bounds")

#let presets = (
  ("turbo", color.map.turbo),
  ("cividis", color.map.cividis),
  ("rainbow", color.map.rainbow),
  ("spectral", color.map.spectral),
  ("viridis", color.map.viridis),
  ("inferno", color.map.inferno),
  ("magma", color.map.magma),
  ("plasma", color.map.plasma),
  ("rocket", color.map.rocket),
  ("mako", color.map.mako),
  ("coolwarm", color.map.coolwarm),
  ("vlag", color.map.vlag),
  ("icefire", color.map.icefire),
  ("flare", color.map.flare),
  ("crest", color.map.crest),
)

#stack(
  spacing: 3pt,
  ..presets.map(((name, preset)) => block(
    width: 100%,
    height: 20pt,
    fill: gradient.linear(..preset),
    align(center + horizon, smallcaps(name)),
  ))
)

// Test that gradients are applied correctly on equations.

--- gradient-math-cancel paged ---
// Test on cancel
#show math.equation: set text(fill: gradient.linear(..color.map.rainbow))
#show math.equation: box

$ a dot cancel(5) = cancel(25) 5 x + cancel(5) 1 $

--- gradient-math-frac paged ---
// Test on frac
#show math.equation: set text(fill: gradient.linear(..color.map.rainbow))
#show math.equation: box

$ nabla dot bold(E) = frac(rho, epsilon_0) $

--- gradient-math-root paged ---
// Test on root
#show math.equation: set text(fill: gradient.linear(..color.map.rainbow))
#show math.equation: box

$ x_"1,2" = frac(-b plus.minus sqrt(b^2 - 4 a c), 2 a) $

--- gradient-math-mat paged ---
// Test on matrix
#show math.equation: set text(fill: gradient.linear(..color.map.rainbow))
#show math.equation: box

$ A = mat(
  1, 2, 3;
  4, 5, 6;
  7, 8, 9
) $

--- gradient-math-underover paged ---
// Test on underover
#show math.equation: set text(fill: gradient.linear(..color.map.rainbow))
#show math.equation: box

$ underline(X^2) $
$ overline("hello, world!") $

--- gradient-math-dir paged ---
// Test a different direction
// Warning: 79-82 the `dir` parameter is deprecated
// Hint: 79-82 use the `angle` parameter instead, which also accepts a direction
#show math.equation: set text(fill: gradient.linear(..color.map.rainbow, dir: ttb))
#show math.equation: box

$ A = mat(
  1, 2, 3;
  4, 5, 6;
  7, 8, 9
) $

$ x_"1,2" = frac(-b plus.minus sqrt(b^2 - 4 a c), 2 a) $

--- gradient-math-misc paged ---
// Test miscellaneous
#show math.equation: set text(fill: gradient.linear(..color.map.rainbow))
#show math.equation: box

$ hat(x) = bar x bar = vec(x, y, z) = tilde(x) = dot(x) $
$ x prime = vec(1, 2, delim: "[") $
$ sum_(i in NN) 1 + i $
$ attach(
  Pi, t: alpha, b: beta,
  tl: 1, tr: 2+3, bl: 4+5, br: 6,
) $

--- gradient-math-radial paged ---
// Test radial gradient
#show math.equation: set text(fill: gradient.radial(..color.map.rainbow, center: (30%, 30%)))
#show math.equation: box

$ A = mat(
  1, 2, 3;
  4, 5, 6;
  7, 8, 9
) $

--- gradient-math-conic paged ---
// Test conic gradient
#show math.equation: set text(fill: gradient.conic(red, blue, angle: 45deg))
#show math.equation: box

$ A = mat(
  1, 2, 3;
  4, 5, 6;
  7, 8, 9
) $


--- gradient-kind eval ---
// Test gradient functions.
#test(gradient.linear(red, green, blue).kind(), gradient.linear)

--- gradient-stops eval ---
#test(gradient.linear(red, green, blue, space: rgb).stops(), ((red, 0%), (green, 50%), (blue, 100%)))

--- gradient-sample eval ---
#test(gradient.linear(red, green, blue, space: rgb).sample(0%), red)
#test(gradient.linear(red, green, blue, space: rgb).sample(25%), rgb("#97873b"))
#test(gradient.linear(red, green, blue, space: rgb).sample(50%), green)
#test(gradient.linear(red, green, blue, space: rgb).sample(75%), rgb("#17a08c"))
#test(gradient.linear(red, green, blue, space: rgb).sample(100%), blue)

--- gradient-space eval ---
#test(gradient.linear(red, green, space: rgb).space(), rgb)
#test(gradient.linear(red, green, space: oklab).space(), oklab)
#test(gradient.linear(red, green, space: oklch).space(), oklch)
#test(gradient.linear(red, green, space: cmyk).space(), cmyk)
#test(gradient.linear(red, green, space: luma).space(), luma)
#test(gradient.linear(red, green, space: color.linear-rgb).space(), color.linear-rgb)
#test(gradient.linear(red, green, space: color.hsl).space(), color.hsl)
#test(gradient.linear(red, green, space: color.hsv).space(), color.hsv)

--- gradient-relative eval ---
#test(gradient.linear(red, green, relative: "self").relative(), "self")
#test(gradient.linear(red, green, relative: "parent").relative(), "parent")
#test(gradient.linear(red, green).relative(), auto)

--- gradient-angle eval ---
#test(gradient.linear(red, green).angle(), 0deg)
// Warning: 40-43 the `dir` parameter is deprecated
// Hint: 40-43 use the `angle` parameter instead, which also accepts a direction
#test(gradient.linear(red, green, dir: ltr).angle(), 0deg)
// Warning: 40-43 the `dir` parameter is deprecated
// Hint: 40-43 use the `angle` parameter instead, which also accepts a direction
#test(gradient.linear(red, green, dir: rtl).angle(), 180deg)
// Warning: 40-43 the `dir` parameter is deprecated
// Hint: 40-43 use the `angle` parameter instead, which also accepts a direction
#test(gradient.linear(red, green, dir: ttb).angle(), 90deg)
// Warning: 40-43 the `dir` parameter is deprecated
// Hint: 40-43 use the `angle` parameter instead, which also accepts a direction
#test(gradient.linear(red, green, dir: btt).angle(), 270deg)

--- gradient-repeat eval ---
#test(
  gradient.linear(red, green, blue, space: rgb).repeat(2).stops(),
  ((red, 0%), (green, 25%), (blue, 50%), (red, 50%), (green, 75%), (blue, 100%))
)
#test(
  gradient.linear(red, green, blue, space: rgb).repeat(2, mirror: true).stops(),
  ((red, 0%), (green, 25%), (blue, 50%), (green, 75%), (red, 100%))
)

--- issue-2902-gradient-oklch-panic paged ---
// Minimal reproduction of #2902
#set page(width: 15cm, height: auto, margin: 1em)
#set block(width: 100%, height: 1cm, above: 2pt)

// Oklch
#block(fill: gradient.linear(red, purple, space: oklch))
#block(fill: gradient.linear(..color.map.rainbow, space: oklch))
#block(fill: gradient.linear(..color.map.plasma, space: oklch))

--- issue-2902-gradient-oklab-panic paged ---
#set page(width: 15cm, height: auto, margin: 1em)
#set block(width: 100%, height: 1cm, above: 2pt)

// Oklab
#block(fill: gradient.linear(red, purple, space: oklab))
#block(fill: gradient.linear(..color.map.rainbow, space: oklab))
#block(fill: gradient.linear(..color.map.plasma, space: oklab))

--- issue-5819-gradient-repeat eval ---
// Ensure the gradient constructor generates monotonic stops which can be fed
// back into the gradient constructor itself.
#let my-gradient = gradient.linear(red, blue).repeat(5)
#let _ = gradient.linear(..my-gradient.stops())
#let my-gradient2 = gradient.linear(red, blue).repeat(5, mirror: true)
#let _ = gradient.linear(..my-gradient2.stops())

--- issue-6162-coincident-gradient-stops-export-png paged ---
// Ensure that multiple gradient stops with the same position
// don't cause a panic.
#rect(
  fill: gradient.linear(
    (red, 0%),
    (green, 0%),
    (blue, 100%),
  )
)
#rect(
  fill: gradient.linear(
    (red, 0%),
    (green, 100%),
    (blue, 100%),
  )
)
#rect(
  fill: gradient.linear(
    (white, 0%),
    (red, 50%),
    (green, 50%),
    (blue, 100%),
  )
)

--- issue-6680-gradient-linear-with-aspect-correction paged ---
#set page(width: 200pt, height: auto, margin: 10pt, fill: gradient.linear(red, blue, angle: 45deg).sharp(2))

--- issue-6597-gradient-angle-negative-size paged ---
#set rect(fill: gradient.linear(angle: 45deg, ..color.map.viridis))
#grid(columns: (1cm, 1cm), rows: 5mm, gutter: 1mm, align: center + horizon,
  rect(width: +1cm, height: +5mm), rect(width: -1cm, height: +5mm),
  rect(width: +1cm, height: -5mm), rect(width: -1cm, height: -5mm),
)

--- issue-9049-gradient-text-zero-height paged ---
// Test that gradients on text are visible when the parent has zero height.
#set page(width: auto, height: auto, margin: 10pt)
#set text(fill: gradient.linear(red, blue))
#block(height: 0pt)[Zero-height block]
#v(1.5em)
#block(text(top-edge: "baseline")[Baseline top edge])

--- gradient-angle-rotation-aspect paged ---
#grid(columns: (1cm, 1cm), rows: 5mm, gutter: 1mm, align: center + horizon,
  rect(width: 1cm, height: 5mm, fill: gradient.linear(angle: 60deg, ..color.map.spectral)),
  rect(width: 1cm, height: 5mm, fill: gradient.linear(angle: 120deg, ..color.map.spectral)),
  rect(width: 1cm, height: 5mm, fill: gradient.linear(angle: 300deg, ..color.map.spectral)),
  rect(width: 1cm, height: 5mm, fill: gradient.linear(angle: 240deg, ..color.map.spectral)),
)

--- gradient-negative-square-angles paged ---
#grid(columns: 12, ..for i in range(-24,24){(
  rect(width: 3mm, height: 3mm, fill: gradient.linear(yellow, black, angle: i * 15deg).sharp(3)),
)})

--- gradient-line-stroke paged ---
#set page(width: auto, height: auto, margin: 5pt)
#let test = g => {
  box(width: 100pt, height: 100pt, {
    place(dx: 40pt, dy: 40pt, circle(radius: 10pt, fill: g))
    for i in range(0,12){
      place(dx: 50pt + 12pt*calc.cos(i*30deg), dy: 50pt + 12pt*calc.sin(i*30deg),
        line(length: 36pt, angle: i*30deg, stroke: g + 10pt)
      )
    }
  })
}
#grid(columns: 4,
  ..(0deg, 30deg, 45deg, 90deg, 180deg, -125deg).map(
    a => test(gradient.linear(yellow, black, angle: a).sharp(4))),
  test(gradient.radial(blue, orange).sharp(4)),
  test(gradient.conic(..color.map.spectral).sharp(12)),
)

--- gradient-curve-stroke paged ---
#set page(width: auto, height: auto, margin: 5pt)
#let test = g => {
  box(width: 100pt, height: 100pt, {
    place(dx: 40pt, dy: 40pt, circle(radius: 10pt, fill: g))
    for i in range(0,12){
      place(dx: 50pt + 12pt*calc.cos(i*30deg), dy: 50pt + 12pt*calc.sin(i*30deg),
        curve(
          curve.line((36pt * calc.cos(i*30deg), 36pt * calc.sin(i*30deg))),
          stroke: g + 10pt,
        )
      )
    }
  })
}
#grid(columns: 4,
  ..(0deg, 30deg, 45deg, 90deg, 180deg, -125deg).map(
    a => test(gradient.linear(yellow, black, angle: a).sharp(4))),
  test(gradient.radial(blue, orange).sharp(4)),
  test(gradient.conic(..color.map.spectral).sharp(12)),
)

--- gradient-curve-stroke-quad paged ---
#set page(width: auto, height: auto, margin: 5pt)
#let test = g => {
  box(width: 100pt, height: 100pt, {
    place(dx: 40pt, dy: 40pt, circle(radius: 10pt, fill: g))
    for i in range(0,12){
      place(dx: 50pt + 12pt*calc.cos(i*30deg), dy: 50pt + 12pt*calc.sin(i*30deg),
        curve(
          curve.quad((18pt * calc.cos((i+1)*30deg), 18pt * calc.sin((i+1)*30deg)), (36pt * calc.cos(i*30deg), 36pt * calc.sin(i*30deg))),
          stroke: g + 10pt,
        )
      )
    }
  })
}
#grid(columns: 4,
  ..(0deg, 30deg, 45deg, 90deg, 180deg, -125deg).map(
    a => test(gradient.linear(yellow, black, angle: a).sharp(4))),
  test(gradient.radial(blue, orange).sharp(4)),
  test(gradient.conic(..color.map.spectral).sharp(12)),
)

--- gradient-line-cap paged ---
// Test that line caps are taken into account for gradient fills.
#for cap in ("square", "butt", "round"){
  box(line(length: 10pt, stroke: (
    thickness: 20pt,
    paint: gradient.radial(blue, orange).sharp(4),
    cap: cap
  )), width: 30pt)
}

--- issue-6068-curve-stroke-gradient paged ---
#let stroke = gradient.linear(blue, red).sharp(2)
#line(start: (0pt, 0pt), end: (100pt, 0pt), stroke: stroke)
#curve(curve.line((100pt, 0pt)), stroke: stroke)
#curve(curve.quad(none, (100pt, 0pt)), stroke: stroke)
#curve(
  curve.quad(none, (100pt, 0pt)),
  curve.quad(none, (100pt, 10pt)),
  stroke: stroke
)
#line(start: (10pt, 0pt), end: (90pt, 0pt), stroke: stroke)
#curve(
  curve.move((10pt, 0pt)),
  curve.quad(none, (90pt, 0pt)),
  curve.quad(none, (90pt, 10pt)),
  stroke: stroke
)

--- issue-5705-gradient-border-stroke paged ---
#let stroke = (
  top: gradient.linear(green, black, yellow, angle: 90deg) + 15pt,
  right: gradient.linear(green, black, yellow, angle: 180deg) + 15pt,
  bottom: gradient.linear(green, black, yellow, angle: 270deg) + 15pt,
  left: gradient.linear(green, black, yellow, angle: 0deg) + 15pt,
)
#set align(center + horizon)
#rect(width: 100pt, height: 100pt, radius: 15pt, stroke: stroke,
  rect(width: 65pt, height: 65pt, radius: 0pt, stroke: stroke,
    rect(width: 30pt, height: 30pt, radius: 30pt, stroke: stroke)
  )
)

--- gradient-spot-color-same-colorant paged ---
// Test gradient with spot colors of the same colorant (should interpolate tint)
#let pantone = color.spot("PANTONE 2221 C", eastern)
#set page(width: 100pt, height: 30pt, margin: 0pt)
#let g = gradient.linear(
  pantone.tint(20%),
  pantone.tint(100%),
  space: pantone,
)
#test(g.sample(10%).space(), pantone)
#block(
  width: 100%,
  height: 100%,
  fill: g,
)

--- gradient-spot-color-different-colorant eval ---
// Test gradient with spot colors of a different colorant (should error)
#let pantone = color.spot("PANTONE 185 C", rgb(89.4%, 0.7%, 17%))
#let ral = color.spot("RAL 1023", rgb("#F0CA00"))
#let g = gradient.linear(
  pantone.tint(20%),
  // Error: 3-17 cannot convert spot color to different spot colorant
  // Hint: 3-17 colorant of the color is `"RAL 1023"`
  // Hint: 3-17 colorant of the color space is `"PANTONE 185 C"`
  ral.tint(100%),
  // Hint: 10-17 gradient color mixing space specified here
  space: pantone,
)

--- gradient-spot-color-to-process paged ---
// Test gradient with spot color mixed with process color (uses fallback in process space)
#let pantone = color.spot("PANTONE 185 C", rgb(89.4%, 0.7%, 17%))
#set page(width: 100pt, height: 30pt, margin: 0pt)
#block(
  width: 100%,
  height: 100%,
  fill: gradient.linear(
    pantone.tint(80%),
    blue,
    space: rgb,
  ),
)
