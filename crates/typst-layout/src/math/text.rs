use codex::styling::{MathStyle, to_style};
use ecow::EcoString;
use typst_library::diag::SourceResult;
use typst_library::foundations::StyleChain;
use typst_library::layout::{Abs, Size};
use typst_library::math::ir::{GlyphItem, MathProperties, NumberItem, TextItem};
use typst_library::math::{EquationElem, style_dtls, style_flac, style_text};
use typst_library::text::{FontInstance, TextElem};
use unicode_math_class::MathClass;

use super::MathContext;
use super::fragment::{FrameFragment, GlyphFragment};
use super::run::MathFragmentsExt;

/// Lays out a [`TextItem`].
#[typst_macros::time(name = "math text layout", span = props.span)]
pub fn layout_text(
    item: &TextItem,
    ctx: &mut MathContext,
    styles: StyleChain,
    props: &MathProperties,
) -> SourceResult<()> {
    let text = &item.text;
    let span = props.span;
    let elem = TextElem::packed(text).spanned(span);
    let text_styles = style_text(styles).unwrap_or_default();
    let styles = styles.chain(&text_styles);

    // There isn't a natural width for a paragraph in a math environment;
    // because it will be placed somewhere probably not at the left margin
    // it will overflow. So emulate an `hbox` instead and allow the
    // paragraph to extend as far as needed.
    let frame = crate::inline::layout_inline(
        ctx.engine,
        &[(&elem, styles)],
        &mut item.locator.relayout().split(),
        styles,
        Size::splat(Abs::inf()),
        false,
    )?
    .into_frame();
    ctx.push(FrameFragment::new(props, styles, frame).with_text_like(true));
    Ok(())
}

/// Lays out a [`NumberItem`].
#[typst_macros::time(name = "math number layout", span = props.span)]
pub fn layout_number(
    item: &NumberItem,
    ctx: &mut MathContext,
    styles: StyleChain,
    props: &MathProperties,
) -> SourceResult<()> {
    let text = &item.text;
    let span = props.span;
    // Small optimization for numbers. Note that this lays out slightly
    // differently to normal text and is worth re-evaluating in the future.
    let mut fragments = vec![];
    for c in text.chars() {
        if let Some(glyph) = GlyphFragment::synthetic(ctx.engine, styles, c, span) {
            ctx.record_tofu(&glyph, styles, span);
            fragments.push(glyph.into());
        }
    }
    let frame = fragments.into_frame();
    ctx.push(FrameFragment::new(props, styles, frame).with_text_like(true));
    Ok(())
}

/// Layout a single character in the math font.
#[typst_macros::time(name = "math glyph layout", span = props.span)]
pub fn layout_glyph(
    item: &GlyphItem,
    ctx: &mut MathContext,
    styles: StyleChain,
    props: &MathProperties,
) -> SourceResult<()> {
    let flac;
    let styles = if item.flac.get() {
        flac = style_flac();
        styles.chain(&flac)
    } else {
        styles
    };

    let has_dotted = item.text.chars().any(is_dotted);
    let has_dotless = item.text.chars().any(|c| try_dotless(c).is_some());
    let has_dtls = (has_dotted || has_dotless) && has_dtls_feat(ctx.font());
    if has_dotted && has_dtls {
        ctx.dotless_candidates += 1;
    }

    let dtls;
    let (styles, text): (_, EcoString) = if has_dotless && has_dtls {
        dtls = style_dtls();
        let variant = styles.get(EquationElem::variant);
        let bold = styles.get(EquationElem::bold);
        let italic = styles.get(EquationElem::italic);
        let text = item
            .text
            .chars()
            .flat_map(|mut c| {
                if let Some(d) = try_dotless(c) {
                    c = d;
                }
                to_style(c, MathStyle::select(c, variant, bold, italic))
            })
            .collect();
        (styles.chain(&dtls), text)
    } else if has_dotted && has_dtls && ctx.dotless {
        dtls = style_dtls();
        (styles.chain(&dtls), item.text.clone())
    } else {
        (styles, item.text.clone())
    };

    if let Some(mut glyph) = GlyphFragment::new(
        ctx.engine,
        &text,
        &item.stretch.get(),
        styles,
        props,
        item.class,
    ) {
        ctx.record_tofu(&glyph, styles, props.span);
        if glyph.class == MathClass::Large {
            // TeXbook p 155. Large operators are always vertically centered on
            // the axis.
            glyph.center_on_axis();
        }

        glyph.class = props.class();
        ctx.push(glyph);
    }
    Ok(())
}

/// Whether the given font has the dtls OpenType feature.
fn has_dtls_feat(font: &FontInstance) -> bool {
    font.ttf()
        .tables()
        .gsub
        .and_then(|gsub| gsub.features.index(ttf_parser::Tag::from_bytes(b"dtls")))
        .is_some()
}

/// Whether the character is a dotted i or j, possibly in a mathematical
/// alphanumeric style, for which the `dtls` OpenType feature can substitute a
/// dotless variant.
fn is_dotted(c: char) -> bool {
    // The Latin part of the Mathematical Alphanumeric Symbols block consists of
    // thirteen styles with 52 letters each: A to Z, then a to z.
    const STYLED: std::ops::RangeInclusive<u32> = 0x1D400..=0x1D6A3;
    matches!(c, 'i' | 'j' | 'ⅈ' | 'ⅉ')
        || (STYLED.contains(&(c as u32))
            && matches!((c as u32 - STYLED.start()) % 52, 34 | 35))
}

/// The non-dotless version of a dotless character that can be used with the
/// `dtls` OpenType feature.
fn try_dotless(c: char) -> Option<char> {
    match c {
        'ı' | '𝚤' => Some('i'),
        'ȷ' | '𝚥' => Some('j'),
        _ => None,
    }
}
