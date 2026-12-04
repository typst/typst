// Can be re-enabled once `Option::map_or_default` is stable in our MSRV.
#![allow(unstable_name_collisions)]
#![allow(clippy::incompatible_msrv)]

// Is unused in compiler versions where `Option::map_or_default` is stable.
#[allow(unused_imports)]
use typst_utils::OptionExt;

use typst_library::diag::SourceResult;
use typst_library::foundations::StyleChain;
use typst_library::layout::{Abs, Axis, Corner, Frame, Point, Size};
use typst_library::math::EquationElem;
use typst_library::math::ir::{
    MathItem, MathProperties, PRIME_CHAR, PrimesItem, ScriptColumn, ScriptsItem,
};
use typst_library::text::FontInstance;

use super::MathContext;
use super::fragment::{FrameFragment, GlyphFragment, MathFragment};

macro_rules! measure {
    ($e: ident, $attr: ident) => {
        $e.as_ref().map(|e| e.$attr()).unwrap_or_default()
    };
}

/// Lays out a [`ScriptsItem`].
#[typst_macros::time(name = "math scripts layout", span = props.span)]
pub fn layout_scripts(
    item: &ScriptsItem,
    ctx: &mut MathContext,
    styles: StyleChain,
    props: &MathProperties,
) -> SourceResult<()> {
    // Layout the top and bottom attachments early so we can measure their
    // widths, in order to calculate what the stretch size is relative to.
    let t = layout_script(ctx, &item.top, styles)?;
    let b = layout_script(ctx, &item.bottom, styles)?;
    let relative_to_width = measure!(t, width).max(measure!(b, width));
    item.base.set_stretch_relative_to(relative_to_width, Axis::X);

    let base = ctx.layout_into_fragment(&item.base, styles)?;
    let stretchy = base.is_stretchable(Axis::X);

    let mut columns = |columns: &[ScriptColumn]| {
        columns
            .iter()
            .map(|column| {
                Ok(Column {
                    sup: layout_script(ctx, &column.sup, styles)?,
                    sub: layout_script(ctx, &column.sub, styles)?,
                })
            })
            .collect::<SourceResult<Vec<_>>>()
    };
    let pre = columns(&item.pre)?;
    let post = columns(&item.post)?;

    layout_attachments(
        ctx,
        props,
        item.base.styles().unwrap_or(styles),
        base,
        stretchy,
        [t, b],
        [pre, post],
    )
}

/// Lays out a script if there is one.
fn layout_script(
    ctx: &mut MathContext,
    script: &Option<MathItem>,
    styles: StyleChain,
) -> SourceResult<Option<MathFragment>> {
    script
        .as_ref()
        .map(|s| ctx.layout_into_fragment(s, styles))
        .transpose()
}

/// A laid out superscript stacked over a subscript.
struct Column {
    sup: Option<MathFragment>,
    sub: Option<MathFragment>,
}

/// Lays out a [`PrimesItem`].
#[typst_macros::time(name = "math primes layout", span = props.span)]
pub fn layout_primes(
    item: &PrimesItem,
    ctx: &mut MathContext,
    styles: StyleChain,
    props: &MathProperties,
) -> SourceResult<()> {
    let Some(prime) =
        GlyphFragment::synthetic(ctx.engine, styles, PRIME_CHAR, props.span)
    else {
        return Ok(());
    };
    ctx.record_tofu(&prime, styles, props.span);
    let prime = MathFragment::from(prime).into_frame();
    let width = prime.width() * (item.count + 1) as f64 / 2.0;
    let mut frame = Frame::soft(Size::new(width, prime.height()));
    frame.set_baseline(prime.ascent());

    for i in 0..item.count {
        frame.push_frame(
            Point::new(prime.width() * (i as f64 / 2.0), Abs::zero()),
            prime.clone(),
        );
    }

    ctx.push(FrameFragment::new(props, styles, frame).with_text_like(true));
    Ok(())
}

