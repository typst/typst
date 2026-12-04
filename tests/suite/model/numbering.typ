// Test integrated numbering patterns.

--- numbering eval ---
#let t(pat: "1", step: 1, ..vals) = {
  let num = 0
  for val in vals.pos() {
    if type(val) == int {
      num = val
    } else {
      test(numbering(pat, num), val)
      num += step
    }
  }
}

// Arabic.
#t(pat: "1", "0", "1", "2", "3", "4", "5", "6", 107, "107", "108")

// Greek.
#t(
  pat: "α",
  "𐆊", "α", "β", "γ", "δ", "ε", "στ", "ζ", "η", "θ", "ι",
  "ια", "ιβ", "ιγ", "ιδ", "ιε", "ιστ", "ιζ", "ιη", "ιθ", "κ",
  241, "σμα",
  999, "ϡϟθ",
  1005, "͵αε",
  1999, "͵αϡϟθ",
  2999, "͵βϡϟθ",
  3000, "͵γ",
  3398, "͵γτϟη",
  4444, "͵δυμδ",
  5683, "͵εχπγ",
  9184, "͵θρπδ",
  9999, "͵θϡϟθ",
)
#t(
  pat: sym.Alpha,
  "𐆊", "Α", "Β", "Γ", "Δ", "Ε", "ΣΤ", "Ζ", "Η", "Θ", "Ι",
  "ΙΑ", "ΙΒ", "ΙΓ", "ΙΔ", "ΙΕ", "ΙΣΤ", "ΙΖ", "ΙΗ", "ΙΘ", "Κ",
  241, "ΣΜΑ",
)

// Symbols.
#t(pat: "*", 1, "*", "†", "‡", "§", "¶", "‖", "**")

// Hebrew.
#t(pat: "א", step: 2, 9, "ט", "יא", "יג", 15, "טו", 16, "טז")

// Chinese.
#t(pat: "一", step: 2, 9, "九", "十一", "十三", "十五", "十七", "十九")
#t(pat: "壹", step: 2, 9, "玖", "拾壹", "拾叁", "拾伍", "拾柒", "拾玖")

// Japanese.
#t(pat: "イ", 1, "イ", "ロ", "ハ", 47, "ス", "イイ", "イロ", "イハ", 2256, "スス", "イイイ")
#t(pat: "い", 1, "い", "ろ", "は", 47, "す", "いい", "いろ", "いは")
#t(pat: "あ", 1, "あ", "い", "う", "え", "お", "か", "き", "く")
#t(pat: "ア", 1, "ア", "イ", "ウ", "エ", "オ", "カ", "キ", "ク")

// Korean.
#t(pat: "가", 1, "가", "나", "다", 47, "다마", "다바", "다사", "다아")
#t(pat: "ㄱ", 1, "ㄱ", "ㄴ", "ㄷ", 47, "ㄷㅁ")

// Arabic Indic.
#t(pat: "\u{0661}", 1475, "١٤٧٥")
#t(pat: "\u{06F1}", 1475, "۱۴۷۵")

// Devanagari.
#t(pat: "\u{0967}", 1, "१")
#t(pat: "\u{0967}", 10, "१०")
#t(pat: "\u{0967}", 123456789, "१२३४५६७८९")

// Bengali.
#t(pat: "\u{09E7}", 1, "১")
#t(pat: "\u{09E7}", 10, "১০")
#t(pat: "\u{09E7}", 123456789, "১২৩৪৫৬৭৮৯")

// Bengali Consonants.
#t(pat: "\u{0995}", 1, "ক")
#t(pat: "\u{0995}", 32, "হ")
#t(pat: "\u{0995}", 32*2 , "কহ")

// Armenian.
#t(pat: "ա", 1, "ա", "բ", "գ", 10, "ժ", 15, "ժե", 24, "իդ", 2025, "սիե")
#t(pat: "Ա", 1, "Ա", "Բ", "Գ", 10, "Ժ", 15, "ԺԵ", 24, "ԻԴ", 2025, "ՍԻԵ")

// Circled number.
#t(pat: "①", 1, "①")
#t(pat: "①", 50, "㊿")

// Double-circled number.
#t(pat: "⓵", 1, "⓵")
#t(pat: "⓵", 10, "⓾")

--- numbering-negative eval ---
// Error: 17-19 number must be at least zero
#numbering("1", -1)

--- numbering-illegal-zero paged ---
#test(numbering("१", 0), "०")
// Warning: 2-19 the numeral system `korean.syllable` cannot represent zero
// Hint: 2-19 this will become a hard error in the future
#numbering("가", 0)

--- numbering-too-high paged ---
// Warning: 2-20 the number 51 is too large to be represented with the `arabic.o` numeral system
// Hint: 2-20 this will become a hard error in the future
#numbering("①", 51)

