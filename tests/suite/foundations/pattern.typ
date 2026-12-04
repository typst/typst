// Test pattern values, which `|` creates from values that aren't all
// selectors.

--- pattern-type eval ---
#test(repr(type(int | none)), "pattern")

--- pattern-repr eval ---
#test(repr(int | none), "int | none")
#test(repr("left" | "right" | auto), "\"left\" | \"right\" | auto")
#test(repr(int | heading), "int | heading")
#test(repr(int | heading.where(level: 1)), "int | heading.where(level: 1)")

--- pattern-flattened eval ---
// Unions never nest.
#test(repr((int | none) | (str | auto)), "int | none | str | auto")
#test(repr(int | (heading | strong)), "int | heading | strong")

--- pattern-equality eval ---
#test(int | none, int | none)
#test(int | none == none | int, false)
#test((int | none) | str, int | (none | str))
