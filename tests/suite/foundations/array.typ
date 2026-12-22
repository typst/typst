// Test arrays.

--- array-basic-syntax paged ---
#set page(width: 150pt)

// Empty.
#()

// Not an array, just a parenthesized expression.
#(1)

// One item and trailing comma.
#(-1,)

// No trailing comma.
#(true, false)

// Multiple lines and items and trailing comma.
#("1"
    , rgb("002")
    ,)

--- array-bad-token eval ---
// Error: 4-6 unexpected end of block comment
// Hint: 4-6 consider escaping the `*` with a backslash or opening the block comment with `/*`
#(1*/2)

--- array-bad-number-suffix eval ---
// Error: 6-8 invalid number suffix: `u`
#(1, 1u 2)

--- array-unit-spacing eval ---
// Error: 5-7 expected comma, but found numeric suffix
// Hint: 5-7 if you meant to use a unit, try `1pt` instead
#(1 pt,)
// Error: 5-7 expected comma, but found numeric suffix
// Hint: 5-7 if you meant to use a unit, try `1pt` instead
#(1 pt 2pt)

--- array-unit-spacing-inch eval ---
// `in` is both a unit and an operator, so doesn't get a unit-spacing hint.
// Error: 6 expected comma
#(1in 2)
#(1 in x) // No error, used as an operator.
// Error: 7 expected expression
#(1 in)
// Error: 7 expected expression
#(1 in,)

--- array-unit-spacing-percent eval ---
// Error: 5-6 expected comma, but found numeric suffix
// Hint: 5-6 if you meant to use a unit, try `1%` instead
#(1 %)

--- array-unit-spacing-percent-no-cascade eval ---
// Error: 7-8 expected comma, but found numeric suffix
// Hint: 7-8 if you meant to use a unit, try `100%` instead
#(100 %, 50%)

--- array-unit-spacing-percent-newline eval ---
// Error: 2:1-2:2 the character `%` is not valid in code
#(1
%)

--- array-bare-unit-ident eval ---
// Error: 8-10 unknown variable `pt`
#(100, pt,)

--- array-missing-comma eval ---
// Error: 4 expected comma
#(1 2)

--- array-leading-comma eval ---
// Error: 3-4 unexpected comma
#(,1)

--- array-incomplete-pair eval ---
// Missing expression makes named pair incomplete, making this an empty array.
// Error: 5 expected expression
#(a:)

--- array-named-pair eval ---
// Named pair after this is already identified as an array.
// Error: 6-10 expected expression, found named pair
#(1, b: 2)

--- array-keyed-pair eval ---
// Keyed pair after this is already identified as an array.
// Error: 6-14 expected expression, found keyed pair
#(1, "key": 2)

--- array-bad-conversion-from-string eval ---
// Error: 8-15 expected array, bytes, or version, found string
#array("hello")

--- spread-into-array eval ---
// Test spreading into array and dictionary.
#{
  let l = (1, 2, 3)
  let r = (5, 6, 7)
  test((..l, 4, ..r), range(1, 8))
  test((..none), ())
}

--- spread-dict-into-array eval ---
// Error: 9-17 cannot spread dictionary into array
#(1, 2, ..(a: 1))

--- array-len eval ---
// Test the `len` method.
#test(().len(), 0)
#test(("A", "B", "C").len(), 3)

--- array-at-lvalue eval ---
// Test lvalue and rvalue access.
#{
  let array = (1, 2)
  array.at(1) += 5 + array.at(0)
  test(array, (1, 8))
}

--- array-first-and-at-lvalue eval ---
// Test different lvalue method.
#{
  let array = (1, 2, 3)
  array.first() = 7
  array.at(1) *= 8
  test(array, (7, 16, 3))
}

--- array-at-out-of-bounds eval ---
// Test rvalue out of bounds.
// Error: 2-17 array index out of bounds (index: 5, len: 3) and no default value was specified
#(1, 2, 3).at(5)

--- array-at-out-of-bounds-negative eval ---
// Error: 2-18 array index out of bounds (index: -4, len: 3) and no default value was specified
#(1, 2, 3).at(-4)

