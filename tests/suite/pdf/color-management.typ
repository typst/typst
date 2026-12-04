--- pdf-output-profile-cmyk pdf ---
// CMYK colors are written with the output profile instead of as
// device colors. Other colors stay as they are.
#set pdf(output-profile: read("/tests/data/synthetic-cmyk.icc", encoding: none))
#rect(fill: cmyk(0%, 80%, 80%, 10%), stroke: cmyk(100%, 0%, 0%, 0%))
#rect(fill: rgb("#c0392b"))
#text(fill: cmyk(0%, 0%, 0%, 100%))[Black ink]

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

--- pdf-output-profile-invalid pdf ---
// Error: 2-42 failed to read output profile (Invalid ICC profile)
#set pdf(output-profile: bytes("no icc"))
