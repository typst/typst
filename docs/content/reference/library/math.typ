#import "../../../components/index.typ": docs-category, example, scope

#let math-definitions = dictionary(math)
#let math-items(..keys) = {
  keys.pos().map(k => (k, math-definitions.at(k))).to-dict()
}

#show: docs-category.with(
  title: "Math",
  description: "Documentation for math mode and the `math` module, which together enable high-quality math typesetting.",
  category: "math",
  scope: scope(std, "math"),
  groups: (
    (
      name: "variants",
      title: "Variants",
      definitions: math-items("serif", "sans", "frak", "mono", "bb", "cal", "scr"),
      description: "Documentation for functions which allow switching to alternative math typefaces.",
      docs: [
        Alternate typefaces within formulas.

        These functions are distinct from the @text function because math fonts contain multiple variants of each letter.

        These functions can be composed with @math:styles[math style functions]. The following shows all possible variants and styles for the default math font.

        ```preview
        #set page(height: auto, width: auto, margin: 1em)

        #let fmt(variant) = {
          let grid = grid.with(gutter: 0.5em)

          let body = $variant(e^(i X))$
          let matrix = if variant == math.mono {
            $body$
          } else if variant in (math.frak, math.cal, math.scr) {
            $italic(body) thick bold(italic(body))$
          } else if variant == math.bb {
            grid(columns: 1, $italic(body)$, $upright(body)$)
          } else {
            grid(
              columns: 2,
              $italic(body)$, $bold(italic(body))$,
              $upright(body)$, $bold(upright(body))$,
            )
          }

          ([#variant], matrix)
        }

        #set align(horizon)
        #table(
          columns: 6,
          stroke: (x, y) => if calc.even(x) { (right: 0.5pt + gray) },
          align: (right, left),
          inset: (x: 0.25em, y: 0.25em),
          row-gutter: (0.5em, 1em),
          column-gutter: (0em, 2.5em) * 3,

          ..fmt(math.serif).map(table.cell.with(rowspan: 2)),
          ..fmt(math.cal),
          ..fmt(math.frak).map(table.cell.with(rowspan: 2)),
          ..fmt(math.scr),

          ..fmt(math.sans), ..fmt(math.bb), ..fmt(math.mono),
        )
        ```
      ],
    ),
    (
      name: "styles",
      title: "Styles",
      definitions: math-items("upright", "italic", "bold"),
      description: "Documentation for functions which allow switching to alternative math letterforms.",
      docs: [
        Alternate letterforms within formulas.

        These functions are distinct from the @text function because math fonts contain multiple styles of each letter.

        As shown below, the @math.bold[`bold`] function can be used together with @math.italic[`italic`] or @math.upright[`upright`]. You may also use @math:variants[math variant functions] for alternative typefaces.

        ```preview
        #set page(height: auto, width: auto)
        #table(
          columns: 3,
          stroke: none,
          align: (right, center, center),

          table.hline(y: 1, stroke: 0.5pt + gray),
          table.vline(x: 1, stroke: 0.5pt + gray),

          [], [], [*bold*],
          ..for row in range(2) {
            let header = ([_italic_], [upright]).at(row)
            let body = ($e^(i X)$, $upright(e^(i X))$).at(row)
            (header, $body$, $bold(body)$)
          },
        )
        ```
      ],
    ),
    (
      name: "sizes",
      title: "Sizes",
      definitions: math-items("display", "inline", "script", "sscript"),
      description: "Documentation for functions which allow switching to alternative math text sizes.",
      docs: [
        Forced size styles for expressions within formulas.

        These functions allow manual configuration of the size of equation elements to make them look as in a display/inline equation or as if used in a root or sub/superscripts.
      ],
    ),
    (
      name: "underover",
      title: "Under/Over",
      definitions: math-items(
        "underline",
        "overline",
        "underbrace",
        "overbrace",
        "underbracket",
        "overbracket",
        "underparen",
        "overparen",
        "undershell",
        "overshell",
      ),
      description: "Documentation for functions that add delimiters above or below parts of an equation.",
      docs: [
        Delimiters above or below parts of an equation.

        The braces and brackets further allow you to add an optional annotation below or above themselves.

        These functions are intended specifically for adding delimiters. If you want to place two arbitrary parts of an equation over or under one another, without delimiters, use the @math.attach[`attach`] function instead.
      ],
    ),
    (
      name: "roots",
      title: "Roots",
      definitions: math-items("root", "sqrt"),
      description: "Documentation for functions that typeset mathematical roots.",
      docs: [
        Square and non-square roots.

        = Example <example>
        ```example
        $ sqrt(3 - 2 sqrt(2)) = sqrt(2) - 1 $
        $ root(3, x) $
        ```
      ],
    ),
    (
      name: "attach",
      title: "Attach",
      definitions: math-items("attach", "scripts", "limits"),
      description: "Documentation for functions that allows to precisely attach sub-, superscripts, and limits to parts of an equation.",
      docs: [
        Subscript, superscripts, and limits.

        Attachments can be displayed either as sub/superscripts, or limits. Typst automatically decides which is more suitable depending on the base, but you can also control this manually with the `scripts` and `limits` functions.

        If you want the base to stretch to fit long top and bottom attachments (for example, an arrow with text above it), use the @math.stretch[`stretch`] function.

        = Example <example>
        ```example
        $ sum_(i=0)^n a_i = 2^(1+i) $
        ```

        = Syntax <syntax>
        This function also has dedicated syntax for attachments after the base: Use the underscore (`_`) to indicate a subscript i.e. bottom attachment and the hat (`^`) to indicate a superscript i.e. top attachment.
      ],
    ),
    (
      name: "lr",
      title: "Left/Right",
      definitions: math-items("lr", "mid", "abs", "norm", "floor", "ceil", "round"),
      description: "Documentation for functions that enable typesetting of matched, potentially scaled, delimiters.",
      docs: [
        Delimiter matching.

        The `lr` function allows you to match two delimiters and scale them with the content they contain. While this also happens automatically for delimiters that match syntactically, `lr` allows you to match two arbitrary delimiters and control their size exactly. Apart from the `lr` function, Typst provides a few more functions that create delimiter pairings for absolute, ceiled, and floored values as well as norms.

        To prevent a delimiter from being matched by Typst, and thus auto-scaled, escape it with a backslash. To instead disable auto-scaling completely, use `{set math.lr(size: 1em)}`.

        = Example <example>
        ```example
        $ [a, b/2] $
        $ lr(]sum_(x=1)^n], size: #50%) x $
        $ abs((x + y) / 2) $
        $ \{ (x / y) \} $
        #set math.lr(size: 1em)
        $ { (a / b), a, b in (0; 1/2] } $
        ```
      ],
    ),
    (
      name: "spaces",
      title: "Spaces",
      definitions: math-items("thin", "med", "thick", "quad", "wide"),
      description: "Documentation for math spaces.",
      docs: [
        Predefined mathematical spaces of various widths.
      ],
    ),
  ),
)