--- array-at-out-of-bounds-lvalue eval ---
// Test lvalue out of bounds.
#{
  let array = (1, 2, 3)
  // Error: 3-14 array index out of bounds (index: 3, len: 3)
  array.at(3) = 5
}

--- array-at-with-default eval ---
// Test default value.
#test((1, 2, 3).at(2, default: 5), 3)
#test((1, 2, 3).at(3, default: 5), 5)

--- array-remove-with-default eval ---
// Test remove with default value.

#{
  let array = (1, 2, 3)
  test(array.remove(2, default: 5), 3)
}

#{
  let array = (1, 2, 3)
  test(array.remove(3, default: 5), 5)
}

--- array-range eval ---
// Test the `range` function.
#test(range(4), (0, 1, 2, 3))
#test(range(1, 4), (1, 2, 3))
#test(range(-4, 2), (-4, -3, -2, -1, 0, 1))
#test(range(10, 5), ())
#test(range(10, step: 3), (0, 3, 6, 9))
#test(range(1, 4, step: 1), (1, 2, 3))
#test(range(1, 8, step: 2), (1, 3, 5, 7))
#test(range(5, 2, step: -1), (5, 4, 3))
#test(range(10, 0, step: -3), (10, 7, 4, 1))

#test(range(inclusive: true, 0, 0), (0,))
#test(range(inclusive: true, -10, -8), (-10, -9, -8))
#test(range(inclusive: true, -2, 4, step: 2), (-2, 0, 2, 4))
#test(range(inclusive: true, 5, 2, step: -1), (5, 4, 3, 2))
#test(range(inclusive: true, 0, -2, step: -1), (0, -1, -2))

// The user should be able to reach these values.
#test(range(int.max - 2, int.max), (int.max - 2, int.max - 1))
#test(range(int.min + 2, int.min, step: -1), (int.min + 2, -int.max))
#test(range(inclusive: true, int.max - 2, int.max), (int.max - 2, int.max - 1, int.max))
#test(range(inclusive: true, int.min + 2, int.min, step: -1), (int.min + 2, -int.max, int.min))

// Stepping would overflow if not caught.
#test(range(2, 3, step: int.max), (2,))
#test(range(-2, -3, step: int.min), (-2,))
#test(range(inclusive: true, int.max - 1, int.max, step: 2), (int.max - 1,))
#test(range(inclusive: true, int.min + 1, int.min, step: -2), (-int.max,))

--- array-range-end-missing eval ---
// Error: 2-9 missing argument: end
#range()

--- array-range-float-invalid eval ---
// Error: 11-14 expected integer, found float
#range(1, 2.0)

--- array-range-bad-step-type eval ---
// Error: 17-22 expected integer, found string
#range(4, step: "one")

--- array-range-step-zero eval ---
// Error: 18-19 number must not be zero
#range(10, step: 0)

--- array-range-too-large eval ---
// Error: 2-19 range is too large
#range(0, int.max)

--- array-range-breadth-overflow eval ---
// Error: 2-42 range is too large
#range(int.min, int.max, inclusive: true)

--- array-bad-method-lvalue eval ---
// Test bad lvalue.
#let array = (1, 2, 3)
// Error: 3-14 cannot mutate a temporary value
#(array.len() = 4)

--- array-unknown-method-lvalue eval ---
// Test bad lvalue.
#let array = (1, 2, 3)
// Error: 3-13 type array has no method `yolo`
#(array.yolo() = 4)

--- array-negative-indices eval ---
// Test negative indices.
#{
  let array = (1, 2, 3, 4)
  test(array.at(0), 1)
  test(array.at(-1), 4)
  test(array.at(-2), 3)
  test(array.at(-3), 2)
  test(array.at(-4), 1)
}

--- array-first-and-last eval ---
// The `first` and `last` methods.
#test((1,).first(), 1)
#test((2,).last(), 2)
#test((1, 2, 3).first(), 1)
#test((1, 2, 3).last(), 3)
#test((1, 2).first(default: 99), 1)
#test(().first(default: 99), 99)
#test((1, 2).last(default: 99), 2)
#test(().last(default: 99), 99)

--- array-first-empty eval ---
// Error: 2-12 array is empty
#().first()

