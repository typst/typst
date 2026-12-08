--- playground paged ---
#set underline(stroke: red)
#underline[
  Hello world! Some $x + y$ and $display(sum_(k = 1)^n b i g = a_n)$ stuff \
  is real! $x + y$, $a_n$
]

#underline[
  good
  #box(baseline: 0.5em)[good]
  #box(move(dy: 0.5em)[good])
  #box(rotate(-30deg)[good])
  #box(scale(200%, reflow: true)[good])
]

abc #strike[abc #underline[first paragraph

second paragraph contents] ended1] ended2

okay, now check #underline[this underline out gggg]. Also check out this #strike[strikethrough]!!!

#v(1em)

#strike[
  Hello world! Some $x + y$ and $display(sum_(k = 1)^n b i g = a_n)$ stuff \
  is real! $x + y$, $a_n$
]

#v(1em)

#overline[
  Hello world! Some $x + y$ and $display(sum_(k = 1)^n b i g = a_n)$ stuff \
  is real! $x + y$, $a_n$
]
