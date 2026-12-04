// Test the log and warn functions.

--- log-str eval ---
// Strings are displayed as they are.
// Info: 2-24 checking layout
#log("checking layout")

--- log-values eval ---
// Other values are displayed with repr, separated by commas.
// Info: 2-35 width, 2pt, (1, "a"), none
#log("width", 2pt, (1, "a"), none)

--- log-returns-none eval ---
// Info: 7-16 hi
#test(log("hi"), none)

--- log-loop eval ---
// Each distinct message from a call site is shown once.
// Info: 22-33 i, 0
// Info: 22-33 i, 1
// Info: 22-33 i, 2
#for i in range(3) { log("i", i) }
// Info: 22-33 same
#for i in range(3) { log("same") }

--- log-memoized-cache-hit paged ---
// The query makes layout run twice, and only the second iteration's
// diagnostics are kept. `f(1)` is evaluated in the first iteration and served
// from the cache in the second, so the info only appears if the cache hit
// replays it.
#let f(x) = {
  // Info: 3-14 f, 1
  log("f", x)
  x
}
#context query(heading).len()
#context f(1)
= Heading

--- log-context-iterations paged ---
// Layout runs twice, but only the converged iteration's info is shown.
// Info: 10-47 headings, 1
#context log("headings", query(heading).len())
= Heading

--- log-package eval ---
// Info: "tests/packages/logger-0.1.0/lib.typ" 2:3-2:24 package log, 1
// Warning: "tests/packages/logger-0.1.0/lib.typ" 3:3-3:29 package warning, 1
#import "@test/logger:0.1.0": report
#report(1)

--- log-no-shadowing eval ---
// The global `log` does not shadow the logarithm in `calc` or the math
// operator.
#test(calc.log(8, base: 2), 3.0)
#test($log$.body.func(), math.op)

--- warn-str eval ---
// Warning: 2-42 image missing, using placeholder
#warn("image missing, using placeholder")

--- warn-values eval ---
// Warning: 7-25 width, 2pt
#test(warn("width", 2pt), none)
