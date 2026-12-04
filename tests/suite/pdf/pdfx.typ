--- pdf-x4 pdf ---
// Links are left out, everything else is printed as usual.
#set page(width: 120pt, height: 80pt, bleed: 6pt)
#set pdf(
  standard: "x-4",
  output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none),
  output-condition: "FOGRA39",
)
#set document(title: [Flyer], date: datetime(year: 1970, month: 1, day: 1))
#rect(fill: cmyk(0%, 80%, 80%, 10%))
#rect(fill: rgb(0, 128, 255, 50%))
See #link("https://typst.app")[Typst].

--- pdf-x4-with-pdfa pdf ---
#set pdf(
  standard: ("x-4", "a-2b"),
  output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none),
)
#set document(title: [Flyer], date: datetime(year: 1970, month: 1, day: 1))
#text(fill: cmyk(0%, 0%, 0%, 100%))[Black ink]

--- pdf-x4-missing-profile pdf ---
#set pdf(standard: "x-4")
#set document(title: [Flyer], date: datetime(year: 1970, month: 1, day: 1))
// Error: PDF/X-4 error: the PDF is missing an output intent
// Hint: set `pdf(output-profile: ..)` to the ICC profile of the printing condition
Hello

--- pdf-x4-not-output-device pdf ---
#let profile = read("/tests/data/synthetic-cmyk.icc", encoding: none)
// Mark the profile as a color space profile instead of a printer profile.
#let profile = bytes(
  array(profile.slice(0, 12)) + array(bytes("spac")) + array(profile.slice(16))
)
// Error: 2-51 PDF/X-4 requires the profile of an output device
// Hint: 2-51 use the ICC profile of the printing condition, like a FOGRA or GRACoL profile
#set pdf(standard: "x-4", output-profile: profile)

--- pdf-x4-form-field pdf ---
#set pdf(
  standard: "x-4",
  output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none),
)
#set document(title: [Form], date: datetime(year: 1970, month: 1, day: 1))
#form[
  // Error: 4-19 PDF/X-4 error: the PDF contains an interactive element
  // Hint: 4-19 form fields cannot be used in this PDF standard
  #form.checkbox()
]

--- pdf-x4-version-incompatible eval ---
// Error: 20-34 PDF 2.0 is not compatible with PDF/X-4
// Hint: 20-34 PDF/X-4 requires a version between PDF 1.4 and PDF 1.6
#set pdf(standard: ("2.0", "x-4"))
