//! Tests for the syntax this fork adds to Typst: `match` expressions,
//! or-patterns, typed patterns, `is` type hints, and the `is`, `is not`, and
//! `|` operators.

use typstyle_core::{Config, Typstyle};

/// Formats the input at the given width and checks the output and that
/// formatting it again changes nothing.
#[track_caller]
fn check(width: usize, input: &str, expected: &str) {
    let typstyle = Typstyle::new(Config::new().with_width(width));
    let output = typstyle.format_text(input).render().unwrap();
    assert_eq!(output, expected);
    assert_eq!(typstyle.format_text(&output).render().unwrap(), output);
}

#[test]
fn match_stays_flat_when_it_fits() {
    check(
        80,
        "#let f(x)=match x{0=>\"zero\",_=>\"many\"}",
        "#let f(x) = match x { 0 => \"zero\", _ => \"many\" }\n",
    );
    check(
        80,
        "#let x=match 1{_=>match 2{_=>3}}",
        "#let x = match 1 { _ => match 2 { _ => 3 } }\n",
    );
}

#[test]
fn match_breaks_into_one_arm_per_line() {
    let expected = "\
#let f(x) = match x {
  0 => \"zero\",
  1 | 2 => \"small\",
  n if n < 0 => \"negative\",
  _ => \"many\",
}
";
    check(
        30,
        "#let f(x)=match x{0=>\"zero\",1|2=>\"small\",n if n < 0=>\"negative\",_=>\"many\"}",
        expected,
    );
    // A line break after the brace keeps the arms broken, like other lists.
    check(
        80,
        "#let f(x) = match x {\n0 => \"zero\", _ => \"many\"}",
        "\
#let f(x) = match x {
  0 => \"zero\",
  _ => \"many\",
}
",
    );
}

#[test]
fn match_patterns_and_guards() {
    check(
        80,
        "#let f(x)=match x{n is int if n>0=>n,s is str=>s,(a,..rest)=>a,(x:y)=>y,_=>none}",
        "\
#let f(x) = match x {
  n is int if n > 0 => n,
  s is str => s,
  (a, ..rest) => a,
  (x: y) => y,
  _ => none,
}
",
    );
}

#[test]
fn match_keeps_comments() {
    let input = "\
#let f(x) = match x { // first
  0 => \"a\", /* zero */
  // own line
  _ => \"b\",
}
";
    check(
        80,
        input,
        "\
#let f(x) = match x {
  // first
  0 => \"a\", /* zero */
  // own line
  _ => \"b\",
}
",
    );
}

#[test]
fn match_arm_bodies_are_not_wrapped() {
    check(
        40,
        "#let f = x => match x { 0 => \"aaaaaaaaaaaa\", _ => \"bbbbbbbbbbbbbbbb\" }",
        "\
#let f = x => match x {
  0 => \"aaaaaaaaaaaa\",
  _ => \"bbbbbbbbbbbbbbbb\",
}
",
    );
    check(
        80,
        "#{ let x = match 1 { 1 => { let a = 2; a } , _ => none } }",
        "\
#{
  let x = match 1 {
    1 => {
      let a = 2
      a
    },
    _ => none,
  }
}
",
    );
}

#[test]
fn type_hints_on_parameters() {
    check(
        80,
        "#let f(x is float:1,..args is int)=x\n#let add=(x is int,y is int)=>x+y\n#let k(x is \"left\"|\"right\")=x",
        "\
#let f(x is float: 1, ..args is int) = x
#let add = (x is int, y is int) => x + y
#let k(x is \"left\" | \"right\") = x
",
    );
}

#[test]
fn type_operators() {
    check(
        80,
        "#let y=x is not str and x is int|none",
        "#let y = x is not str and x is int | none\n",
    );
    check(80, "#let y = x not in (1, 2)", "#let y = x not in (1, 2)\n");
}
