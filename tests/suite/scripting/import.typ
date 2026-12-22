// Test function and module imports.

--- import-basic paged ---
// Test basic syntax and semantics.

// Test that this will be overwritten.
#let value = [foo]

// Import multiple things.
#import "module.typ": fn, value
#fn[Like and Subscribe!]
#value

// Should output `bye`.
// Stop at semicolon.
#import "module.typ": a, c;bye

--- import-item-markup eval ---
// An item import.
#import "module.typ": item
#test(item(1, 2), 3)

--- import-item-in-code eval ---
// Code mode
#{
  import "module.typ": b
  test(b, 1)
}

--- import-wildcard-in-markup eval ---
// A wildcard import.
#import "module.typ": *

// It exists now!
#test(d, 3)

--- import-item-renamed eval ---
// A renamed item import.
#import "module.typ": item as something
#test(something(1, 2), 3)

--- import-items-renamed-mixed eval ---
// Mixing renamed and not renamed items.
#import "module.typ": fn, b as val, item as other
#test(val, 1)
#test(other(1, 2), 3)

--- import-nested-item eval ---
// Nested item imports.
#import "modules/chap1.typ" as orig-chap1
#import "modules/chap2.typ" as orig-chap2
#import "module.typ": chap2, chap2.name, chap2.chap1, chap2.chap1.name as othername
#test(chap2, orig-chap2)
#test(chap1, orig-chap1)
#test(name, "Peter")
#test(othername, "Klaus")

--- import-items-parenthesized eval ---
#import "module.typ": ()
#import "module.typ": (a)
#import "module.typ": (a, b)
#import "module.typ": (a, b, c, d)

#test(a, none)
#test(b, 1)
#test(c, 2)
#test(d, 3)

--- import-items-parenthesized-multiline eval ---
#import "module.typ": (
  a
)
#import "module.typ": (
  a, b as e,
  c,


      d,
)

#test(a, none)
#test(e, 1)
#test(c, 2)
#test(d, 3)

--- import-items-parenthesized-invalid eval ---
// Error: 23-24 unclosed delimiter
#import "module.typ": (a, b, c

--- import-items-parenthesized-invalid-2 eval ---
// Error: 23-24 unclosed delimiter
#import "module.typ": (

--- import-items-parenthesized-invalid-3 eval ---
// Error: 23-24 unclosed delimiter
#import "module.typ": (
  a, b,
  c,


--- import-from-function-scope paged ---
// Test importing from function scopes.

#import enum: item
#import assert.with(true): *

#enum(
   item(1)[First],
   item(5)[Fifth]
)
#eq(10, 10)
#ne(5, 6)

--- import-from-function-scope-item-renamed eval ---
// Test renaming items imported from function scopes.
#import assert: eq as aseq
#aseq(10, 10)

--- import-from-function-scope-nested-import eval ---
// Test importing items from function scopes via nested import.
#import std: grid.cell, table.cell as tcell
#test(cell, grid.cell)
#test(tcell, table.cell)

--- import-from-type-scope eval ---
// Test importing from a type's scope.
#import array: zip
#test(zip((1, 2), (3, 4)), ((1, 3), (2, 4)))

--- import-from-type-scope-item-renamed eval ---
// Test importing from a type's scope with renaming.
#import array: pop as renamed-pop
#test(renamed-pop((1, 2)), 2)

--- import-from-type-scope-nested-import eval ---
// Test importing from a type's scope with nested import.
#import std: array.zip, array.pop as renamed-pop
#test(zip((1, 2), (3, 4)), ((1, 3), (2, 4)))
#test(renamed-pop((1, 2)), 2)

--- import-from-file-bare eval ---
// A module import without items.
#import "module.typ"
#test(module.b, 1)
#test(module.item(1, 2), 3)
#test(module.push(2), 3)

--- import-from-file-bare-invalid eval ---
// Error: 9-33 module name would not be a valid identifier
// Hint: 9-33 you can rename the import with `as`
#import "modules/with space.typ"

--- import-from-file-bare-dynamic eval ---
// Error: 9-26 dynamic import requires an explicit name
// Hint: 9-26 you can name the import with `as`
#import "mod" + "ule.typ"

--- import-from-path-bare eval ---
// Error: 9-27 dynamic import requires an explicit name
// Hint: 9-27 you can name the import with `as`
#import path("module.typ")

--- import-from-str-var-bare eval ---
#let p = "module.typ"
// Error: 9-10 dynamic import requires an explicit name
// Hint: 9-10 you can name the import with `as`
#import p

