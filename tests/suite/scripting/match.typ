// Test match expressions.

--- match-markup paged ---
#let describe(x) = match x {
  0 => "zero",
  1 | 2 | 3 => [small],
  n if n < 0 => [negative #n],
  _ => [*large*],
}

#describe(0), #describe(2), #describe(-5), #describe(100)

#match (1, 2) {
  (a, b) => [Pair of #a and #b]
}

--- match-literals eval ---
#let kind(x) = match x {
  0 => "zero int",
  1.5 => "float",
  -1 => "negative int",
  -2.5 => "negative float",
  "auto" => "auto string",
  auto => "auto",
  none => "none",
  true => "true",
  false => "false",
  1.5em => "length",
  -2pt => "negative length",
  50% => "ratio",
  90deg => "angle",
  _ => "other",
}

#test(kind(0), "zero int")
#test(kind(0.0), "zero int")
#test(kind(1.5), "float")
#test(kind(-1), "negative int")
#test(kind(-2.5), "negative float")
#test(kind("auto"), "auto string")
#test(kind(auto), "auto")
#test(kind(none), "none")
#test(kind(true), "true")
#test(kind(false), "false")
#test(kind(1.5em), "length")
#test(kind(-2pt), "negative length")
#test(kind(50%), "ratio")
#test(kind(90deg), "angle")
#test(kind("zero"), "other")
#test(kind((1, 2)), "other")

--- match-or-pattern eval ---
#let class(x) = match x {
  1 | 2 | 3 => "small",
  "auto" | auto => "automatic",
  (a, 0) | (0, a) => a,
  ((x,),) | (x,) => x,
  _ => "other",
}

#test(class(2), "small")
#test(class(auto), "automatic")
#test(class("auto"), "automatic")
#test(class((5, 0)), 5)
#test(class((0, 7)), 7)
#test(class(((4,),)), 4)
#test(class((6,)), 6)
#test(class((1, 1)), "other")

--- match-identifier-binds eval ---
// An identifier always binds and never compares with an existing variable.
#let limit = 10
#test(match 5 { limit => limit }, 5)
#test(match 5 { v if v == limit => "limit", v => v }, 5)
#test(match 10 { v if v == limit => "limit", v => v }, "limit")

--- match-guard eval ---
#let sign(x) = match x {
  0 => "zero",
  n if n < 0 => "negative",
  n if n > 0 and calc.odd(n) => "odd positive",
  _ => "even positive",
}

#test(sign(0), "zero")
#test(sign(-3), "negative")
#test(sign(3), "odd positive")
#test(sign(4), "even positive")

// A guard can be a bare variable or a parenthesized group.
#let flag = true
#test(match 1 { _ if flag => "yes", _ => "no" }, "yes")
#test(match 1 { x if (x == 2) => "two", _ => "other" }, "other")

// Closures in a guard need delimiters, because the arrow ends the guard.
#test(match (1, 2) { xs if xs.all(x => x > 0) => "positive", _ => "other" }, "positive")

--- match-guard-non-bool eval ---
// Error: 17-18 expected boolean, found integer
#match 1 { x if x => x }

--- match-destructuring-array eval ---
#let shape(x) = match x {
  () => "empty",
  (a,) => ("one", a),
  (a, b) => ("two", a + b),
  (first, .., last) => ("many", first, last),
  _ => "not an array",
}

#test(shape(()), "empty")
#test(shape((1,)), ("one", 1))
#test(shape((1, 2)), ("two", 3))
#test(shape((1, 2, 3, 4)), ("many", 1, 4))
#test(shape(5), "not an array")

#test(match (1, (2, 3), 4) { (a, (b, c), ..rest) => a + b + c + rest.len() }, 7)
#test(match (1, 2, 3) { (1, ..rest) => rest }, (2, 3))
#test(match (1, 2, 3) { (2, ..rest) => rest, _ => none }, none)
#test(match (1, 2) { (a, 2) => a }, 1)

--- match-destructuring-dict eval ---
#let person(x) = match x {
  (name: "Alice") => "it's Alice",
  (name: n, age: a) => n + " is " + str(a),
  (name: n, ..rest) => n + " with " + str(rest.len()) + " more",
  (name,) => name,
  _ => "unknown",
}

