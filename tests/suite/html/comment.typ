--- html-comment html ---
#html.comment("Generated with Typst")

--- html-comment-escaped html ---
#html.comment("a & b < c > d \"e\" 'f'")

--- html-comment-unescaped html ---
#html.comment("a & b < c > d \"e\" 'f'", escape: false)

--- html-comment-named html ---
#html.comment(content: "<named>", escape: false)

--- html-comment-escape-content eval ---
// Error: 14-28 expected string, found content
#html.comment[Not a string]

--- html-comment-non-char html ---
// Error: 2-26 the character `"\u{fdd0}"` cannot be encoded in HTML
#html.comment("\u{fdd0}")