--- array-last-empty eval ---
// Error: 2-11 array is empty
#().last()

--- array-push-and-pop eval ---
// Test the `push` and `pop` methods.
#{
  let tasks = (a: (1, 2, 3), b: (4, 5, 6))
  test(tasks.at("a").pop(), 3)
  tasks.b.push(7)
  test(tasks.a, (1, 2))
  test(tasks.at("b"), (4, 5, 6, 7))
}

--- array-insert-and-remove eval ---
// Test the `insert` and `remove` methods.
#{
  let array = (0, 1, 2, 4, 5)
  array.insert(3, 3)
  test(array, range(6))
  _ = array.remove(1)
  test(array, (0, 2, 3, 4, 5))
}

--- array-insert-missing-index eval ---
#let numbers = ()
// Error: 2-18 missing argument: index
#numbers.insert()

--- array-slice eval ---
// Test the `slice` method.
#test((1, 2, 3, 4).slice(2), (3, 4))
#test(range(10).slice(2, 6), (2, 3, 4, 5))
#test(range(10).slice(4, count: 3), (4, 5, 6))
#test(range(10).slice(-5, count: 2), (5, 6))
#test((1, 2, 3).slice(-3, count: 3), (1, 2, 3))
#test((1, 2, 3).slice(-1, count: 1), (3,))
#test((1, 2, 3).slice(2, -2), ())
#test((1, 2, 3).slice(-2, 2), (2,))
#test((1, 2, 3).slice(-3, 2), (1, 2))
#test("ABCD".split("").slice(1, -1).join("-"), "A-B-C-D")

--- array-slice-count-end eval ---
// Error: 2-33 `end` and `count` are mutually exclusive
#(1, 2, 3).slice(0, 1, count: 2)

--- array-slice-out-of-bounds eval ---
// Error: 2-30 array index out of bounds (index: 12, len: 10)
#range(10).slice(9, count: 3)

--- array-slice-out-of-bounds-from-back eval ---
// Error: 2-31 array index out of bounds (index: 12, len: 10)
#range(10).slice(-2, count: 4)

--- array-slice-out-of-bounds-negative eval ---
// Error: 2-24 array index out of bounds (index: -4, len: 3)
#(1, 2, 3).slice(0, -4)

--- array-position eval ---
// Test the `position` method.
#test(("Hi", "❤️", "Love").position(s => s == "❤️"), 1)
#test(("Bye", "💘", "Apart").position(s => s == "❤️"), none)
#test(("A", "B", "CDEF", "G").position(v => v.len() > 2), 2)

--- array-filter eval ---
// Test the `filter` method.
#test(().filter(calc.even), ())
#test((1, 2, 3, 4).filter(calc.even), (2, 4))
#test((7, 3, 2, 5, 1).filter(x => x < 5), (3, 2, 1))

--- array-filter-error eval ---
// Test that errors in the predicate are reported properly.
// Error: 21-26 cannot subtract integer from string
#("a",).filter(x => x - 2)

--- array-filter-wrong-return-type eval ---
// Error: 19-29 expected boolean, found integer
#(1, 2, 3).filter(i => i + 1)

--- array-map eval ---
// Test the `map` method.
#test(().map(x => x * 2), ())
#test((2, 3).map(x => x * 2), (4, 6))

--- array-map-error eval ---
// Test that errors in the function are reported properly.
// Error: 18-23 cannot subtract integer from string
#("a",).map(x => x - 2)

--- array-fold eval ---
// Test the `fold` method.
#test(().fold("hi", grid), "hi")
#test((1, 2, 3, 4).fold(0, (s, x) => s + x), 10)

--- array-fold-closure-without-params eval ---
// Error: 20-22 unexpected argument
#(1, 2, 3).fold(0, () => none)

--- array-sum eval ---
// Test the `sum` method.
#test(().sum(default: 0), 0)
#test(().sum(default: []), [])
#test((1, 2, 3).sum(), 6)

--- array-sum-empty eval ---
// Error: 2-10 cannot calculate sum of empty array with no default
#().sum()

--- array-product eval ---
// Test the `product` method.
#test(().product(default: 0), 0)
#test(().product(default: []), [])
#test(([ab], 3).product(), [ab]*3)
#test((1, 2, 3).product(), 6)

