// Renders the documentation of a module, for paged and HTML export.
//
// Reads `docgen.model`, the module's documentation as a dictionary (see
// `model.rs`), and `docgen.module`, the module itself, whose definitions are in
// scope for examples.

#let model = docgen.model
#let scope = dictionary(docgen.module)
#let title = if model.name != "" { model.name } else { "Documentation" }

#set document(title: title)

#let accent = rgb("#239dad")
#let muted = luma(40%)
#let border = 0.5pt + luma(80%)

// Colors of type pills, by type name. Matches the categories of the official
// documentation.
#let type-colors = {
  let categories = (
    (rgb("#eff0f3"), ("none", "auto")),
    (rgb("#e7d9ff"), ("bool", "int", "float", "length", "angle", "ratio", "relative", "fraction", "decimal")),
    (rgb("#d1ffe2"), ("str", "symbol", "regex", "label", "selector", "location", "path")),
    (rgb("#a6ebe6"), ("content",)),
    (rgb("#fff1ba"), ("array", "dictionary", "arguments", "bytes", "version")),
    (rgb("#ffd0c9"), ("function", "type", "module")),
    (rgb("#cbe4ff"), ("color", "gradient", "stroke", "tiling", "datetime", "duration", "alignment", "direction")),
  )
  for (fill, names) in categories {
    for name in names { ((name): fill) }
  }
}

// Evaluates doc comment markup. Unlike examples, the markup does not see the
// module's definitions, so that math like `$sin(x)$` keeps its usual meaning.
#let markup(text) = if text != none {
  eval(text, mode: "markup")
}

// The anchor of an item's heading.
#let anchor(name) = label("item-" + name)

#let pill(name, web) = if web {
  html.span(class: "type", style: "background:" + type-colors.at(name, default: luma(94%)).to-hex(), name)
} else {
  box(
    fill: type-colors.at(name, default: luma(94%)),
    inset: (x: 0.35em),
    outset: (y: 0.3em),
    radius: 0.3em,
    text(0.85em, raw(name)),
  )
}

#let pills(names, web) = names.map(name => pill(name, web)).join(" ")

// The parameter as written in a signature: `..args`.
#let param-name(param) = {
  let name = if param.name == none { "_" } else { param.name }
  if param.variadic { ".." + name } else { name }
}

// The function's signature with types: `sinc(x: int | float) -> float`.
#let signature(item) = {
  let params = item.params.map(param => {
    let types = if param.types.len() > 0 { ": " + param.types.join(" | ") }
    param-name(param) + types
  })
  let returns = if item.returns.len() > 0 { " -> " + item.returns.join(" | ") }
  raw(block: true, lang: "typc", item.name + "(" + params.join(", ") + ")" + returns)
}

// A line of facts, like a parameter's name, types and default.
#let facts(parts, web) = if web {
  html.div(class: "facts", parts.join())
} else {
  block(above: 1.2em, below: 0.6em, parts.join(h(0.8em)))
}

// Indented documentation of a parameter.
#let indented(body, web) = if web {
  html.div(class: "indented", body)
} else {
  pad(left: 1em, body)
}

#let param-facts(param, web) = {
  let parts = (strong(raw(param-name(param))),)
  parts += param.types.map(name => pill(name, web))
  if param.required {
    parts.push(emph[required, positional])
  } else if param.variadic {
    parts.push(emph[variadic])
  } else if param.positional {
    parts.push(emph[positional])
  }
  if "default" in param {
    parts.push([Default: #raw(repr(param.default), lang: "typc")])
  }
  facts(parts, web)
}

#let item-section(item, web) = {
  [#heading(level: 1, raw(item.name))#anchor(item.name)]
  if item.kind == "function" {
    signature(item)
    markup(item.docs)
    if item.params.len() > 0 {
      heading(level: 2)[Parameters]
      for param in item.params {
        param-facts(param, web)
        if param.docs != none {
          indented(markup(param.docs), web)
        }
      }
    }
    if item.returns.len() > 0 {
      heading(level: 2)[Returns]
      pills(item.returns, web)
    }
  } else {
    let types = if item.types.len() > 0 { item.types } else { (str(type(item.value)),) }
    facts(types.map(name => pill(name, web)) + (raw(repr(item.value), lang: "typc"),), web)
    markup(item.docs)
  }
}

#let contents = {
  heading(level: 1, outlined: false)[Contents]
  list(..model.items.map(item => link(anchor(item.name), raw(item.name))))
}

#let body(web) = {
  std.title()
  markup(model.docs)
  if model.items.len() > 0 {
    contents
  }
  for item in model.items {
    item-section(item, web)
  }
}

#let stylesheet = ```css
body { font-family: system-ui, sans-serif; max-width: 52rem; margin: 2rem auto; padding: 0 1rem; line-height: 1.5; color: #19181f; }
h1 { color: #239dad; }
h2 { border-bottom: 1px solid #dcdcdc; padding-bottom: 0.2em; margin-top: 2.5em; }
.facts { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0.3em 0.8em; margin: 1.2em 0 0.4em; }
.indented { margin-left: 1em; }
.indented > p:first-child { margin-top: 0; }
code, pre { font-family: ui-monospace, monospace; font-size: 0.9em; }
pre { background: #f5f5f5; border-radius: 4px; padding: 0.6em 0.8em; overflow-x: auto; }
a { color: #1c7f8c; }
.type { font-family: ui-monospace, monospace; font-size: 0.85em; padding: 0.1em 0.4em; border-radius: 0.3em; }
.example { border: 1px solid #dcdcdc; border-radius: 4px; margin: 1em 0; }
.example pre { margin: 0; border-radius: 4px 4px 0 0; }
.example .preview { padding: 0.8em; border-top: 1px solid #dcdcdc; }
```.text

#show raw.where(lang: "example"): it => context {
  let code = raw(it.text, lang: "typ", block: true)
  let output = eval(it.text, mode: "markup", scope: scope)
  if target() == "html" {
    html.div(class: "example", {
      code
      html.div(class: "preview", html.frame(block(width: 300pt, output)))
    })
  } else {
    block(stroke: border, radius: 3pt, clip: true, width: 100%, stack(
      block(width: 100%, inset: 8pt, fill: luma(97%), code),
      line(length: 100%, stroke: border),
      block(width: 100%, inset: 8pt, output),
    ))
  }
}

#context if target() == "html" {
  html.html({
    html.head({
      html.meta(charset: "utf-8")
      html.meta(name: "viewport", content: "width=device-width, initial-scale=1")
      html.title(title)
      html.style(stylesheet)
    })
    html.body(body(true))
  })
} else {
  set page(numbering: "1", margin: 2.2cm)
  set text(size: 10.5pt)
  set heading(numbering: none)
  show std.title: set text(size: 24pt, fill: accent)
  show heading.where(level: 2): set text(size: 11.5pt)
  show heading.where(level: 1): set text(size: 15pt)
  show heading.where(level: 1): it => block(above: 2em, below: 1em, {
    it
    v(-0.6em)
    line(length: 100%, stroke: border)
  })
  show raw.where(block: true, lang: "typc"): set block(fill: luma(96%), inset: 8pt, radius: 3pt, width: 100%)
  body(false)
}