Typst has special @reference:syntax:math[syntax] and library functions to typeset mathematical formulas. Math formulas can be displayed inline with text or as separate blocks. They will be typeset into their own block if they start and end with at least one space (e.g. `[$ x^2 $]`).

= Variables <variables>
In math, single letters are always displayed as is. Multiple letters, however, are interpreted as variables and functions. To display multiple letters verbatim, you can place them into quotes and to access single letter variables, you can use the @reference:scripting:expressions[hash syntax].

```example
$ A = pi r^2 $
$ "area" = pi dot "radius"^2 $
$ cal(A) :=
    { x in RR | x "is natural" } $
#let x = 5
$ #x < 17 $
```

= Symbols <symbols>
Math mode makes a wide selection of @sym[symbols] like `pi`, `dot`, or `RR` available. Many mathematical symbols are available in different variants. You can select between different variants by applying @symbol[modifiers] to the symbol. Typst further recognizes a number of shorthand sequences like `=>` that approximate a symbol. When such a shorthand exists, the symbol's documentation lists it.

```example
$ x < y => x gt.eq.not y $
```

= Line Breaks <line-breaks>
Formulas can also contain line breaks. Each line can contain one or multiple _alignment points_ (`&`) which are then aligned.

```example
$ sum_(k=0)^n k
    &= 1 + ... + n \
    &= (n(n+1)) / 2 $
```

= Function calls <function-calls>
Math mode supports special function calls without the hash prefix. In these "math calls", the argument list works a little differently than in code:

- Within them, Typst is still in "math mode". Thus, you can write math directly into them, but need to use hash syntax to pass code expressions (except for strings, which are available in the math syntax).
- They support positional and named arguments, as well as argument spreading, but don't support trailing content blocks.
- They provide additional syntax for 2-dimensional argument lists. The semicolon (`;`) merges preceding arguments separated by commas into an array argument.

```example
$ frac(a^2, 2) $
$ vec(1, 2, delim: "[") $
$ mat(1, 2; 3, 4) $
$ mat(..#range(1, 5).chunks(2)) $
$ lim_x =
    op("lim", limits: #true)_x $
```

To write a verbatim comma or semicolon in a math call, escape it with a backslash. The colon on the other hand is only recognized in a special way if directly preceded by an identifier, so to display it verbatim in those cases, you can just insert a space before it.

