// Test text decorations.

--- underline-overline-strike paged ---
#let red = rgb("fc0030")

// Basic strikethrough.
#strike[Statements dreamt up by the utterly deranged.]

// Move underline down.
#underline(offset: 5pt)[Further below.]

// Different color.
#underline(stroke: red, evade: false)[Critical information is conveyed here.]

// Inherits font color.
#text(fill: red, underline[Change with the wind.])

// Both over- and underline.
#overline(underline[Running amongst the wolves.])

--- underline-evade-transforms paged ---
#underline(stroke: red)[
  good
  #box(baseline: 0.5em)[good]
  #box(move(dy: 0.5em)[good])
  #box(rotate(-30deg)[good])
  #box(scale(200%, reflow: true)[good])
  #box(scale(x: -100%, reflow: true)[good])
  #box(skew(ax: 30deg, ay: 30deg, reflow: true)[good])
]

--- overline-evade-transforms paged ---
#overline(stroke: blue)[
  good
  #box(baseline: 0.5em)[good]
  // #box(move(dy: 0.5em)[good])
  #box(rotate(-30deg)[good]) \
  #box(scale(200%, reflow: true)[d])
  g

  #box(baseline: -0.5em)[ggg]
  #box(scale(x: -100%, y: 150%, reflow: true)[good])
  #box(skew(ax: 30deg, ay: 30deg, reflow: true)[good])
]

--- overline-d-intersection paged ---
// For some reason, kurbo returns a duplicate intersection here, which can cause
// bugs.
#overline(stroke: red, evade: true)[
  #box(scale(200%, reflow: true)[d])
]

--- strike-with paged ---
#let redact = strike.with(stroke: 10pt, extent: 0.05em)
#let highlight-custom = strike.with(stroke: 10pt + rgb("abcdef88"), extent: 0.05em)

// Abuse thickness and transparency for redacting and highlighting stuff.
Sometimes, we work #redact[in secret].
There might be #highlight-custom[redacted] things.

--- underline-stroke-folding paged ---
// Test stroke folding.
#set underline(stroke: 2pt, offset: 2pt)
#underline(text(red, [DANGER!]))

--- underline-background paged ---
// Test underline background
#set underline(background: true, stroke: (thickness: 0.5em, paint: red, cap: "round"))
#underline[This is in the background]

--- overline-background paged ---
// Test overline background
#set overline(background: true, stroke: (thickness: 0.5em, paint: red, cap: "round"))
#overline[This is in the background]

--- strike-background paged ---
// Test strike background
#set strike(background: true, stroke: 5pt + red)
#strike[This is in the background]

--- underline-rtl-dir paged ---
start

#set underline(stroke: red)
unlined abcdef #underline[lined $display(sum_(k = 1)^n b i g = a_n)$ aggh]

start

#set underline(stroke: red)
#set text(dir: rtl)
unlined abcdef #underline[lined $display(sum_(k = 1)^n b i g = a_n)$ aggh]

--- underline-rtl-script paged ---
יהדות סופיה היא קהילה יהודית שמתקיימת בעיר #text(red)[סופיה בירת בולגריה, מראשית המאה ה-14 ועד ימינו. בשלהי 1939 הגיעה הקהילה לשיא גודלה, מנתה 26,092 נפשות והייתה הגדולה] והמרכזית מקרב קהילות יהדות בולגריה.

#show underline: set text(red)

יהדות סופיה היא קהילה יהודית שמתקיימת בעיר #underline[סופיה בירת בולגריה, מראשית המאה ה-14 ועד ימינו. בשלהי 1939 הגיעה הקהילה לשיא גודלה, מנתה 26,092 נפשות והייתה הגדולה] והמרכזית מקרב קהילות יהדות בולגריה.

--- underline-style-change-multi-par paged ---
abc #underline[normal

#set text(red)
red red red]