/// Lay out the attachments.
fn layout_attachments(
    ctx: &mut MathContext,
    props: &MathProperties,
    styles: StyleChain,
    base: MathFragment,
    stretchy: bool,
    [t, b]: [Option<MathFragment>; 2],
    [pre, post]: [Vec<Column>; 2],
) -> SourceResult<()> {
    let (font, size) = base.font(ctx, styles);
    let cramped = styles.get(EquationElem::cramped);

    // Calculate the distance from the base's baseline to the superscripts' and
    // subscripts' baseline.
    let (tx_shift, bx_shift) =
        compute_script_shifts(&font, size, cramped, &base, pre.iter().chain(&post));

    // Calculate the distance from the base's baseline to the top attachment's
    // and bottom attachment's baseline.
    let (t_shift, b_shift) =
        compute_limit_shifts(&font, size, &base, stretchy, [t.as_ref(), b.as_ref()]);

    // Calculate the final frame height. The frame always reaches the scripts'
    // baselines.
    let mut ascent = base.ascent().max(t_shift + measure!(t, ascent)).max(tx_shift);
    let mut descent = base.descent().max(b_shift + measure!(b, descent)).max(bx_shift);
    for Column { sup, sub } in pre.iter().chain(&post) {
        ascent = ascent.max(tx_shift + measure!(sup, ascent));
        descent = descent.max(bx_shift + measure!(sub, descent));
    }
    let height = ascent + descent;

    // Calculate the vertical position of each element in the final frame.
    let base_y = ascent - base.ascent();
    let tx_y = ascent - tx_shift;
    let bx_y = ascent + bx_shift;
    let t_y = ascent - t_shift;
    let b_y = ascent + b_shift;

    // Calculate the distance each limit extends to the left and right of the
    // base's width.
    let ((t_pre_width, t_post_width), (b_pre_width, b_post_width)) =
        compute_limit_widths(&base, [t.as_ref(), b.as_ref()]);

    // `space_after_script` is extra spacing that is at the start before each
    // pre-script column, and at the end after each post-script column (see the
    // MathConstants table in the OpenType MATH spec).
    let space_after_script = font.math().space_after_script.at(size);

    // Calculate how far each column of scripts is from the base and how far
    // the columns extend beyond the base's width on either side.
    let (pre_offsets, pre_scripts_width) = compute_column_offsets(
        &base,
        pre.iter().rev(),
        (tx_shift, bx_shift),
        space_after_script,
        [Corner::TopLeft, Corner::BottomLeft],
    );
    let (post_offsets, post_scripts_width) = compute_column_offsets(
        &base,
        post.iter(),
        (tx_shift, bx_shift),
        space_after_script,
        [Corner::TopRight, Corner::BottomRight],
    );

    // Calculate the final frame width.
    let pre_width = t_pre_width.max(b_pre_width).max(pre_scripts_width);
    let base_width = base.width();
    let post_width = t_post_width.max(b_post_width).max(post_scripts_width);
    let width = pre_width + base_width + post_width;

    // Calculate the horizontal position of the base and the limits in the
    // final frame.
    let base_x = pre_width;
    let base_end = pre_width + base_width;
    let t_x = pre_width - t_pre_width;
    let b_x = pre_width - b_pre_width;

    // Create the final frame.
    let mut frame = Frame::soft(Size::new(width, height));
    frame.set_baseline(ascent);
    frame.push_frame(Point::new(base_x, base_y), base.into_frame());

    // Pushes a script given its horizontal position and the vertical position
    // of its baseline.
    let mut push = |script: Option<MathFragment>, x: Abs, y: Abs| {
        if let Some(script) = script {
            let pos = Point::new(x, y - script.ascent());
            frame.push_frame(pos, script.into_frame());
        }
    };

    // Pre-scripts are flush with the base on their right, post-scripts on
    // their left.
    for (Column { sup, sub }, [sup_x, sub_x]) in pre.into_iter().rev().zip(pre_offsets) {
        push(sup, base_x - sup_x.outer + space_after_script, tx_y);
        push(sub, base_x - sub_x.outer + space_after_script, bx_y);
    }
    for (Column { sup, sub }, [sup_x, sub_x]) in post.into_iter().zip(post_offsets) {
        push(sup, base_end + sup_x.inner, tx_y);
        push(sub, base_end + sub_x.inner, bx_y);
    }
    push(t, t_x, t_y); // upper-limit
    push(b, b_x, b_y); // lower-limit

    // Done!
    ctx.push(FrameFragment::new(props, styles, frame));
    Ok(())
}