--- array-product-empty eval ---
// Error: 2-14 cannot calculate product of empty array with no default
#().product()

--- array-rev eval ---
// Test the `rev` method.
#test(range(3).rev(), (2, 1, 0))

--- array-join eval ---
// Test the `join` method.
#test(().join(), none)
#test((1,).join(), 1)
#test(("a", "b", "c").join(), "abc")
#test("(" + ("a", "b", "c").join(", ") + ")", "(a, b, c)")

--- array-join-default eval ---
#test(().join(default: "EMPTY", ", "), "EMPTY")
#test(("hello",).join(default: "EMPTY", ", "), "hello")
#test(("hello", "world").join(default: "EMPTY", ", "), "hello, world")

--- array-join-bad-values eval ---
// Error: 2-22 cannot join boolean with boolean
#(true, false).join()

--- array-join-bad-separator eval ---
// Error: 2-20 cannot join string with integer
#("a", "b").join(1)

--- array-join-content paged ---
// Test joining content.
#([One], [Two], [Three]).join([, ], last: [ and ]).

--- array-intersperse eval ---
// Test the `intersperse` method
#test(().intersperse("a"), ())
#test((1,).intersperse("a"), (1,))
#test((1, 2).intersperse("a"), (1, "a", 2))
#test((1, 2, "b").intersperse("a"), (1, "a", 2, "a", "b"))

--- array-chunks eval ---
// Test the `chunks` method.
#test(().chunks(10), ())
#test((1, 2, 3).chunks(10), ((1, 2, 3),))
#test((1, 2, 3, 4, 5, 6).chunks(3), ((1, 2, 3), (4, 5, 6)))
#test((1, 2, 3, 4, 5, 6, 7, 8).chunks(3), ((1, 2, 3), (4, 5, 6), (7, 8)))

#test(().chunks(10, exact: true), ())
#test((1, 2, 3).chunks(10, exact: true), ())
#test((1, 2, 3, 4, 5, 6).chunks(3, exact: true), ((1, 2, 3), (4, 5, 6)))
#test((1, 2, 3, 4, 5, 6, 7, 8).chunks(3, exact: true), ((1, 2, 3), (4, 5, 6)))

--- array-chunks-size-zero eval ---
// Error: 19-20 number must be positive
#(1, 2, 3).chunks(0)

--- array-chunks-size-negative eval ---
// Error: 19-21 number must be positive
#(1, 2, 3).chunks(-5)

--- array-windows eval ---
// Test the `windows` method.
#test(().windows(5), ())
#test((1, 2, 3).windows(5), ())
#test((1, 2, 3, 4, 5).windows(3), ((1, 2, 3), (2, 3, 4), (3, 4, 5)))
#test((1, 2, 3, 4, 5, 6, 7, 8).windows(5), ((1, 2, 3, 4, 5), (2, 3, 4, 5, 6), (3, 4, 5, 6, 7), (4, 5, 6, 7, 8)))

--- array-windows-size-zero eval ---
// Error: 20-21 number must be positive
#(1, 2, 3).windows(0)

--- array-windows-size-negative eval ---
// Error: 20-22 number must be positive
#(1, 2, 3).windows(-5)

--- array-sorted eval ---
// Test the `sorted` method.
#test(().sorted(), ())
#test(().sorted(key: x => x), ())
#test(((true, false) * 10).sorted(), (false,) * 10 + (true,) * 10)
#test(("it", "the", "hi", "text").sorted(), ("hi", "it", "text", "the"))
#test(("I", "the", "hi", "text").sorted(key: x => x), ("I", "hi", "text", "the"))
#test(("I", "the", "hi", "text").sorted(key: x => x.len()), ("I", "hi", "the", "text"))
#test((2, 1, 3, 10, 5, 8, 6, -7, 2).sorted(), (-7, 1, 2, 2, 3, 5, 6, 8, 10))
#test((2, 1, 3, -10, -5, 8, 6, -7, 2).sorted(key: x => x), (-10, -7, -5, 1, 2, 2, 3, 6, 8))
#test((2, 1, 3, -10, -5, 8, 6, -7, 2).sorted(key: x => x * x), (1, 2, 2, 3, -5, 6, -7, 8, -10))
#test(("I", "the", "hi", "text").sorted(by: (x, y) => x.len() < y.len()), ("I", "hi", "the", "text"))
#test(("I", "the", "hi", "text").sorted(key: x => x.len(), by: (x, y) => y < x), ("text", "the", "hi", "I"))

