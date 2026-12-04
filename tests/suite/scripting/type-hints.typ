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

--- hint-badge eval ---
#let badge(body is content, color is color | none: none, size is length: 8pt) = {
  box(fill: color, text(size: size, body))
}
#test(type(badge[New]), content)
#test(type(badge("New", color: red)), content)

// Error: 21-22 expected length, found integer
// Hint: 21-22 a length needs a unit - did you mean 2pt?
#badge("New", size: 2)

--- hint-positional eval ---
#let f(x is int) = x
#test(f(5), 5)

// Error: 4-7 expected integer, found string
#f("a")

--- hint-missing-argument eval ---
#let f(x is int) = x
// Error: 2-5 missing argument: x
#f()

--- hint-named eval ---
#let f(size is length: 8pt) = size
#test(f(), 8pt)
#test(f(size: 2pt), 2pt)

// Error: 10-11 expected length, found integer
// Hint: 10-11 a length needs a unit - did you mean 2pt?
#f(size: 2)

--- hint-default-checked-at-definition eval ---
// The default is checked even if the function is never called.
// Error: 24-25 expected length, found integer
// Hint: 24-25 a length needs a unit - did you mean 8pt?
#let f(size is length: 8) = size

--- hint-default-cast eval ---
#let f(x is float: 1) = x
#test(type(f()), float)

--- hint-primitive-casts eval ---
// Hints convert like native parameters.
#let to-float(x is float) = x
#test(type(to-float(5)), float)
#test(to-float(5), 5.0)

#let to-content(body is content) = body
#test(to-content("abc"), [abc])
#test(type(to-content(none)), content)

#let to-relative(x is relative) = x
#test(type(to-relative(1pt)), relative)
#test(type(to-relative(50%)), relative)

#let to-str(x is str) = x
#test(to-str(sym.arrow), "→")

--- hint-no-conversion eval ---
// Non-primitive types are checked strictly.
#let f(x is stroke) = x
// Error: 4-7 expected stroke, found length
#f(1pt)

--- hint-is-vs-cast eval ---
// `is` tests exactly, while hints convert.
#let f(x is float) = x
#test(5 is float, false)
#test(f(5) is float, true)

--- hint-union eval ---
#let f(fill is color | none: none) = fill
#test(f(), none)
#test(f(fill: red), red)

// Error: 10-12 expected color or none, found integer
#f(fill: 12)

--- hint-literal-union eval ---
#let align-of(x is "left" | "right") = x
#test(align-of("left"), "left")

// Error: 11-15 expected "left" or "right"
#align-of("up")

--- hint-element eval ---
#let level(it is heading) = it.level
#test(level(heading(level: 2)[A]), 2)

// Error: 8-17 expected heading, found content
#level(strong[A])

--- hint-selector eval ---
#let top(it is heading.where(level: 1)) = it.body
#test(top(heading(level: 1)[A]), [A])

// Error: 6-26 expected heading.where(level: 1), found content
#top(heading(level: 2)[A])

--- hint-sink eval ---
#let sum(..nums is int) = nums.pos().sum()
#test(sum(1, 2, 3), 6)

#let floats(..nums is float) = nums
#test(type(floats(1).at(0)), float)
#test(type(floats(a: 2).at("a")), float)

--- hint-sink-positional-error eval ---
#let sum(..nums is int) = nums.pos().sum()
// Error: 12-15 expected integer, found string
#sum(1, 2, "a")

--- hint-sink-named-error eval ---
#let sum(..nums is int) = nums.pos().sum()
// Error: 12-15 expected integer, found string
#sum(1, a: "b")

--- hint-sink-after-positional eval ---
#let f(first is str, ..rest is int, last is length: 1pt) = (first, rest.pos(), last)
#test(f("a", 1, 2, last: 2pt), ("a", (1, 2), 2pt))