/// Calculate where the columns of scripts on one side of the base go. Takes the
/// columns in order from the base outwards. Requires the distance from the
/// base's baseline to the scripts' baselines to kern the column next to the
/// base.
///
/// Returns where each column's superscript and subscript go, and how far the
/// columns extend beyond the base's width.
fn compute_column_offsets<'c>(
    base: &MathFragment,
    columns: impl Iterator<Item = &'c Column>,
    (sup_shift, sub_shift): (Abs, Abs),
    space_after_script: Abs,
    [sup_corner, sub_corner]: [Corner; 2],
) -> (Vec<[ScriptOffset; 2]>, Abs) {
    let mut offsets = vec![];
    let mut x = Abs::zero();
    for (i, Column { sup, sub }) in columns.enumerate() {
        // Only the column next to the base is kerned against it.
        let kern = |script: &MathFragment, shift, corner| {
            if i > 0 {
                Abs::zero()
            } else if corner == Corner::BottomRight {
                // The base's bounding box already accounts for its italic
                // correction, so we need to shift the post-subscript left by
                // the base's italic correction (see the kerning algorithm as
                // described in the OpenType MATH spec).
                math_kern(base, script, shift, corner) - base.italics_correction()
            } else {
                math_kern(base, script, shift, corner)
            }
        };

        let offset = |script: &Option<MathFragment>, shift, corner| {
            script.as_ref().map(|script| {
                let kern = kern(script, shift, corner);
                ScriptOffset {
                    inner: x + kern,
                    outer: x + (space_after_script + script.width() + kern),
                }
            })
        };

        let column =
            [offset(sup, sup_shift, sup_corner), offset(sub, sub_shift, sub_corner)];
        x = column
            .iter()
            .flatten()
            .map(|offset| offset.outer)
            .reduce(Abs::max)
            .unwrap_or(x + space_after_script);
        offsets.push(column.map(Option::unwrap_or_default));
    }
    (offsets, x.max(Abs::zero()))
}

/// Where a script goes relative to the edge of the base it is next to.
#[derive(Default, Copy, Clone)]
struct ScriptOffset {
    /// The distance from the base to the script's edge facing the base.
    inner: Abs,
    /// The distance from the base to the script's other edge, plus
    /// `space_after_script`.
    outer: Abs,
}

/// Calculate the distance each limit extends beyond the base's width, in each
/// direction. Can be a negative value if the limit does not extend beyond the
/// base's width, indicating how far into the base's width the limit extends.
/// Returns 2 tuples of two lengths, each first containing the distance the
/// limit extends leftward beyond the base's width and second containing the
/// distance the limit extends rightward beyond the base's width. The first
/// tuple is for the upper-limit, and the second is for the lower-limit.
fn compute_limit_widths(
    base: &MathFragment,
    [t, b]: [Option<&MathFragment>; 2],
) -> ((Abs, Abs), (Abs, Abs)) {
    // The upper- (lower-) limit is shifted to the right (left) of the base's
    // center by half the base's italic correction.
    let delta = base.italics_correction() / 2.0;

    let t_widths = t.map_or_default(|t| {
        let half = (t.width() - base.width()) / 2.0;
        (half - delta, half + delta)
    });

    let b_widths = b.map_or_default(|b| {
        let half = (b.width() - base.width()) / 2.0;
        (half + delta, half - delta)
    });

    (t_widths, b_widths)
}

/// Calculate the distance from the base's baseline to each limit's baseline.
/// Returns two lengths, the first being the distance to the upper-limit's
/// baseline and the second being the distance to the lower-limit's baseline.
fn compute_limit_shifts(
    font: &FontInstance,
    font_size: Abs,
    base: &MathFragment,
    stretchy: bool,
    [t, b]: [Option<&MathFragment>; 2],
) -> (Abs, Abs) {
    // `upper_gap_min` and `lower_gap_min` give gaps to the descender and
    // ascender of the limits respectively, whereas `upper_rise_min` and
    // `lower_drop_min` give gaps to each limit's baseline (see the
    // MathConstants table in the OpenType MATH spec).
    let t_shift = t.map_or_default(|t| {
        if stretchy {
            let top_shift_up = font.math().stretch_stack_top_shift_up.at(font_size);
            let gap_above_min = font.math().stretch_stack_gap_above_min.at(font_size);
            let gap = (top_shift_up - base.ascent() - t.descent()).max(gap_above_min);
            base.ascent() + gap + t.descent()
        } else {
            let upper_gap_min = font.math().upper_limit_gap_min.at(font_size);
            let upper_rise_min = font.math().upper_limit_baseline_rise_min.at(font_size);
            base.ascent() + upper_rise_min.max(upper_gap_min + t.descent())
        }
    });

    let b_shift = b.map_or_default(|b| {
        if stretchy {
            let bottom_shift_down =
                font.math().stretch_stack_bottom_shift_down.at(font_size);
            let gap_below_min = font.math().stretch_stack_gap_below_min.at(font_size);
            let gap =
                (bottom_shift_down - base.descent() - b.ascent()).max(gap_below_min);
            base.descent() + gap + b.ascent()
        } else {
            let lower_gap_min = font.math().lower_limit_gap_min.at(font_size);
            let lower_drop_min = font.math().lower_limit_baseline_drop_min.at(font_size);
            base.descent() + lower_drop_min.max(lower_gap_min + b.ascent())
        }
    });

    (t_shift, b_shift)
}

