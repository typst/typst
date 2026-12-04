// Test type hints, the `is` operator and unions with `|`.

--- is-type eval ---
#test(5 is int, true)
#test(5.0 is float, true)
#test("a" is str, true)
#test([a] is content, true)
#test(int is type, true)
#test(sym.arrow is symbol, true)
#test(sym.arrow is str, false)
#test(none is none, true)
#test(auto is none, false)

--- is-exact eval ---
// The operator doesn't convert like a type hint does.
#test(5 is float, false)
#test("a" is content, false)
#test(none is content, false)
#test(1pt is relative, false)

--- is-not eval ---
#test(5 is not int, false)
#test(5 is not str, true)
#test(none is not none, false)
#test("a" is not int | none, true)

--- is-precedence eval ---
#test(1 + 1 is int, true)
#test(1 is int and "a" is str, true)
#test(not 1 is str, true)
#test(5 is int | none, true)
#test(none is int | none, true)
#test("a" is int | none, false)

--- is-literal eval ---
#test("left" is "left" | "right", true)
#test("up" is "left" | "right", false)
#test(0 is 0 | 1, true)
#test(1.0 is 1, true)
#test(auto is auto, true)

--- is-element eval ---
#test(heading[A] is heading, true)
#test(heading[A] is content, true)
#test(strong[A] is heading, false)
#test("A" is heading, false)
#test(heading(level: 2)[A] is heading.where(level: 2), true)
#test(heading[A] is heading.where(level: 2), false)
#test(strong[A] is heading | strong, true)
#test([#strong[A]<a>] is <a>, true)
#test(strong[A] is <a>, false)
#test(calc.abs is calc.abs, true)
#test(calc.abs is calc.min, false)

--- is-regex eval ---
// Error: 10-20 regular expressions cannot be used as patterns
// Hint: 10-20 use a string to match a string literally
#("a" is regex("a"))

--- is-text-selector eval ---
// Error: 10-23 text selectors cannot be used as patterns
// Hint: 10-23 use a string to match a string literally
#("a" is selector("a"))

--- is-before eval ---
// Error: 10-39 this selector cannot be used as a pattern
// Hint: 10-39 whether content matches it depends on its place in the document
#([a] is selector(heading).before(<a>))

--- is-after-in-union eval ---
// Error: 3-37 this selector cannot be used as a pattern
// Hint: 3-37 whether content matches it depends on its place in the document
#(int | selector(heading).after(<a>))

--- union-selector eval ---
#test(repr(heading | title), "selector.or(heading, title)")
#test(repr(heading | title | <a>), "selector.or(heading, title, <a>)")
#test(type(heading.where(level: 1) | strong), selector)

--- union-selector-show paged empty ---
// A union of elements works in show rules.
#show heading | title: none
= Hidden
#title[Hidden too]

--- union-pattern eval ---
#test(repr(int | none), "int | none")
#test(repr("left" | "right" | auto), "\"left\" | \"right\" | auto")
#test(repr(int | heading), "int | heading")
#test(repr(type(int | none)), "pattern")
#test(int | none, int | none)
#test(int | none == none | int, false)

--- union-regex eval ---
// Error: 3-19 regular expressions cannot be used as patterns
// Hint: 3-19 use a string to match a string literally
#(int | regex("a"))

--- is-keyword-as-identifier eval ---
// Error: 6-8 expected pattern, found keyword `is`
// Hint: 6-8 keyword `is` is not allowed as an identifier; try `is_` instead
#let is = 1

--- is-field-name eval ---
// `is` stays usable as a field name.
#let dict = ("is": 1)
#test(dict.is, 1)