--- import-from-path-var-bare eval ---
#let p = path("module.typ")
// Error: 9-10 dynamic import requires an explicit name
// Hint: 9-10 you can name the import with `as`
#import p

--- import-from-dict-field-bare eval ---
#let d = (p: "module.typ")
// Error: 9-12 dynamic import requires an explicit name
// Hint: 9-12 you can name the import with `as`
#import d.p

--- import-from-file-renamed-dynamic eval ---
#import "mod" + "ule.typ" as mod
#test(mod.b, 1)

--- import-from-file-renamed eval ---
// A renamed module import without items.
#import "module.typ" as other
#test(other.b, 1)
#test(other.item(1, 2), 3)
#test(other.push(2), 3)

--- import-from-file-items-renamed-mixed eval ---
// Mixing renamed module and items.
#import "module.typ" as newname: b as newval, item
#test(newname.b, 1)
#test(newval, 1)
#test(item(1, 2), 3)
#test(newname.item(1, 2), 3)

--- import-from-str-var-renamed eval ---
#let p = "module.typ"
#import p as f
#test(f.b, 1)

--- import-from-path-renamed eval ---
#import path("modules/chap1.typ") as chap1
#import chap1.module-path as f
#test(f.b, 1)

--- import-from-function-scope-bare eval ---
// Warning: 9-13 this import has no effect
#import enum

--- import-from-function-scope-renamed eval ---
// Renamed module import with function scopes.
#import enum as othernum
#test(enum, othernum)

--- import-from-function-scope-renamed-twice eval ---
// Mixing renamed module import from function with renamed item import.
#import assert as asrt
#import asrt: ne as asne
#asne(1, 2)

--- import-from-module-bare eval ---
#import "modules/chap1.typ" as mymod
// Warning: 9-14 this import has no effect
#import mymod
// The name `chap1` is not bound.
// Error: 2-7 unknown variable `chap1`
#chap1

--- import-module-nested eval ---
#import std.calc: pi
#test(pi, calc.pi)

--- import-module-nested-bare eval ---
#import "module.typ"
#import module.chap2
#test(chap2.name, "Peter")

--- import-no-whitespace eval ---
// Who needs whitespace anyways?
#import"module.typ":*

--- import-trailing-comma eval ---
// Allow the trailing comma.
#import "module.typ": a, c,

--- import-source-field-access paged ---
// Usual importing syntax also works for function scopes
#let d = (e: enum)
#import d.e
#import d.e as renamed
#import d.e: item
#item(2)[a]

--- import-item-rename-unnecessary eval ---
// Warning: 23-27 unnecessary import rename to same name
#import enum: item as item

--- import-rename-unnecessary eval ---
// Warning: 17-21 unnecessary import rename to same name
#import enum as enum

--- import-rename-necessary eval ---
#import "module.typ" as module: a
#test(module.a, a)

--- import-rename-unnecessary-mixed eval ---
// Warning: 17-21 unnecessary import rename to same name
#import enum as enum: item

// Warning: 17-21 unnecessary import rename to same name
// Warning: 31-35 unnecessary import rename to same name
#import enum as enum: item as item

--- import-item-rename-unnecessary-but-ok eval ---
#import "modul" + "e.typ" as module
#test(module.b, 1)

--- import-from-closure-invalid eval ---
// Can't import from closures.
#let f(x) = x
// Error: 9-10 cannot import from user-defined functions
#import f: x

--- import-from-closure-renamed-invalid eval ---
// Can't import from closures, despite renaming.
#let f(x) = x
// Error: 9-10 cannot import from user-defined functions
#import f as g

--- import-from-with-closure-invalid eval ---
// Can't import from closures, despite modifiers.
#let f(x) = x
// Error: 9-18 cannot import from user-defined functions
#import f.with(5): x

--- import-from-with-closure-literal-invalid eval ---
// Error: 9-18 cannot import from user-defined functions
#import () => {5}: x

--- import-from-int-invalid eval ---
// Error: 9-10 expected path, module, function, or type, found integer
#import 5: something

--- import-from-int-renamed-invalid eval ---
// Error: 9-10 expected path, module, function, or type, found integer
#import 5 as x

--- import-from-string-invalid eval ---
// Error: 9-11 failed to load file (is a directory)
#import "": name

--- import-from-string-renamed-invalid eval ---
// Error: 9-11 failed to load file (is a directory)
#import "" as x

