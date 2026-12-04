// How attachments currently group with implicit function calls, primes and
// fractions. Upstream reconsiders these rules on its math-syntax branch, and
// this fork keeps them as they are so that existing documents render the same.
// A rebase that changes them fails here first.

--- fork-attach-func-call-in-script eval ---
// A call directly after an attachment operator becomes the attachment.
#test($f_i(x)$, $f_(i(x))$)
#test($a^zeta(x)$, $a^(zeta(x))$)
// A number does not start a call.
#test($pi_1(Y)$, $pi_(1)(Y)$)
// A space or parentheses end the attachment.
#test($f_i (x)$, $attach(f, b: i) (x)$)
#test($f_(i)(x)$, $attach(f, b: i)(x)$)

--- fork-attach-frac-func-call eval ---
// typst/typst#7084 reverted a precedence change because of this case.
#test($1/f_a(x)$, $frac(1, f_(a(x)))$)

--- fork-attach-prime-in-script eval ---
// typst/typst#7413: a prime after a subscript attaches to the subscript.
#test($f_1'$, $f_(1')$)
#test($f_1^'$, $attach(f, b: 1, t: ')$)

--- fork-attach-frac-implicit-call eval ---
// typst/typst#8002: a number does not start an implicit call, a letter does.
#test($1/2(x+y)$, $frac(1, 2)(x+y)$)
#test($1/x(x+y)$, $frac(1, x(x+y))$)

--- fork-attach-layout paged ---
// typst/typst#9037, typst/typst#7132 and typst/typst#8882.
#set page(width: auto)
$ det^2 lim^2 sum^2 \
  {a_n}_(n in NN) {a}_(n in NN) \
  |p|^2p + n^2p \
  |p|^2 p + n^2 p $