/// Calculate the distance from the base's baseline to each script's baseline.
/// Returns two lengths, the first being the distance to the superscripts'
/// baseline and the second being the distance to the subscripts' baseline.
fn compute_script_shifts<'c>(
    font: &FontInstance,
    font_size: Abs,
    cramped: bool,
    base: &MathFragment,
    columns: impl Iterator<Item = &'c Column> + Clone,
) -> (Abs, Abs) {
    let sup_shift_up = (if cramped {
        font.math().superscript_shift_up_cramped
    } else {
        font.math().superscript_shift_up
    })
    .at(font_size);

    let sup_bottom_min = font.math().superscript_bottom_min.at(font_size);
    let sup_bottom_max_with_sub =
        font.math().superscript_bottom_max_with_subscript.at(font_size);
    let sup_drop_max = font.math().superscript_baseline_drop_max.at(font_size);
    let gap_min = font.math().sub_superscript_gap_min.at(font_size);
    let sub_shift_down = font.math().subscript_shift_down.at(font_size);
    let sub_top_max = font.math().subscript_top_max.at(font_size);
    let sub_drop_min = font.math().subscript_baseline_drop_min.at(font_size);

    let mut shift_up = Abs::zero();
    let mut shift_down = Abs::zero();
    let is_text_like = base.is_text_like();

    let sups = columns.clone().filter_map(|column| column.sup.as_ref());
    let subs = columns.clone().filter_map(|column| column.sub.as_ref());

    if let Some(descent) = sups.map(|sup| sup.descent()).reduce(Abs::max) {
        let ascent = base.base_ascent();
        shift_up = shift_up
            .max(sup_shift_up)
            .max(if is_text_like { Abs::zero() } else { ascent - sup_drop_max })
            .max(sup_bottom_min + descent);
    }

    if let Some(ascent) = subs.map(|sub| sub.ascent()).reduce(Abs::max) {
        let descent = base.base_descent();
        shift_down = shift_down
            .max(sub_shift_down)
            .max(if is_text_like { Abs::zero() } else { descent + sub_drop_min })
            .max(ascent - sub_top_max);
    }

    for column in columns {
        if let Column { sup: Some(sup), sub: Some(sub) } = column {
            let sup_bottom = shift_up - sup.descent();
            let sub_top = sub.ascent() - shift_down;
            let gap = sup_bottom - sub_top;
            if gap >= gap_min {
                continue;
            }

            let increase = gap_min - gap;
            let sup_only =
                (sup_bottom_max_with_sub - sup_bottom).clamp(Abs::zero(), increase);
            let rest = (increase - sup_only) / 2.0;
            shift_up += sup_only + rest;
            shift_down += rest;
        }
    }

    (shift_up, shift_down)
}

/// Calculate the kerning value for a script with respect to the base. A
/// positive value means shifting the script further away from the base, whereas
/// a negative value means shifting the script closer to the base. Requires the
/// distance from the base's baseline to the script's baseline, as well as the
/// script's corner (tl, tr, bl, br).
fn math_kern(base: &MathFragment, script: &MathFragment, shift: Abs, pos: Corner) -> Abs {
    // This process is described under the MathKernInfo table in the OpenType
    // MATH spec.

    let (corr_height_top, corr_height_bot) = match pos {
        // Calculate two correction heights for superscripts:
        // - The distance from the superscript's baseline to the top of the
        //   base's bounding box.
        // - The distance from the base's baseline to the bottom of the
        //   superscript's bounding box.
        Corner::TopLeft | Corner::TopRight => {
            (base.ascent() - shift, shift - script.descent())
        }
        // Calculate two correction heights for subscripts:
        // - The distance from the base's baseline to the top of the
        //   subscript's bounding box.
        // - The distance from the subscript's baseline to the bottom of the
        //   base's bounding box.
        Corner::BottomLeft | Corner::BottomRight => {
            (script.ascent() - shift, shift - base.descent())
        }
    };

    // Calculate the sum of kerning values for each correction height.
    let summed_kern = |height| {
        let base_kern = base.kern_at_height(pos, height);
        let attach_kern = script.kern_at_height(pos.inv(), height);
        base_kern + attach_kern
    };

    // Take the smaller kerning amount (and so the larger value). Note that
    // there is a bug in the spec (as of 2024-08-15): it says to take the
    // minimum of the two sums, but as the kerning value is usually negative it
    // really means the smaller kern. The current wording of the spec could
    // result in glyphs colliding.
    summed_kern(corr_height_top).max(summed_kern(corr_height_bot))
}