#test(person((name: "Alice", age: 30)), "it's Alice")
#test(person((name: "Bob", age: 40)), "Bob is 40")
#test(person((name: "Carl", job: "x", city: "y")), "Carl with 2 more")
#test(person((age: 3)), "unknown")
#test(person((1, 2)), "unknown")
#test(match (a: 1, b: (c: 2)) { (a: 1, b: (c: c)) => c }, 2)

--- match-no-match eval ---
#test(match 5 { 1 => "one" }, none)
#test(match 5 {}, none)
#test(match (1, 2) { (a,) => a, (a: x) => x }, none)

--- match-first-arm-wins eval ---
#test(match 1 { x => "first", 1 => "second" }, "first")

--- match-no-scope-leak eval ---
#let x = "outer"
#match (1, 2) {
  (x, y) => test(x + y, 3),
}
#test(x, "outer")

// Bindings of an arm whose guard failed don't leak into later arms.
#test(match 1 {
  y if false => y,
  z => z,
}, 1)

--- match-no-scope-leak-error eval ---
#match 1 { y => y }
// Error: 2-3 unknown variable `y`
#y

--- match-arm-scope-error eval ---
#let f(x) = match x {
  a if a > 0 => "positive",
  // Error: 8-9 unknown variable `a`
  _ => a,
}
#f(-1)

--- match-closure-in-arm eval ---
#let make(x) = match x {
  (n, m) => y => n * y + m,
  _ => y => y,
}
#test(make((2, 1))(3), 7)
#test(make(none)(3), 3)

#let offset = 10
#let add-offset(x) = match x {
  n => (k => n + k + offset)
}
#test(add-offset(1)(2), 13)

--- match-break-continue eval ---
#let out = ()
#for i in range(10) {
  match i {
    3 => continue,
    6 => break,
    n => out.push(n),
  }
}
#test(out, (0, 1, 2, 4, 5))

--- match-return eval ---
#let f(x) = {
  match x {
    0 => return "zero",
    _ => none,
  }
  "nonzero"
}
#test(f(0), "zero")
#test(f(1), "nonzero")

--- match-join eval ---
#test({ [a]; match 1 { 1 => [b], _ => [c] } }, [a] + [b])
#test({ "a"; match 2 { 1 => "b", _ => { "c"; "d" } } }, "acd")

--- match-embedded-in-code eval ---
#let x = 2
#let result = {
  let y = match x { 1 => 10, _ => 20 }
  y + 1
}
#test(result, 21)

--- match-str-method eval ---
// `match` stays usable as a method name.
#test("abc".match(regex("b")).text, "b")
#test(str.match("abc", "c").start, 2)

--- match-keyword-as-identifier eval ---
// Error: 6-11 expected pattern, found keyword `match`
// Hint: 6-11 keyword `match` is not allowed as an identifier; try `match_` instead
#let match = 1

--- match-or-pattern-binding-mismatch eval ---
// Error: 21-22 variable `b` is not bound in all alternatives
#match 1 { (a, b) | a => a }

// Error: 21-27 variable `b` is not bound in all alternatives
#match 1 { (a, _) | (a, b) => a }

--- match-duplicate-binding eval ---
// Error: 16-17 duplicate binding: a
#match 1 { (a, a) => a }

--- match-missing-arrow eval ---
// Error: 13 expected arrow
#match 1 { 1 "one" }

--- match-missing-arms eval ---
// Error: 9 expected match arms
#match 1

--- match-invalid-pattern eval ---
// Error: 15-16 unexpected plus
#match 1 { (1 + 1) => 2 }

// Error: 12-14 expected pattern, found unary expression
#match 1 { -x => 2 }

// Error: 12-15 expected pattern, found field access
#match 1 { x.y => 2 }

// Error: 15-16 expected pattern, found integer
#match 1 { (..1) => 2 }

--- match-stray-pipe eval ---
// A pipe outside of an or-pattern is still invalid.
// Error: 10-11 the character `|` is not valid in code
// Error: 11 expected semicolon or line break
#let x = | 1