--- hint-arrow-closure eval ---
#let add = (x is int, y is int) => x + y
#test(add(1, 2), 3)
#let maybe = (x is int | none) => x
#test(maybe(none), none)
#let x = 1
#test((x is int | none), true)

--- hint-placeholder eval ---
#let f(_ is int) = "ok"
#test(f(1), "ok")

// Error: 4-7 expected integer, found string
#f("a")

--- hint-let eval ---
#let n is int = 5
#test(n, 5)

#let x is float = 1
#test(type(x), float)

#let _ is int = 3

#let align is "left" | "right" = "left"
#test(align, "left")

--- hint-let-error eval ---
// Error: 17-20 expected integer, found string
#let n is int = "a"

--- hint-let-without-value eval ---
// Error: 6-14 expected integer, found none
#let n is int

--- hint-destructuring eval ---
// Error: 15-23 a type hint must follow an identifier or `_`
#let f((a, b) is array) = a

// Error: 13-21 a type hint must follow an identifier or `_`
#let (a, b) is array = (1, 2)

--- hint-invalid-pattern eval ---
// Error: 13-23 regular expressions cannot be used as patterns
// Hint: 13-23 use a string to match a string literally
#let f(x is regex("a")) = x

--- hint-evaluated-at-definition eval ---
#let T = int
#let f(x is T) = x
#let T = str
#test(f(1), 1)

--- hint-captured eval ---
// A closure captures the variables its hints use.
#let T = str
#let make() = (x is T) => x
#let f = make()
#test(f("a"), "a")

// Error: 4-5 expected string, found integer
#f(1)

--- hint-error-unchanged eval ---
// Without hints, errors stay as they were.
#let f(x, size: 1pt) = x
// Error: 2-5 missing argument: x
#f()

--- match-type eval ---
#let kind(x) = match x {
  n is int => "int " + str(n),
  s is str => "str " + s,
  _ is none => "none",
  _ => "other",
}
#test(kind(5), "int 5")
#test(kind("a"), "str a")
#test(kind(none), "none")
#test(kind(1.5), "other")

--- match-type-exact eval ---
// Arms test exactly, without converting.
#test(match 5 { x is float => "float", _ => "other" }, "other")

--- match-type-union eval ---
#let number(x) = match x {
  n is (int | float) => n,
  _ => none,
}
#test(number(1), 1)
#test(number(1.5), 1.5)
#test(number("1"), none)

--- match-type-union-unparenthesized eval ---
// Error: 23-28 variable `float` is not bound in all alternatives
// Hint: 23-28 to match a union, wrap it in parentheses: `is (a | b)`
#match 1 { n is int | float => n }

--- match-type-alternatives eval ---
#let text-of(x) = match x {
  s is str | s is symbol => str(s),
  _ => none,
}
#test(text-of("a"), "a")
#test(text-of(sym.arrow), "→")
#test(text-of(1), none)

--- match-type-element eval ---
#let level(it) = match it {
  h is heading => h.level,
  _ => 0,
}
#test(level(heading(level: 3)[A]), 3)
#test(level(strong[A]), 0)

--- match-type-nested eval ---
#let pair(x) = match x {
  (a is int, b is str) => "int-str",
  (a: n is int) => "dict",
  (a is int, b) => "int-any",
  _ => "other",
}
#test(pair((1, "a")), "int-str")
#test(pair((1, 2)), "int-any")
#test(pair((a: 1)), "dict")
#test(pair(("a", 1)), "other")

--- match-type-dict-shorthand eval ---
#test(match (a: 1) { (a is int,) => a, _ => none }, 1)
#test(match (a: "x") { (a is int,) => a, _ => none }, none)

--- match-type-guard eval ---
#test(match 5 { n is int if n > 3 => "big", _ => "small" }, "big")
#test(match 2 { n is int if n > 3 => "big", _ => "small" }, "small")

--- match-type-on-literal eval ---
// Error: 14-20 a type hint must follow an identifier or `_`
#match 1 { 1 is int => 1 }
