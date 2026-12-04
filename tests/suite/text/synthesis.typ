--- text-synthesis-default paged empty ---
#context test(text.synthesis, none)
#set text(synthesis: ("style", "weight"))
#context test(text.synthesis, ("weight", "style"))
#set text(synthesis: ())
#context test(text.synthesis, none)

--- text-synthesis-invalid eval ---
// Error: 22-37 expected "weight" or "style"
#set text(synthesis: ("small-caps",))

--- text-synthesis-off paged ---
// Without synthesis, a single-style font ignores weight and style.
#set text(font: "PT Sans")
Regular *Bold* _Italic_ *_Both_*

--- text-synthesis-latin paged ---
#set text(font: "PT Sans", synthesis: ("weight", "style"))
Regular *Bold* _Italic_ *_Both_*

--- text-synthesis-cjk paged ---
#set text(font: "Noto Serif CJK JP", synthesis: ("weight", "style"))
普通 *加粗* _斜体_ *_两者_*

--- text-synthesis-only-weight paged ---
#set text(font: "PT Sans", synthesis: ("weight",))
*Bold* _Upright_

--- text-synthesis-only-style paged ---
#set text(font: "PT Sans", synthesis: ("style",))
*Regular* _Italic_

--- text-synthesis-real-faces paged ---
// Fonts with real bold and italic faces are not synthesized.
#set text(font: "Libertinus Serif", synthesis: ("weight", "style"))
Regular *Bold* _Italic_

--- text-synthesis-mixed-fonts paged ---
// Only the fallback font that lacks the style is slanted.
#set text(font: ("Libertinus Serif", "Noto Serif CJK JP"))
#set text(synthesis: ("weight", "style"))
_Italic 斜体_ *Bold 加粗*

--- text-synthesis-variable paged ---
// Variable font axes win over synthesis, so `ital: 0` stays upright.
#set text(font: "Mona Sans", synthesis: ("weight", "style"))
_Italic_ #text(variations: (ital: 0))[_Upright_] *Bold*

--- text-synthesis-stroke-and-deco paged ---
// Synthesized bold thickens the user's stroke and decorations stay upright.
#set text(font: "PT Sans", synthesis: ("weight", "style"))
#text(stroke: 0.3pt + red)[*Bold*] #underline[_Slanted_] #text(fill: blue)[*_Blue_*]
