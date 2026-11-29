// Use the resolved dependency version so the link matches the compiler.
#let hayagriva-version = toml(stdx.cargo-lock).package.find(
  package => package.name == "hayagriva",
).version

#let hayagriva-format = (
  "https://github.com/typst/hayagriva/blob/v"
    + hayagriva-version
    + "/docs/file-format.md"
)
