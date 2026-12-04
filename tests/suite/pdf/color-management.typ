--- pdf-output-profile-cmyk pdf ---
// CMYK colors are written with the output profile instead of as
// device colors. Other colors stay as they are.
#set pdf(output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none))
#rect(fill: cmyk(0%, 80%, 80%, 10%), stroke: cmyk(100%, 0%, 0%, 0%))
#rect(fill: rgb("#c0392b"))
#text(fill: cmyk(0%, 0%, 0%, 100%))[Black ink]

--- pdf-output-condition pdf ---
// A registered printing condition names the output intent.
#set pdf(
  output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none),
  output-condition: "FOGRA39",
)
#rect(fill: cmyk(0%, 80%, 80%, 10%))

--- pdf-output-condition-invalid eval ---
// Error: 28-30 expected string or none, found integer
#set pdf(output-condition: 39)

--- pdf-output-condition-without-profile pdf ---
// Error: 2-38 cannot name a printing condition without an output profile
// Hint: 2-38 set `pdf(output-profile: ..)` to the ICC profile of the printing condition
#set pdf(output-condition: "FOGRA39")

--- pdf-gradient-conic-luma pdf ---
// A gray conic gradient has one color component.
#rect(fill: gradient.conic(luma(0%), luma(100%), space: luma))

--- pdf-output-profile-pdfa pdf ---
// A CMYK profile makes CMYK colors valid in PDF/A.
#set pdf(
  standard: "a-2b",
  output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none),
)
#set document(date: datetime(year: 1970, month: 1, day: 1))
#rect(fill: gradient.linear(cmyk(100%, 0%, 0%, 0%), cmyk(0%, 100%, 0%, 0%), space: cmyk))
#text(fill: cmyk(0%, 0%, 0%, 100%))[Black ink]

--- pdf-output-profile-pdfa-missing pdf ---
#set pdf(standard: "a-2b")
#set document(date: datetime(year: 1970, month: 1, day: 1))
// Error: PDF/A-2b error: the PDF is missing a CMYK profile
// Hint: set `pdf(output-profile: ..)` to the ICC profile of the printing condition
#rect(fill: cmyk(0%, 80%, 80%, 10%))

--- pdf-convert-colors pdf ---
// Everything is converted to CMYK through the profile, gray only uses black
// ink, and transparency is kept.
#set pdf(
  output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none),
  convert-colors: true,
)
#rect(fill: rgb("#c0392b"), stroke: 2pt + oklch(60%, 0.2, 250deg))
#rect(fill: cmyk(0%, 80%, 80%, 10%))
#rect(fill: rgb(0, 128, 255, 50%))
#rect(fill: gradient.linear(..color.map.viridis))
#rect(fill: gradient.conic(red, blue))
#rect(fill: color.spot("Brand Blue", rgb("#1c4e9c")).tint(60%))
#rect(fill: tiling(size: (10pt, 10pt), circle(radius: 4pt, fill: green)))
Gray text in #text(fill: luma(40%))[black ink].

--- pdf-convert-colors-perceptual pdf ---
#set pdf(
  output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none),
  convert-colors: true,
  rendering-intent: "perceptual",
)
#rect(fill: rgb("#c0392b"))

--- pdf-convert-colors-pdfa pdf ---
#set pdf(
  standard: "a-2b",
  output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none),
  convert-colors: true,
)
#set document(date: datetime(year: 1970, month: 1, day: 1))
#rect(fill: gradient.radial(red, blue))
Converted text.

--- pdf-convert-colors-without-profile pdf ---
// Error: 2-31 cannot convert colors without an output profile
// Hint: 2-31 set `pdf(output-profile: ..)` to the ICC profile of the printing condition
#set pdf(convert-colors: true)

--- pdf-output-profile-invalid pdf ---
// Error: 2-42 failed to read output profile (Invalid ICC profile)
#set pdf(output-profile: bytes("no icc"))

--- pdf-rendering-intent-invalid eval ---
// Error: 28-35 expected "perceptual", "relative-colorimetric", "saturation", or "absolute-colorimetric"
#set pdf(rendering-intent: "vivid")
