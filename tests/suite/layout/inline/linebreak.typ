// Test line breaks.

--- linebreak-overflow paged ---
// Test overlong word that is not directly after a hard break.
This is a spaceexceedinglylongy.

--- linebreak-overflow-double paged ---
// Test two overlong words in a row.
Supercalifragilisticexpialidocious Expialigoricmetrioxidation.

--- linebreak-hyphen-nbsp paged ---
// Test for non-breaking space and hyphen.
There are non\u{2011}breaking~characters.

--- linebreak-narrow-nbsp paged ---
// Test for narrow non-breaking space.
#show "_": sym.space.nobreak.narrow
0.1_g, 1_g, 10_g, 100_g, 1_000_g, 10_000_g, 100_000_g, 1_000_000_g

--- linebreak-shape-run paged ---
// Test that there are no unwanted line break opportunities on run change.
This is partly emp#emph[has]ized.

--- linebreak-manual paged ---
Hard #linebreak() break.

--- linebreak-manual-directly-after-automatic paged ---
// Test hard break directly after normal break.
Hard break directly after \ normal break.

--- linebreak-manual-consecutive paged ---
// Test consecutive breaks.
Two consecutive \ \ breaks and three \ \ more.

--- linebreak-manual-trailing-multiple paged ---
// Test forcing an empty trailing line.
Trailing break \ \

--- linebreak-manual-justified paged ---
// Test justified breaks.
#set par(justify: true)
With a soft #linebreak(justify: true)
break you can force a break without #linebreak(justify: true)
breaking justification. #linebreak(justify: false)
Nice!

--- linebreak-whitespace-trimming paged ---
// Ensure that even spaces across multiple layout items are trimmed during
// line breaking.
#block(width: 15pt, box(fill: aqua, underline("A   " + text(fill: blue, " ") + "    B")))

--- issues-7168-linebreak-whitespace-trimming-justify-rtl paged ---
#set page(width: 80pt)
#set par(justify: true)
#set text(dir: rtl)

Hello From Earth

--- linebreak-thai paged ---
// Test linebreak for East Asian languages
#set text(lang: "th", font: "Noto Sans Thai")
ทีวีตรวจทานนอร์ทแฟรีเลคเชอร์โกลด์อัลบัมเชอร์รี่เย้วสโตร์กฤษณ์เคลมเยอบีร่าพ่อค้าบลูเบอร์รี่สหัสวรรษโฮปแคนูโยโย่จูนสตรอว์เบอร์รีซื่อบื้อเยนแบ็กโฮเป็นไงโดนัททอมสเตริโอแคนูวิทย์แดรี่โดนัทวิทย์แอปพริคอทเซอร์ไพรส์ไฮบริดกิฟท์อินเตอร์โซนเซอร์วิสเทียมทานโคโยตี้ม็อบเที่ยงคืนบุญคุณ

--- linebreak-cite-punctuation paged ---
// Test punctuation after citations.
#set page(width: 162pt)

They can look for the details in @netwok,
which is the authoritative source.

#bibliography("/assets/bib/works.bib")

--- linebreak-math-punctuation paged ---
// Test punctuation after math equations.
#set page(width: 85pt)

We prove $1 < 2$. \
We prove $1 < 2$! \
We prove $1 < 2$? \
We prove $1 < 2$, \
We prove $1 < 2$; \
We prove $1 < 2$: \
We prove $1 < 2$- \
We prove $1 < 2$– \
We prove $1 < 2$— \

--- linebreak-link paged ---
#link("https://example.com/(ab") \
#link("https://example.com/(ab)") \
#link("https://example.com/(paren)") \
#link("https://example.com/paren)") \
#link("https://hi.com/%%%%%%%%abcdef") \

--- linebreak-link-ip-host paged ---
// Ensure that the line segmenter works with unusual links.
//
// Initially, all the following cases require Typst to patch. However, by
// Unicode 18.0, the UAX #14 algorithm covers all cases except `a+cool.scheme`.
// Other cases are still kept to prevent further issues.

#set page(width: 100pt)
#set par(justify: true)

