// Use the resolved dependency ref. so the link matches the compiler.
#let hayagriva = toml(stdx.cargo-lock).package.find(
  package => package.name == "hayagriva",
)

#let hayagriva-ref = if hayagriva.source.starts-with("git+") {
  hayagriva.source.split("#").last()
} else {
  "v" + hayagriva.version
}

#let hayagriva-format = (
  "https://github.com/typst/hayagriva/blob/"
    + hayagriva-ref
    + "/docs/file-format.md"
)