--- underline-evade-shape paged ---
#underline[
  abc #box(baseline: 2.5pt, square(fill: red, width: 5pt))
  def #box(baseline: 2.5pt, circle(fill: none, radius: 5pt))
  egi #box(baseline: 2.5pt,
    curve(
      fill: blue.lighten(80%),
      stroke: blue,
      curve.move((0pt, 5pt)),
      curve.line((10pt, 5pt)),
      curve.cubic(none, (9pt, 0pt), (5pt, 0pt)),
      curve.close(),
    )
  )
  jkl
]

#underline[
  abc #box(baseline: 2.5pt, line(start: (0pt, 0pt), end: (0pt, 5pt)))
  egi #h(2em) #box(baseline: 2.5pt,
    curve(
      stroke: purple + 0.5pt,
      curve.move((-4pt, 5pt)),
      curve.line((2pt, 0pt)),
      curve.line((2.5pt, 0pt)),
      curve.line((4.5pt, 5pt)),
      curve.line((7pt, 5pt)),
      curve.line((9pt, 0pt)),
    )
  )
  jkl
]

--- underline-evade-shape-transform paged ---
#underline[
  abc #box(baseline: 2.5pt, rotate(45deg, square(fill: red, width: 5pt)))
  def #box(baseline: 2.5pt, skew(ax: 30deg, ay: 30deg, circle(fill: none, radius: 5pt)))
  ghi #box(baseline: 2.5pt,
    scale(y: 200%, curve(
      fill: blue.lighten(80%),
      stroke: blue,
      curve.move((0pt, 5pt)),
      curve.line((10pt, 5pt)),
      curve.cubic(none, (9pt, 0pt), (5pt, 0pt)),
      curve.close(),
    ))
  )
  jkl
]

#underline[
  abc #box(baseline: 2.5pt, rotate(45deg, reflow: true, square(fill: red, width: 5pt)))
  def #box(baseline: 4pt, skew(ax: 30deg, ay: 30deg, reflow: true, circle(fill: none, radius: 5pt)))
  ghi #box(baseline: 2.5pt,
    scale(y: 200%, curve(
      fill: blue.lighten(80%),
      stroke: blue,
      curve.move((0pt, 5pt)),
      curve.line((10pt, 5pt)),
      curve.cubic(none, (9pt, 0pt), (5pt, 0pt)),
      curve.close(),
    ))
  )
  jkl
]

--- underline-nested-shapes paged ---

#let weird-curve = {
  place(center + horizon, square(fill: red, width: 5pt))
  place(center + horizon, square(fill: none, width: 7pt))
}

#underline[aaa #box(width: 9pt, weird-curve) bbb]

--- underline-evade-image-transform paged ---
#underline[
  abc #box(baseline: 2.5pt, rotate(45deg, reflow: true, image("/assets/images/rhino.png", height: 5pt)))
  def #box(baseline: 4pt, skew(ax: 30deg, ay: 30deg, reflow: true, image("/assets/images/rhino.png", height: 5pt)))
  ghi #box(baseline: 2.5pt, scale(x: 200%, reflow: true, image("/assets/images/rhino.png", height: 5pt)))
  jkl
]

--- underline-evade-image paged ---
#underline[abc #box(baseline: 2.5pt, image("/assets/images/rhino.png", height: 5pt)) def]

--- underline-extent-on-text paged ---
#set underline(extent: 2em, evade: false, stroke: red + 2pt)
#underline[abc ghi] ghi \
#highlight[ghi] #underline(background: true)[ghi]

--- highlight paged ---
// Test highlight.
This is the built-in #highlight[highlight with default color].
We can also specify a customized value
#highlight(fill: green.lighten(80%))[to highlight].

--- highlight-bounds paged ---
// Test default highlight bounds.
#highlight[ace],
#highlight[base],
#highlight[super],
#highlight[phone #sym.integral]

--- highlight-edges paged ---
// Test a tighter highlight.
#set highlight(top-edge: "x-height", bottom-edge: "baseline")
#highlight[ace],
#highlight[base],
#highlight[super],
#highlight[phone #sym.integral]