#let link-padding = "lorem_ipsum_dolor_sit_amet"
#let links = (
  // Links with IP hosts use the same URL line-breaking behavior.
  "http://127.0.0.1:8080/" + link-padding,
  // Unusual schemes and domains starting with a number are the same.
  "HtTpS://1example.com/" + link-padding,
  // URL schemes can be split into multiple line.
  "this-is-a+cool.scheme://a.com/" + link-padding,
)

#links.map(link).join(linebreak())

// This case should not really happen in practice, but it works.
Ähm#link("http://127.0.0.1:8080/" + link-padding)

--- linebreak-link-justify paged ---
#set page(width: 240pt)
#set par(justify: true)

Here's a link https://url.com/data/extern12840%data_urlenc and then there are more
links #link("www.url.com/data/extern12840%data_urlenc") in my text of links
http://mydataurl/hash/12098541029831025981024980124124214/incremental/progress%linkdata_information_setup_my_link_just_never_stops_going/on?query=false

--- linebreak-link-end paged ---
// Ensure that there's no unconditional break at the end of a link.
#set page(width: 180pt, height: auto, margin: auto)
#set text(11pt)

For info see #link("https://myhost.tld").

--- issue-2105-linebreak-tofu paged ---
// Ensure that leading whitespace characters do not affect font fallback.
#set text(fallback: true)
#linebreak()中文

--- issue-3082-chinese-punctuation paged ---
// Ensure that `）` and `，` stay on the same line.
// In this test, the punctuation marks should use TC glyphs with GB-style adjustments.
#set text(font: "Noto Serif CJK TC", lang: "zh")
#set page(width: 230pt)

課有手冬，朱得過已誰卜服見以大您即乙太邊良，因且行肉因和拉幸，念姐遠米巴急（abc0），松黃貫誰。

--- issue-80-emoji-linebreak paged ---
// Test that there are no linebreaks in composite emoji (issue #80).
#set page(width: 50pt, height: auto)
#h(99%) 🏳️‍🌈
🏳️‍🌈

--- issue-hyphenate-in-link paged ---
#set par(justify: true)

// The `linebreak()` function accidentally generated out-of-order breakpoints
// for links because it now splits on word boundaries. We avoid the link markup
// syntax because it's show rule interferes.
#"http://creativecommons.org/licenses/by-nc-sa/4.0/"

--- issue-4468-linebreak-thai paged ---
// In this bug, empty-range glyphs at line break boundaries could be duplicated.
// This happens for Thai specifically because it has both
// - line break opportunities
// - shaping that results in multiple glyphs in the same cluster
#set text(font: "Noto Sans Thai")
#h(85pt) งบิก

--- issue-5235-linebreak-optimized-without-justify paged ---
#set page(width: 207pt, margin: 15pt)
#set text(11pt)

#set par(linebreaks: "simple")
Some texts feature many longer
words. Those are often exceedingly
challenging to break in a visually
pleasing way.

#set par(linebreaks: "optimized")
Some texts feature many longer
words. Those are often exceedingly
challenging to break in a visually
pleasing way.

--- issue-5489-matrix-stray-linebreak paged ---
#table(
  columns: (70pt,) * 1,
  align: horizon + center,
  stroke: 0.6pt,
  [$mat(2241/2210,-71/1105;-71/1105,147/1105)$],
)

--- linebreak-default-ignorables paged ---
#set text(font: "Noto Sans Math")
\u{2295}\u{FE00} vs \u{2295}\u{FE00}

--- issue-1920-linebreak-guillemets paged ---
// In languages like French and German, manually added spaces before and after
// guillemets should not be breakable.
#set page(width: 125pt)

#set text(lang: "fr")
Les principales « guillemets ».\
Et les autres ‹ guillemets › en français & suisse romande.

#set text(lang: "de")
Alternative »Anführungszeichen« in DE & AT.

--- issue-8193-linebreak-em-space-hebrew paged ---
#set page(width: 120pt)
#set text(lang: "he", font: "Noto Serif Hebrew")

#let example = [עִבְרִית היא שפה שמית, ממשפחת השפות האפרו-אסייתיות, הידועה כשפתם של היהודים ושל השומרונים.]

#example

// Em spaces in Hebrew texts should not prevent line breaks.
#show " ": sym.space.quad
#example
