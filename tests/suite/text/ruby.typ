// Test ruby annotations.

--- ruby-group paged ---
// The narrower of base and annotation is spread out with the 1:2:1 rule.
#set text(font: "Noto Serif CJK JP", lang: "ja")
#ruby[漢字][かんじ]を読む。\
#ruby[東京][とうきょう]へ行く。

--- ruby-mono paged ---
// A line may break between the segments of mono ruby, but not within group
// ruby.
#set page(width: 66pt)
#set text(font: "Noto Serif CJK JP", lang: "ja")
これは#ruby(("東", "京", "都"), ("とう", "きょう", "と"))です。

これは#ruby[東京都][とうきょうと]です。

--- ruby-wider-than-base paged ---
// A single base character and Latin text are centered instead.
#set text(font: ("Libertinus Serif", "Noto Serif CJK SC"), lang: "zh")
#ruby[字][zì] #ruby[汉][hàn] \
#ruby[ruby][annotation] text

--- ruby-line-start-end paged ---
// Annotations wider than their base stay within the line at its start and end.
#set page(width: 70pt)
#set text(font: "Noto Serif CJK JP", lang: "ja")
#set par(justify: true)
あいう#ruby[京][きょう]#ruby[都][みやこ]えおかきくけこ

--- ruby-position-bottom paged ---
#set text(font: "Noto Serif CJK SC", lang: "zh")
#ruby(position: bottom)[汉字][hànzì]与#ruby(position: bottom, ("汉", "字"), ("hàn", "zì"))

--- ruby-size paged ---
#set text(font: "Noto Serif CJK JP", lang: "ja")
#ruby(size: 0.3em)[漢字][かんじ]
#ruby(size: 0.6em)[漢字][かんじ]
#set ruby(size: 6pt)
#ruby[漢字][かんじ]

--- ruby-show-rule paged ---
// Show rules see the fields and can restyle the annotation.
#set text(font: "Noto Serif CJK JP", lang: "ja")
#show ruby: it => {
  set text(fill: blue)
  it
}
#ruby[漢字][かんじ]

--- ruby-fields eval ---
#test(ruby[漢字][かんじ].base, [漢字])
#test(ruby[漢字][かんじ].annotation, [かんじ])
#test(ruby(("東", "京"), ("とう", "きょう")).base, ([東], [京]))
#test(ruby(position: bottom)[a][b].position, bottom)

--- ruby-html html ---
#ruby[漢字][かんじ]
#ruby(("東", "京"), ("とう", "きょう"))
#ruby(position: bottom, size: 0.4em)[汉字][hànzì]

--- ruby-segment-count-mismatch paged empty ---
// Error: 2-30 base has 2 segments, but annotation has 1
// Hint: 2-30 mono ruby needs one annotation per base segment
#ruby(("東", "京"), ("とうきょう",))

--- ruby-mixed-forms paged empty ---
// Error: 2-25 base and annotation must both be content or both be arrays
// Hint: 2-25 use arrays for mono ruby and content for group ruby
#ruby(("東", "京"))[とうきょう]

--- ruby-position-invalid eval ---
// Error: 17-22 expected `top` or `bottom`, found right
#ruby(position: right)[a][b]