--- import-file-not-found-invalid eval ---
// Error: 9-20 file not found (searched at tests/suite/scripting/lib/0.2.1)
#import "lib/0.2.1"

--- import-file-not-found-renamed-invalid eval ---
// Error: 9-20 file not found (searched at tests/suite/scripting/lib/0.2.1)
#import "lib/0.2.1" as x

--- import-file-not-valid-utf-8 eval ---
// Some non-text stuff.
// Error: 9-35 file is not valid UTF-8
#import "/assets/images/rhino.png"

--- import-item-not-found eval ---
// Unresolved import.
// Error: 23-35 unresolved import
#import "module.typ": non_existing

--- import-cyclic eval ---
// Cyclic import of this very file.
// Error: 9-23 cyclic import
#import "./import.typ"

--- import-cyclic-in-other-file eval ---
// Cyclic import in other file.
// Error: "tests/suite/scripting/modules/cycle2.typ" 2:9-2:21 cyclic import
#import "./modules/cycle1.typ": *

This is never reached.

--- import-cyclic-eval-direct eval ---
// Cyclic import via `eval` of this file.
// Error: 7-32 cyclic import
#eval("import \"./import.typ\"")

--- import-cyclic-eval-indirect eval ---
// Cyclic import via `eval` by importing another file which re-imports this
// file.
// Error: "tests/suite/scripting/modules/cycle3-eval.typ" 2:7-2:33 cyclic import
#eval("import \"./modules/cycle3-eval.typ\"")

--- import-renamed-old-name eval ---
// Renaming does not import the old name (without items).
#import "./modules/chap1.typ" as something
#test(something.name, "Klaus")
// Error: 7-12 unknown variable `chap1`
#test(chap1.name, "Klaus")

--- import-items-renamed-old-name eval ---
// Renaming does not import the old name (with items).
#import "./modules/chap1.typ" as something: name as other
#test(other, "Klaus")
#test(something.name, "Klaus")
// Error: 7-12 unknown variable `chap1`
#test(chap1.b, "Klaus")

--- import-nested-invalid-type eval ---
// Error: 19-21 expected module, function, or type, found float
#import std: calc.pi.something

--- import-incomplete eval ---
// Error: 8 expected expression
#import

--- import-item-string-invalid eval ---
// Error: 26-29 unexpected string
#import "module.typ": a, "b", c

--- import-bad-token eval ---
// Error: 23-24 unexpected equals sign
#import "module.typ": =

--- import-duplicate-comma eval ---
// An additional trailing comma.
// Error: 31-32 unexpected comma
#import "module.typ": a, b, c,,

--- import-no-colon eval ---
// Error: 2:2 expected semicolon or line break
#import "module.typ
"stuff

--- import-bad-token-star eval ---
// A star in the list.
// Error: 26-27 unexpected star
#import "module.typ": a, *, b

--- import-item-after-star eval ---
// An item after a star.
// Error: 24 expected semicolon or line break
#import "module.typ": *, a

--- import-bad-colon-in-items eval ---
// Error: 14-15 unexpected colon
// Error: 16-17 unexpected integer
#import "": a: 1

--- import-incomplete-nested eval ---
// Error: 15 expected identifier
#import "": a.

--- import-wildcard-in-nested eval ---
// Error: 15 expected identifier
// Error: 15-16 unexpected star
#import "": a.*

--- import-missing-comma eval ---
// Error: 14 expected comma
#import "": a b

--- import-from-package-bare eval ---
// Test import without items.
#import "@test/adder:0.1.0"
#test(adder.add(2, 8), 10)

--- import-from-package-dynamic eval ---
// Error: 9-33 dynamic import requires an explicit name
// Hint: 9-33 you can name the import with `as`
#import "@test/" + "adder:0.1.0"

--- import-from-package-renamed-dynamic eval ---
#import "@test/" + "adder:0.1.0" as adder
#test(adder.add(2, 8), 10)

--- import-from-package-items eval ---
// Test import with items.
#import "@test/adder:0.1.0": add
#test(add(2, 8), 10)

--- import-from-package-no-compat eval ---
// Test import with no compatibility. If none is given the current one is used.
#import "@test/compat-none:0.1.0": preferred
#test(preferred, compiler-current-version())

--- import-from-package-implicit-compat eval ---
// Test import with implicit compatibility. If only a minimum is given the
// minimum is used as preferred too.
#import "@test/compat-minimum:0.1.0": preferred
#test(preferred, version(0, 14))