Functions calls preceded by a hash are normal code function calls and not affected by these rules.

= Alignment <alignment>
When equations include multiple _alignment points_ (`&`), this creates blocks of alternatingly right- and left-aligned columns. In the example below, the expression `(3x + y) / 7` is right-aligned and `= 9` is left-aligned. The word "given" is also left-aligned because `&&` creates two alignment points in a row, alternating the alignment twice. `& &` and `&&` behave exactly the same way. Meanwhile, "multiply by 7" is right-aligned because just one `&` precedes it. Each alignment point simply alternates between right-aligned/left-aligned.

```example
$ (3x + y) / 7 &= 9 && "given" \
  3x + y &= 63 & "multiply by 7" \
  3x &= 63 - y && "subtract y" \
  x &= 21 - y/3 & "divide by 3" $
```

= Math fonts <math-fonts>
The default math font is `New Computer Modern Math`. As demonstrated below, you can tweak it with @reference:styling:show-rules[show-set rules]. The rule's selector can be the general `{math.equation}`, specific @math:symbols[symbols] and texts, or @math:function-calls[math functions] like `{math.op}`.

#example(
  title: "Change the overall math font",
  open: true,
  ```
  #show math.equation: set text(font: "Pennstander Math")
  $ sum_(i in NN) 1 + i $
  ```
)

#example(
  title: "Change the font for a specific character",
  open: true,
  ```
  #show math.equation: it => {
    show "{": set text(font: "STIX Two Math", fill: maroon)
    it
  }
  $ f(x, y) := cases(0 "if" x < 0, x "otherwise") $
  ```
)

As in the regular text layout, the @text.font[`font`] parameter also accepts a priority list of font family descriptors. In the example below, the font `Noto Sans Math` covers capital serif italic letters, and the default font `New Computer Modern Math` covers the others. The letters `𝐴` and `𝑍` in the @regex are #link("https://en.wikipedia.org/wiki/Mathematical_Alphanumeric_Symbols")[mathematical alphanumeric symbols] defined in the Unicode standard, instead of the regular `A` and `Z` in ASCII. Besides, some characters do not belong to this Unicode block for historic reasons, making it harder to match other ranges. For example, `{regex("[𝑎-𝑧]")}` does not match `ℎ` and the dotless `𝚤` and `𝚥`.

#example(
  title: "Change the font for a range of characters",
  open: true,
  ```
  #show math.equation: set text(font: (
    (name: "Noto Sans Math", covers: regex("[𝐴-𝑍]")),
    "New Computer Modern Math",
  ))
  $ 2A + B = C. $
  ```
)

In addition to @text.font[`font`], the rule can also change OpenType @text.features[features] including @text.stylistic-set[stylistic sets] and character variants.

#example(
  title: "Configure OpenType features",
  open: true,
  ```
  #show math.equation: set text(
    // Prefer upright integrals (ss02) and small capitals (ss05)
    stylistic-set: (2, 5),
    // Use a slashed zero for ∅, replacing the default slashed circle
    features: ("cv02",),
  )
  // These features are defined by New Computer Modern Math.
  // Other fonts may not support them or map them to different features.

  $ integral f dif x, a inter bb(N) = nothing. $
  ```
)

Note that typesetting maths involves complex positioning and spacing, requiring a specially designed #link("https://learn.microsoft.com/typography/opentype/spec/math")[OpenType math font]. Typst will take the first font without any @text.font[`covers`] as the base font, and extract typographic metrics for maths from it. If you have to use non-math fonts for certain glyphs, specify a coverage to tell Typst to select the base from other fonts.

```example
>>> #set page(width: auto)
#show math.equation: set text(font: (
  (name: "Noto Serif CJK SC", covers: regex("[–—‘’“”‥‧⸺]")),
  "New Computer Modern Math",
  "Noto Serif CJK SC",
))
$
  (a_1, ..., a_n) star b = b' star (a_n, ..., a_1).
  quad "（“乘法”交换律）"
$
```

= Math module <math-module>
All math functions are part of the `math` @reference:scripting:modules[module], which is available by default in equations. Outside of equations, they can be accessed with the `math.` prefix.

= Accessibility <accessibility>
To make math accessible, you must provide alternative descriptions of equations in natural language using the @math.equation.alt[`alt` parameter of `math.equation`]. For more information, see the @guides:accessibility:textual-representations[Textual Representations section of the Accessibility Guide].

```example
#math.equation(
  alt: "d S equals delta q divided by T",
  block: true,
  $ dif S = (delta q) / T $,
)
```

In the future, Typst will automatically make equations without alternative descriptions accessible in HTML and PDF 2.0 export.