--- highlight-edges-bounds paged ---
// Test a bounds highlight.
#set highlight(top-edge: "bounds", bottom-edge: "bounds")
#highlight[abc]
#highlight[abc #sym.integral]

--- highlight-radius paged ---
// Test highlight radius
#highlight(radius: 3pt)[abc],
#highlight(radius: 1em)[#lorem(5)]

--- highlight-stroke paged ---
// Test highlight stroke
#highlight(stroke: 2pt + blue)[abc]
#highlight(stroke: (top: blue, left: red, bottom: green, right: orange))[abc]
#highlight(stroke: 1pt, radius: 3pt)[#lorem(5)]

--- highlight-edges-bounds-big paged ---
#highlight[#text(2em)[big] small]

#set highlight(top-edge: "bounds", bottom-edge: "bounds")
#highlight[#text(2em)[big] small]

--- deco-hide paged ---
#hide(underline[abc])
#hide(overline[abc])
#hide(strike[abc])
#hide(highlight[abc])

--- html-deco html ---
#strike[Struck]
#highlight[Highlighted]
#underline[Underlined]
#overline[Overlined]

#(strike, highlight, underline, overline).fold([Mixed], (it, f) => f(it))

--- issue-6112-underline-evade-with-extent paged ---
#underline()[*jojo gigi $D_3$ abc*]

#underline(extent: 20cm)[*jojo gigi $D_3$ abc*]

#underline(extent: 20cm)[*jojo gigi abc*]

--- issue-5972-underline-under-italics paged ---
#set text(size: 32pt)
#set page(width: auto)
#underline(stroke: stroke(dash: "dotted"))[foo _bar_ baz _spam_ eggs]

--- issue-5766-nested-highlight paged ---
#highlight(fill:aqua)[ABC#highlight(fill:yellow)[DEF]GHI] \
#text(fill:aqua)[ABC#text(fill:yellow)[DEF]GHI]

--- issue-5324-highlight-with-languages paged ---
#set page(width: auto)
#let hl = highlight.with(stroke: red)
- #hl[package manager/some other text/here]
- #hl[package manager/менеджер пакетов/包管理器]

--- issue-3391-decos-sub-super paged ---
#set page(width: auto)
#highlight([My #sub[Hl]])
#highlight([My #super[Hl]])
#highlight(sub[My Hl])
#highlight(super[My Hl])
#sub(highlight[My Hl])
#super(highlight[My Hl])

#underline([My #sub[Hl]])
#underline([My #super[Hl]])
#underline(sub[My Hl])
#underline(super[My Hl])
#sub(underline[My Hl])
#super(underline[My Hl])

#strike([My #sub[Hl]])
#strike([My #super[Hl]])
#strike(sub[My Hl])
#strike(super[My Hl])
#sub(strike[My Hl])
#super(strike[My Hl])

#overline([My #sub[Hl]])
#overline([My #super[Hl]])
#overline(sub[My Hl])
#overline(super[My Hl])
#sub(overline[My Hl])
#super(overline[My Hl])

--- issue-1716-underline-spacing paged ---
Text or no text #underline(h(1fr) + text(fill: rgb(0, 0, 0, 0))[a])

--- issue-2200-deco-equation paged ---
The #highlight[$a_n = C_0 a_(n-1)$] \
The #underline[$a_n = C_0 a_(n-1)$] \
The #overline[$a_n = C_0 a_(n-1)$] \
The #strike[$a_n = C_0 a_(n-1)$] \

--- issue-8145-deco-font-change paged ---
#let test = [Hello, #text(size: 0.3em)[World!]]
#overline(test) \
#overline(offset: -0.76em, test)

--- issue-5717-underline-inside paged ---
// Test that line segments fully inside the glyph are not drawn.
#underline(stroke: 2pt + red, offset: -0.15pt)[a gggreat time]

--- issue-2939-highlight-extent-on-text paged ---
#highlight(extent: 1mm)[```py for lorem in ipsum```] \
Lorem #highlight(extent:5mm)[ipsum] dolor