--- import-from-package-explicit-compat eval ---
// Test import with explicit compatibility.
#import "@test/compat-preferred:0.1.0": preferred
#test(preferred, version(0, 15))

--- import-from-package-required-compiler-version eval ---
// Test too high required compiler version.
// Error: 9-29 package requires Typst 1.0.0 or newer (current version is VERSION)
#import "@test/future:0.1.0": future

--- import-from-package-namespace-invalid-1 eval ---
// Error: 9-13 `@` is not a valid package namespace
#import "@@": *

--- import-from-package-name-missing-1 eval ---
// Error: 9-16 package specification is missing name
#import "@heya": *

--- import-from-package-namespace-invalid-2 eval ---
// Error: 9-15 `123` is not a valid package namespace
#import "@123": *

--- import-from-package-name-missing-2 eval ---
// Error: 9-17 package specification is missing name
#import "@test/": *

--- import-from-package-version-missing-1 eval ---
// Error: 9-22 package specification is missing version
#import "@test/mypkg": *

--- import-from-package-name-invalid eval ---
// Error: 9-20 `$$$` is not a valid package name
#import "@test/$$$": *

--- import-from-package-version-missing-2 eval ---
// Error: 9-23 package specification is missing version
#import "@test/mypkg:": *

--- import-from-package-version-missing-minor eval ---
// Error: 9-24 version number is missing minor version
#import "@test/mypkg:0": *

--- import-from-package-version-major-invalid-1 eval ---
// Error: 9-29 `latest` is not a valid major version
#import "@test/mypkg:latest": *

--- import-from-package-version-major-invalid-2 eval ---
// Error: 9-29 `-3` is not a valid major version
#import "@test/mypkg:-3.0.0": *

--- import-from-package-version-missing-patch-1 eval ---
// Error: 9-26 version number is missing patch version
#import "@test/mypkg:0.3": *

--- import-from-package-version-missing-patch-2 eval ---
// Error: 9-27 version number is missing patch version
#import "@test/mypkg:0.3.": *

--- import-from-file-package-lookalike eval ---
// Error: 9-28 file not found (searched at tests/suite/scripting/#test/mypkg:1.0.0)
#import "#test/mypkg:1.0.0": *

--- import-feature-gated-item eval features() ---
// Error: 14-18 cannot import `html` because the `html` feature is not enabled
// Hint: 14-18 try enabling the `html` feature
// Hint: 14-18 see https://typst.app/help/compiler-features for more details
#import std: html

--- import-feature-gated-field eval features() ---
// Error: 18-31 cannot import `table-summary` because the `a11y-extras` feature is not enabled
// Hint: 18-31 try enabling the `a11y-extras` feature
// Hint: 18-31 see https://typst.app/help/compiler-features for more details
#import std: pdf.table-summary

--- import-deprecated-item eval ---
// Warning: 15-25 this function is useless
#import test: deprecated
// Warning: 16-26 this value is useless
#import check: deprecated

--- import-feature-gated-value eval features() ---
// Error: 16-21 cannot import `gated` because the `html` feature is not enabled
// Hint: 16-21 try enabling the `html` feature
// Hint: 16-21 see https://typst.app/help/compiler-features for more details
#import check: gated

--- import-feature-gated-field-of-type eval features() ---
// Error: 15-20 cannot import `gated` because the `html` feature is not enabled
// Hint: 15-20 try enabling the `html` feature
// Hint: 15-20 see https://typst.app/help/compiler-features for more details
#import test: gated

--- import-feature-gated-wildcard-unused eval features() ---
#let func() = {
  import check: *
}

--- import-feature-gated-wildcard-shadowed eval features() ---
#let gated() = {}
#let func() = {
  import check: *
  gated()
}
#func()

--- import-feature-gated-wildcard-used eval features() ---
#let func() = {
  import check: *
  // Error: 3-8 unknown variable `gated`
  gated()
}
#func()

--- issue-7393-import-error-string-unclosed eval ---
// More dedicated tests for this are in `crates/typst-syntax/src/reparser.rs`
// Error: 1:9-3:1 unclosed string
#import "@preview/unify:0.1.0

--- issue-7393-import-error-string-unclosed-newlines eval ---
// Error: 1:9-5:1 unclosed string
#import "a
b
c

--- issue-7393-import-error-extra-quote eval ---
// Error: 1:31-4:1 unclosed string
#import "@preview/unify:0.1.0""a
b
c
