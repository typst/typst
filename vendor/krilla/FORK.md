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
directory and reapply the commits.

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
