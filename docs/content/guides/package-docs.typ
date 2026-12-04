#import "../../components/index.typ": docs-chapter

#show: docs-chapter.with(
  title: "Documenting Packages",
  route: "/guides/package-docs",
  description: "How to write doc comments for the functions of a package and generate a documentation page from them with `typst doc`.",
)

When you publish a package or share a template, its users need to know which functions it offers and which arguments those take. Doc comments let you write this down right next to the code. Editors show them when you hover over a function or argument, and `typst doc` turns them into a documentation page.

= Writing doc comments <writing>
A doc comment is a run of line comments with three slashes, directly before a definition. Its text is Typst markup, so you can use emphasis, math, lists and links as everywhere else. A blank line between the comment and the definition detaches it.

````typ
/// Computes the cardinal sine $sinc(x) = sin(x) / x$.
///
/// ```example
/// #sinc(0)
/// ```
/// -> float
#let sinc(
  /// The argument. -> int | float
  x,
) = if x == 0 { 1.0 } else { calc.sin(x) / x }
````

Each part of the comment has a meaning:

- *Description:* The text of the comment. Its first sentence is the summary that editors show on hover.
- *Return type:* A last line that starts with `->` names the type of the function's result. Join several types with `|`.
- *Parameters:* A doc comment directly before a parameter documents that parameter. A `->` at the end of its text names the types of values the parameter accepts. If the parameter has a @reference:scripting:type-hints[type hint], such as `scale is int | float: 1`, the hint names the types instead.
- *Examples:* A code block with the `example` language shows the code next to its result. Examples can use all definitions of the documented file.

The comment at the very start of a file, followed by a blank line, describes the file as a whole. Definitions whose names start with an underscore, like `_helper`, are private and left out of the documentation. Ordinary `//` comments are never part of it.

This syntax is compatible with the #link("https://typst.app/universe/package/tidy")[tidy] package, so packages that already use tidy do not need to change their comments.

= Generating documentation <generating>
Run `typst doc` on the entry point of your package to write a documentation page next to it:

```sh
typst doc lib.typ             # writes lib.html
typst doc lib.typ manual.pdf  # writes a PDF instead
```

The page lists every public definition with its signature, its parameters with their types and defaults, and the results of its examples.

Before writing anything, `typst doc` compiles all examples. If one fails, it reports the error at the line of the doc comment that holds the example and writes no output. To only check the examples, for instance in continuous integration, pass `--test`:

```sh
typst doc --test lib.typ
```
