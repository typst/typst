# typstyle-core

The pretty printer behind `typst fmt`. It is a copy of the `typstyle-core`
crate from [typstyle] 0.15.3, licensed under Apache-2.0 like this repository.

It lives here because the published crate parses with an older `typst-syntax`
and does not know this fork's syntax. Changes to the upstream source:

- Ported to this repository's `typst-syntax`: split space kinds, math letters,
  symbols, numbers, and delimiters, and fallible integer literals.
- Formats `match` expressions, or-patterns, typed patterns, `is` type hints on
  parameters, and the `is`, `is not`, and `|` operators (`pretty/code_match.rs`).
- Fixes found by formatting the test suite: `not in` and `is not` keep their
  `not`, math arguments keep their spaces (they are content for callees that
  are not functions, and a space after `\` keeps it from escaping `)`), empty
  arguments in multi-line matrices no longer add blank lines, `: ()` imports
  keep their parentheses, and content blocks whose list items follow a comment
  on the same line are left as they are, since the marker column decides
  nesting.
- Dropped the benchmarks.

`tests/suite_roundtrip.rs` formats every test of the Typst test suite and
checks that the output parses, has the same syntax tree, and is stable.
`cargo testit --fmt` renders the formatted tests against the unchanged
reference images.

[typstyle]: https://github.com/typstyle-rs/typstyle