--- array-sorted-invalid-by-function eval ---
// Error: 2-39 expected boolean from `by` function, got string
#(1, 2, 3).sorted(by: (_, _) => "hmm")

--- array-sorted-key-function-positional-1 eval ---
// Error: 12-18 unexpected argument
#().sorted(x => x)

--- array-zip eval ---
// Test the `zip` method.
#test(().zip(()), ())
#test((1,).zip(()), ())
#test((1,).zip((2,)), ((1, 2),))
#test((1, 2).zip((3, 4)), ((1, 3), (2, 4)))
#test((1, 2).zip((3, 4), exact: true), ((1, 3), (2, 4)))
#test((1, 2, 3, 4).zip((5, 6)), ((1, 5), (2, 6)))
#test(((1, 2), 3).zip((4, 5)), (((1, 2), 4), (3, 5)))
#test((1, "hi").zip((true, false)), ((1, true), ("hi", false)))
#test((1, 2, 3).zip((3, 4, 5), (6, 7, 8)), ((1, 3, 6), (2, 4, 7), (3, 5, 8)))
#test(().zip((), ()), ())
#test((1,).zip((2,), (3,)), ((1, 2, 3),))
#test((1, 2, 3).zip(), ((1,), (2,), (3,)))
#test(array.zip(()), ())

--- array-zip-exact-error eval ---
// Error: 13-22 second array has different length (3) from first array (2)
#(1, 2).zip((1, 2, 3), exact: true)

--- array-zip-exact-multi-error eval ---
// Error: 13-22 array has different length (3) from first array (2)
// Error: 24-36 array has different length (4) from first array (2)
#(1, 2).zip((1, 2, 3), (1, 2, 3, 4), exact: true)

--- array-enumerate eval ---
// Test the `enumerate` method.
#test(().enumerate(), ())
#test(().enumerate(start: 5), ())
#test(("a", "b", "c").enumerate(), ((0, "a"), (1, "b"), (2, "c")))
#test(("a", "b", "c").enumerate(start: 1), ((1, "a"), (2, "b"), (3, "c")))
#test(("a", "b", "c").enumerate(start: 42), ((42, "a"), (43, "b"), (44, "c")))
#test(("a", "b", "c").enumerate(start: -7), ((-7, "a"), (-6, "b"), (-5, "c")))

--- array-dedup eval ---
// Test the `dedup` method.
#test(().dedup(), ())
#test((1,).dedup(), (1,))
#test((1, 1).dedup(), (1,))
#test((1, 2, 1).dedup(), (1, 2))
#test(("Jane", "John", "Eric").dedup(), ("Jane", "John", "Eric"))
#test(("Jane", "John", "Eric", "John").dedup(), ("Jane", "John", "Eric"))

--- array-dedup-key eval ---
// Test the `dedup` method with the `key` argument.
#test((1, 2, 3, 4, 5, 6).dedup(key: x => calc.rem(x, 2)), (1, 2))
#test((1, 2, 3, 4, 5, 6).dedup(key: x => calc.rem(x, 3)), (1, 2, 3))
#test(("Hello", "World", "Hi", "There").dedup(key: x => x.len()), ("Hello", "Hi"))
#test(("Hello", "World", "Hi", "There").dedup(key: x => x.at(0)), ("Hello", "World", "There"))

--- array-to-dict eval ---
// Test the `to-dict` method.
#test(().to-dict(), (:))
#test((("a", 1), ("b", 2), ("c", 3)).to-dict(), (a: 1, b: 2, c: 3))
#test((("a", 1), ("b", 2), ("c", 3), ("b", 4)).to-dict(), (a: 1, b: 4, c: 3))

--- array-to-dict-bad-item-type eval ---
// Error: 2-16 expected (str, any) pairs, found integer
#(1,).to-dict()

