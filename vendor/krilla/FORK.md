# Vendored krilla

This directory holds the `krilla` and `krilla-svg` crates from
<https://github.com/LaurenzV/krilla> at revision
`09cd8eb1c527f1b4afbe145e40288f8d59b4529c` (version 0.8.2), the revision the
workspace `Cargo.toml` names. The workspace replaces the Git dependency with
this copy through a `[patch]` section, so `Cargo.toml` keeps naming the
upstream revision the copy started from.

Only the two crates the fork builds are kept. Upstream's examples, codegen,
test suite, and reference files are left out.

## Changes against upstream

Each change is a separate commit that touches `vendor/krilla` and is listed
here. To move to a newer upstream revision, copy the new crates over this
directory and reapply the commits. The crates are outside the workspace and
keep upstream's default `rustfmt` style, so format them with
`rustfmt --config-path` pointing at an empty `rustfmt.toml`, not with the
workspace settings. Leave `tagging/generated.rs` unformatted, as upstream's
code generator writes it.

- **Custom output intent.** `SerializeSettings::output_intent` takes a CMYK
  ICC profile with its output condition. krilla writes it as a `GTS_PDFX`
  output intent, and also as `GTS_PDFA1` when a PDF/A validator is active.
  Both intents share one `DestOutputProfile` stream. Without a custom intent,
  PDF/A still gets the old sRGB intent, written byte for byte as before.
  With a CMYK intent, RGB colors keep their ICC profile even where krilla
  would otherwise prefer `DeviceRGB`, because device RGB is only allowed
  under an RGB output intent.
- **PostScript function ranges.** Sweep and linear PostScript functions
  declared three output ranges no matter the color space. They now declare
  one range per color component, so gray and CMYK conic gradients are valid.
- **PDF/X-4 validator.** `Validator::X(Print::X4)` and
  `ConfigurationBuilder::with_print_validator`. It requires the custom output
  intent (`ValidationError::MissingOutputIntent`), forbids annotations
  (`ValidationError::Annotation`), embedded files, and the other content
  ISO 15930-7 rules out, and limits the PDF version to 1.4 through 1.6.
  krilla writes a `TrimBox` equal to the `MediaBox` on pages that have neither
  trim nor art box, `pdfxid:GTS_PDFXVersion` (with its PDF/A extension
  schema), `xmpMM:VersionID` (default `1`), the `default` rendition class,
  and `Trapped` as `False` unless set.
- **PDF/UA-2 validator.** `Accessibility::UA2` writes `pdfuaid:part` 2 and
  `pdfuaid:rev` 2024, needs PDF 2.0, and checks the same rules as PDF/UA-1.
  Under it, `Note` tags become the PDF 2.0 `FENote` type.
  `ListNumbering::Description` writes the PDF 2.0 `Description` numbering and
  falls back to no numbering below PDF 2.0.
- **Structure references and destinations.** `TagKind::with_refs` writes the
  PDF 2.0 `Ref` entry of a structure element. A tag may refer to one that is
  serialized later, in which case its reference is reserved up front. The
  attribute lives in `generated.rs` with an ordinal after all generated ones;
  carry it over by hand when regenerating that file.
  `XyzDestination::with_structure_target` points a destination at a tag as
  well. For PDF 2.0, krilla refers to such a destination by name (generating
  one if needed) and writes its name tree value as a dictionary with both `D`
  and `SD`. Destinations are now serialized after the tag tree, so that the
  structure elements have their references. This changes no output.
