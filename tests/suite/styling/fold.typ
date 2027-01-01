--- fold-vec-order-text-features paged ---
// Test fold order of vectors.
#set text(features: (liga: 1))
#set text(features: (liga: 0))
fi

--- fold-vec-order-text-decos paged ---
#underline(stroke: aqua + 4pt)[
  #underline[Hello]
]

#set underline(background: true)

#underline(stroke: aqua + 4pt)[
  #underline[Hello]
]


--- fold-vec-order-text-decos-multi-par paged ---
abc #underline(stroke: aqua + 4pt)[def
ghi #underline[jkl
mno] pq]

#set underline(background: true)

abc #underline(stroke: aqua + 4pt)[def
ghi #underline[jkl
mno] pq]

--- fold-vec-order-meta paged ---
#let c = counter("mycounter")
#c.update(1)

#context [
  #c.update(2)
  #c.get() \
  Second: #context c.get()
]