--- array-to-dict-bad-pair-length-1 eval ---
// Error: 2-19 expected pairs of length 2, found length 1
#((1,),).to-dict()

--- array-to-dict-bad-pair-length-3 eval ---
// Error: 2-26 expected pairs of length 2, found length 3
#(("key",1,2),).to-dict()

--- array-to-dict-bad-key-type eval ---
// Error: 2-21 expected key of type string, found integer
#((1, 2),).to-dict()

--- array-to-dict-none-key-type eval ---
// Error: 2-24 expected key of type string, found none
#((none, 2),).to-dict()

--- array-zip-positional-and-named-argument eval ---
// Error: 13-30 unexpected argument: val
#().zip((), val: "applicable")

--- array-sorted-bad-key eval ---
// Error: 32-37 cannot divide by zero
#(1, 2, 0, 3).sorted(key: x => 5 / x)

--- array-sorted-underdetermined-with-key eval ---
// Error: 2-40 cannot compare content and content
// Hint: 2-40 consider defining the comparison with `by` or choosing a different `key`
#((1, []), (1, [])).sorted(key: a => a)

--- array-sorted-uncomparable eval ---
// Error: 2-26 cannot compare content and content
// Hint: 2-26 consider choosing a `key` or defining the comparison with `by`
#([Hi], [There]).sorted()

--- array-sorted-uncomparable-lengths eval ---
// Error: 2-26 cannot compare 3em with 2pt
// Hint: 2-26 consider choosing a `key` or defining the comparison with `by`
#(1pt, 2pt, 3em).sorted()

--- array-sorted-key-function-positional-2 eval ---
// Error: 42-52 unexpected argument
#((k: "a", v: 2), (k: "b", v: 1)).sorted(it => it.v)

--- issue-3014-mix-array-dictionary eval ---
// Error: 8-17 expected expression, found named pair
#(box, fill: red)

--- issue-3154-array-first-empty eval ---
#{
  let array = ()
  // Error: 3-16 array is empty
  array.first()
}

--- issue-3154-array-first-mutable-empty eval ---
#{
  let array = ()
  // Error: 3-16 array is empty
  array.first() = 9
}

--- issue-3154-array-last-empty eval ---
#{
  let array = ()
  // Error: 3-15 array is empty
  array.last()
}

--- issue-3154-array-last-mutable-empty eval ---
#{
  let array = ()
  // Error: 3-15 array is empty
  array.last() = 9
}

--- issue-3154-array-at-out-of-bounds eval ---
#{
  let array = (1,)
  // Error: 3-14 array index out of bounds (index: 1, len: 1) and no default value was specified
  array.at(1)
}

--- issue-3154-array-at-out-of-bounds-default eval ---
#{
  let array = (1,)
  test(array.at(1, default: 0), 0)
}

--- issue-3154-array-at-out-of-bounds-mutable eval ---
#{
  let array = (1,)
  // Error: 3-14 array index out of bounds (index: 1, len: 1)
  array.at(1) = 9
}

--- issue-3154-array-at-out-of-bounds-mutable-default eval ---
#{
  let array = (1,)
  // Error: 3-26 array index out of bounds (index: 1, len: 1)
  array.at(1, default: 0) = 9
}

--- array-unopened eval ---
// Error: 2-3 unclosed delimiter
#{)}

--- array-unclosed eval ---
// Error: 3-4 unclosed delimiter
#{(}

--- array-reduce eval ---
// Test the `reduce` method.
#test(().reduce(grid), none)
#test((1, 2, 3, 4).reduce((s, x) => s + x), 10)

--- array-reduce-missing-reducer eval ---
// Error: 2-13 missing argument: reducer
#().reduce()

--- array-reduce-unexpected-argument eval ---
// Error: 19-21 unexpected argument
#(1, 2, 3).reduce(() => none)

--- issue-6285-crashed-with-sorting-non-total-order eval ---
// Error: 2-66 cannot compare none and string
// Hint: 2-66 consider choosing a `key` or defining the comparison with `by`
#(("a", "b", "c", "d", "e", "z") * 3 + ("c", none, "a")).sorted()