--- enum-numbering-too-high paged ---
#set enum(numbering: "⓵")
// Warning: 1-9 the number 11 is too large to be represented with the `arabic.oo` numeral system
// Hint: 1-9 this will become a hard error in the future
11. Test

--- page-numbering-too-high paged ---
// Warning: the number 100 is too large to be represented with the `arabic.o` numeral system
// Hint: this will become a hard error in the future
#set page(numbering: "①")
#counter(page).update(100)
Hello

--- page-numbering-too-high-pdf pdf ---
// The page number is not displayed on the page. Instead, it is only computed to
// be embedded in the PDF metadata so the error is triggered in `typst-pdf`
// instead of `typst-layout`. For now, we ignore it and generate the PDF anyway,
// without using the user-provided page numbering.
#set page(numbering: "①", footer: none)
#counter(page).update(100)
Hello

--- footnote-numbering-too-high paged ---
#set footnote(numbering: "①")
#counter(footnote).update(100)
// Warning: 2-12 the number 101 is too large to be represented with the `arabic.o` numeral system
// Hint: 2-12 this will become a hard error in the future
#footnote[]

--- numbering-braced eval ---
// Braced shorthands and names are equivalent.
#test(numbering("{1}", 3), "3")
#test(numbering("{arabic}", 3), "3")
#test(numbering("{1}.{a})", 1, 2), "1.b)")
#test(numbering("{roman}.{Latin}", 4, 2), "iv.B")
#test(numbering("({1}.{a})", 1, 2, 3), "(1.b.c)")

// Outside of braces, shorthands are text.
#test(numbering("Teil {1}", 3), "Teil 3")
#test(numbering("Appendix {A}", 2), "Appendix B")
#test(numbering("{I} a", 4), "IV a")

--- numbering-braced-names eval ---
// Numeral systems without a shorthand (#6484).
#test(numbering("{chinese.trad}", 10000), "一萬")
#test(numbering("{Chinese.trad}", 2), "貳")
#test(numbering("{Chinese.simple}", 2), "贰")
#test(numbering("{arabic.o}-{greek}", 3, 2), "③-β")

--- numbering-braced-escapes eval ---
#test(numbering("{{{1}}}", 5), "{5}")
#test(numbering("{1} {{i}}", 5), "5 {i}")
#test(numbering("}}{a}{{", 2), "}b{")
#test(numbering("{{}}{1}", 5), "{}5")

--- numbering-legacy eval ---
// Without a valid braced shorthand or name, patterns work as before.
#test(numbering("Teil 1", 3), "Teiii")
#test(numbering("1.a)", 1, 2), "1.b)")
#test(numbering("{x} 1", 5), "{x} 5")
#test(numbering("{ 1 }", 5), "{ 5 }")
#test(numbering("{{1}}", 5), "{{5}}")
#test(numbering("{}1", 5), "{}5")
#test(numbering("1}", 5), "5}")

--- numbering-braced-repr paged empty ---
// Patterns keep their syntax, braced ones prefer shorthands.
#set enum(numbering: "{1}.{a})")
#context test(enum.numbering, "{1}.{a})")
#set enum(numbering: "{arabic} {{x}}")
#context test(enum.numbering, "{1} {{x}}")
#set enum(numbering: "{chinese.trad}")
#context test(enum.numbering, "{chinese.trad}")
#set enum(numbering: "Teil 1")
#context test(enum.numbering, "Teil 1")
#set enum(numbering: "{x} 1")
#context test(enum.numbering, "{x} 1")

--- numbering-braced-unknown-name eval ---
// Error: 12-28 unknown numeral system `roemisch`
// Hint: 12-28 valid names are `arabic`, `arabic.o`, `arabic.oo`, `latin`, `Latin`, `roman`, `Roman`, `greek`, `Greek`, `armenian`, `Armenian`, `hebrew`, `chinese.simple`, `Chinese.simple`, `chinese.trad`, `Chinese.trad`, `hiragana.aiueo`, `hiragana.iroha`, `katakana.aiueo`, `katakana.iroha`, `korean.jamo`, `korean.syllable`, `arabic.eastern`, `arabic.abjad`, `persian`, `devanagari`, `tibetan`, `bengali`, `bengali.letter`, `symbol`
// Hint: 12-28 write `{{` and `}}` for literal braces
#numbering("{1}.{roemisch}", 1)

--- numbering-braced-empty eval ---
// Error: 12-19 empty braces in numbering pattern
// Hint: 12-19 write `{{}}` for literal braces
#numbering("{1}{}", 1)

--- numbering-braced-unmatched-open eval ---
// Error: 12-21 unmatched `{` in numbering pattern
// Hint: 12-21 write `{{` for a literal `{`
#numbering("{1} { x", 1)

--- numbering-braced-unmatched-close eval ---
// Error: 12-18 unmatched `}` in numbering pattern
// Hint: 12-18 write `}}` for a literal `}`
#numbering("{1}}", 1)
