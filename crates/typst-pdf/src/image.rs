use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock, OnceLock};

use ecow::eco_format;
use image::{DynamicImage, EncodableLayout, GenericImageView, Rgba};
use krilla::configure::PdfVersion;
use krilla::image::{BitsPerComponent, CustomImage, ImageColorspace};
use krilla::pdf::PdfDocument;
use krilla::surface::Surface;
use krilla_svg::{SurfaceExt, SvgSettings};
use moxcms::{ColorProfile, Layout, ToneReprCurve, TransformOptions};
use typst_library::diag::{At, SourceResult, warning};
use typst_library::foundations::Smart;
use typst_library::layout::{Abs, Angle, Ratio, Size, Transform};
use typst_library::visualize::{
    ExchangeFormat, Image, ImageKind, ImageScaling, PdfImage, RasterFormat, RasterImage,
};
use typst_syntax::Span;
use typst_utils::defer;

use crate::convert::{FrameContext, GlobalContext};
use crate::tags;
use crate::util::{SizeExt, TransformExt};

static SRGB_PROFILE: LazyLock<ColorProfile> = LazyLock::new(ColorProfile::new_srgb);

static SGREY_PROFILE: LazyLock<ColorProfile> = LazyLock::new(|| {
    let mut profile = ColorProfile::new_gray_with_gamma(1.0);
    profile.gray_trc = Some(ToneReprCurve::Parametric(vec![
        2.4,
        1.0 / 1.055,
        0.055 / 1.055,
        1.0 / 12.92,
        0.04045,
    ]));
    profile
});

#[typst_macros::time(name = "handle image")]
pub(crate) fn handle_image(
    gc: &mut GlobalContext,
    fc: &mut FrameContext,
    surface: &mut Surface,
    image: &Image,
    size: Size,
    span: Span,
) -> SourceResult<()> {
    surface.push_transform(&fc.state().transform().to_krilla());
    surface.set_location(span.into_raw());
    let mut surface = defer(surface, |s| {
        s.pop();
        s.reset_location();
    });

    let interpolate = image.scaling() == Smart::Custom(ImageScaling::Smooth);

    gc.image_spans.insert(span);

    let mut handle = tags::image(gc, fc, &mut surface, image, size);
    let surface = handle.surface();

    match image.kind() {
        ImageKind::Raster(raster) => {
            let pdf_version = gc.options.version();
            let (image, is_raw_jpeg, icc_fallback) =
                convert_raster(raster.clone(), interpolate, pdf_version)
                    .map_err(|err| eco_format!("failed to process image ({err})"))
                    .at(span)?;

            if let Some((major, minor, converted_to)) = icc_fallback {
                let target = pdf_version.as_str();
                let hint = if (major, minor) <= (4, 3) {
                    "raise the export target PDF version to preserve the original ICC profile"
                } else {
                    "convert the image to an earlier ICC profile to embed it directly"
                };
                let diag = match converted_to {
                    Some(space) => warning!(
                        span,
                        "ICC {major}.{minor} profile is not supported in {target}, converted image to {space}";
                        hint: "{hint}";
                    ),
                    None => warning!(
                        span,
                        "ICC {major}.{minor} profile is not supported in {target} and was omitted";
                        hint: "colors may appear inaccurate in the exported PDF";
                        hint: "{hint}";
                    ),
                };
                gc.warn(diag);
            }

            let (exif_transform, new_size) = if is_raw_jpeg {
                exif_transform(raster, size)
            } else {
                (Transform::identity(), size)
            };
            surface.push_transform(&exif_transform.to_krilla());
            let mut surface = defer(surface, |s| s.pop());

            if !gc.image_to_spans.contains_key(&image) {
                gc.image_to_spans.insert(image.clone(), span);
            }

            if let Some(size) = new_size.to_krilla() {
                surface.draw_image(image, size);
            }
        }
        ImageKind::Svg(svg) => {
            if let Some(size) = size.to_krilla() {
                surface.draw_svg(
                    svg.tree(),
                    size,
                    SvgSettings { embed_text: true, ..Default::default() },
                );
            }
        }
        ImageKind::Pdf(pdf) => {
            if let Some(size) = size.to_krilla() {
                surface.draw_pdf_page(&convert_pdf(pdf), size, pdf.page_index());
            }
        }
    }

    Ok(())
}

/// A wrapper around `RasterImage` so that we can implement `CustomImage`.
#[derive(Clone)]
struct PdfRasterImage(Arc<PdfRasterImageInner>);

/// The internal representation of a [`PdfRasterImage`].
struct PdfRasterImageInner {
    /// The original, underlying raster image.
    raster: RasterImage,
    /// Pre-converted 8-bit color samples when the ICC profile is unsupported by
    /// the target PDF version.
    converted_color: Option<Vec<u8>>,
    /// The alpha channel of the raster image, if existing.
    alpha_channel: OnceLock<Option<Vec<u8>>>,
    /// A (potentially) converted version of the dynamic image stored `raster` that is
    /// guaranteed to either be in luma8 or rgb8, and thus can be used for the
    /// `color_channel` method of `CustomImage`.
    actual_dynamic: OnceLock<Arc<DynamicImage>>,
}

impl PdfRasterImage {
    /// Wraps a raster image.
    pub fn new(raster: RasterImage, converted_color: Option<Vec<u8>>) -> Self {
        Self(Arc::new(PdfRasterImageInner {
            raster,
            converted_color,
            alpha_channel: OnceLock::new(),
            actual_dynamic: OnceLock::new(),
        }))
    }
}

impl Hash for PdfRasterImage {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // `alpha_channel` and `actual_dynamic` are generated from the underlying
        // `RasterImage`, and `converted_color` is deterministically derived from
        // `raster` when present. Since `raster` is prehashed, this is very cheap.
        self.0.raster.hash(state);
        self.0.converted_color.is_some().hash(state);
    }
}

impl CustomImage for PdfRasterImage {
    fn color_channel(&self) -> &[u8] {
        if let Some(converted) = &self.0.converted_color {
            return converted;
        }

        self.0
            .actual_dynamic
            .get_or_init(|| {
                let dynamic = self.0.raster.dynamic();
                let channel_count = dynamic.color().channel_count();

                match (dynamic.as_ref(), channel_count) {
                    // Pure luma8 or rgb8 image, can use it directly.
                    (DynamicImage::ImageLuma8(_), _) => dynamic.clone(),
                    (DynamicImage::ImageRgb8(_), _) => dynamic.clone(),
                    // Grey-scale image, convert to luma8.
                    (_, 1 | 2) => Arc::new(DynamicImage::ImageLuma8(dynamic.to_luma8())),
                    // Anything else, convert to rgb8.
                    _ => Arc::new(DynamicImage::ImageRgb8(dynamic.to_rgb8())),
                }
            })
            .as_bytes()
    }

    fn alpha_channel(&self) -> Option<&[u8]> {
        self.0
            .alpha_channel
            .get_or_init(|| {
                self.0.raster.dynamic().color().has_alpha().then(|| {
                    self.0
                        .raster
                        .dynamic()
                        .pixels()
                        .map(|(_, _, Rgba([_, _, _, a]))| a)
                        .collect()
                })
            })
            .as_ref()
            .map(|v| &**v)
    }

    fn bits_per_component(&self) -> BitsPerComponent {
        BitsPerComponent::Eight
    }

    fn size(&self) -> (u32, u32) {
        (self.0.raster.width(), self.0.raster.height())
    }

    fn icc_profile(&self) -> Option<&[u8]> {
        if self.0.converted_color.is_some() {
            return None;
        }

        if has_embeddable_custom_icc(self.0.raster.dynamic()) {
            self.0.raster.icc().map(|b| b.as_bytes())
        } else {
            // In all other cases, the dynamic will be converted into RGB8 or LUMA8, so the ICC
            // profile may become invalid, and thus we don't include it.
            None
        }
    }

    fn color_space(&self) -> ImageColorspace {
        // Remember that we convert all images to either RGB or luma.
        if self.0.raster.dynamic().color().has_color() {
            ImageColorspace::Rgb
        } else {
            ImageColorspace::Luma
        }
    }
}

fn has_embeddable_custom_icc(dynamic: &DynamicImage) -> bool {
    matches!(
        dynamic,
        DynamicImage::ImageLuma8(_)
            | DynamicImage::ImageLumaA8(_)
            | DynamicImage::ImageRgb8(_)
            | DynamicImage::ImageRgba8(_)
    )
}

type IccFallback = (u8, u8, Option<&'static str>);

#[comemo::memoize]
fn convert_raster(
    raster: RasterImage,
    interpolate: bool,
    pdf_version: PdfVersion,
) -> Result<(krilla::image::Image, bool, Option<IccFallback>), String> {
    let is_jpg = raster.format() == RasterFormat::Exchange(ExchangeFormat::Jpg);
    let mut icc_fallback = None;
    let mut strip_icc = false;

    if let Some(icc_bytes) = raster.icc()
        && (is_jpg || has_embeddable_custom_icc(raster.dynamic()))
        && let Some((major, minor, components)) = parse_icc_header(icc_bytes.as_bytes())
        && (major, minor) > max_icc_version(pdf_version)
    {
        let target_space = match (components, raster.dynamic().color().has_color()) {
            (3, true) => Some(ImageColorspace::Rgb),
            (1, false) => Some(ImageColorspace::Luma),
            (4, _) if is_jpg => Some(ImageColorspace::Cmyk),
            _ => None,
        };

        if let Some(space) = target_space {
            if let Some(converted) =
                convert_to_fallback(raster.dynamic(), icc_bytes.as_bytes(), space)
            {
                let name = match space {
                    ImageColorspace::Rgb => "sRGB",
                    ImageColorspace::Luma => "sGrey",
                    ImageColorspace::Cmyk => unreachable!(),
                };
                let image = krilla::image::Image::from_custom(
                    PdfRasterImage::new(raster, Some(converted)),
                    interpolate,
                )?;
                return Ok((image, false, Some((major, minor, Some(name)))));
            }

            strip_icc = true;
            icc_fallback = Some((major, minor, None));
        }
    }

    if is_jpg {
        let image_data: Arc<dyn AsRef<[u8]> + Send + Sync> =
            Arc::new(raster.data().clone());
        let icc_profile = (!strip_icc).then(|| raster.icc()).flatten().map(|i| {
            let i: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(i.clone());
            i.into()
        });

        let image = krilla::image::Image::from_jpeg_with_icc(
            image_data.into(),
            icc_profile,
            interpolate,
        )?;
        Ok((image, true, icc_fallback))
    } else {
        let image = krilla::image::Image::from_custom(
            PdfRasterImage::new(raster, None),
            interpolate,
        )?;
        Ok((image, false, icc_fallback))
    }
}

/// Parses `(major, minor, components)` from an ICC header, matching krilla.
fn parse_icc_header(data: &[u8]) -> Option<(u8, u8, u8)> {
    let major = *data.get(8)?;
    let minor = *data.get(9)? >> 4;
    let components = match data.get(16..20)? {
        b"GRAY" | b"1CLR" => 1,
        b"XYZ " | b"Lab " | b"Luv " | b"YCbr" | b"Yxy " | b"LMS " | b"RGB " | b"HSV "
        | b"HLS " | b"CMY " | b"3CLR" => 3,
        b"CMYK" | b"4CLR" => 4,
        _ => return None,
    };
    Some((major, minor, components))
}

/// Maximum ICC `(major, minor)` version supported per PDF version (matches krilla).
fn max_icc_version(pdf_version: PdfVersion) -> (u8, u8) {
    match pdf_version {
        PdfVersion::Pdf14 => (2, 3),
        PdfVersion::Pdf15 => (4, 0),
        PdfVersion::Pdf16 => (4, 1),
        PdfVersion::Pdf17 => (4, 2),
        PdfVersion::Pdf20 => (4, 3),
    }
}

/// Converts 8-bit image color samples to krilla's fallback sRGB or sGrey space.
fn convert_to_fallback(
    dynamic: &DynamicImage,
    icc: &[u8],
    color_space: ImageColorspace,
) -> Option<Vec<u8>> {
    let src = ColorProfile::new_from_slice(icc).ok()?;
    let (dst, layout) = match color_space {
        ImageColorspace::Rgb => (&*SRGB_PROFILE, Layout::Rgb),
        ImageColorspace::Luma => (&*SGREY_PROFILE, Layout::Gray),
        ImageColorspace::Cmyk => return None,
    };
    let transform = src
        .create_transform_8bit(layout, dst, layout, TransformOptions::default())
        .ok()?;

    let buf;
    let input = match (color_space, dynamic) {
        (ImageColorspace::Rgb, DynamicImage::ImageRgb8(img)) => img.as_raw(),
        (ImageColorspace::Rgb, _) => {
            buf = DynamicImage::ImageRgb8(dynamic.to_rgb8());
            buf.as_bytes()
        }
        (ImageColorspace::Luma, DynamicImage::ImageLuma8(img)) => img.as_raw(),
        (ImageColorspace::Luma, _) => {
            buf = DynamicImage::ImageLuma8(dynamic.to_luma8());
            buf.as_bytes()
        }
        (ImageColorspace::Cmyk, _) => return None,
    };

    let mut output = vec![0_u8; input.len()];
    transform.transform(input, &mut output).ok()?;
    Some(output)
}

#[comemo::memoize]
fn convert_pdf(pdf: &PdfImage) -> PdfDocument {
    PdfDocument::new(pdf.document().pdf().clone())
}

fn exif_transform(image: &RasterImage, size: Size) -> (Transform, Size) {
    // For JPEGs, we want to apply the EXIF orientation as a transformation
    // because we don't recode them. For other formats, the transform is already
    // baked into the dynamic image data.
    if image.format() != RasterFormat::Exchange(ExchangeFormat::Jpg) {
        return (Transform::identity(), size);
    }

    let base = |hp: bool, vp: bool, mut base_ts: Transform, size: Size| {
        if hp {
            // Flip horizontally in-place.
            base_ts = base_ts.pre_concat(
                Transform::scale(-Ratio::one(), Ratio::one())
                    .pre_concat(Transform::translate(-size.x, Abs::zero())),
            );
        }

        if vp {
            // Flip vertically in-place.
            base_ts = base_ts.pre_concat(
                Transform::scale(Ratio::one(), -Ratio::one())
                    .pre_concat(Transform::translate(Abs::zero(), -size.y)),
            );
        }

        base_ts
    };

    let no_flipping =
        |hp: bool, vp: bool| (base(hp, vp, Transform::identity(), size), size);

    let with_flipping = |hp: bool, vp: bool| {
        let base_ts = Transform::rotate_at(Angle::deg(90.0), Abs::zero(), Abs::zero())
            .pre_concat(Transform::scale(Ratio::one(), -Ratio::one()));
        let inv_size = Size::new(size.y, size.x);
        (base(hp, vp, base_ts, inv_size), inv_size)
    };

    match image.exif_rotation() {
        Some(2) => no_flipping(true, false),
        Some(3) => no_flipping(true, true),
        Some(4) => no_flipping(false, true),
        Some(5) => with_flipping(false, false),
        Some(6) => with_flipping(false, true),
        Some(7) => with_flipping(true, true),
        Some(8) => with_flipping(true, false),
        _ => no_flipping(false, false),
    }
}

#[cfg(test)]
mod tests {
    use typst_library::foundations::Bytes;
    use typst_library::visualize::{PixelEncoding, PixelFormat};

    use super::*;

    fn linear_icc(gray: bool, major: u8, minor: u8) -> Bytes {
        let profile = if gray {
            ColorProfile::new_gray_with_gamma(1.0)
        } else {
            let mut p = ColorProfile::new_srgb();
            let linear = ToneReprCurve::Parametric(vec![1.0]);
            p.red_trc = Some(linear.clone());
            p.green_trc = Some(linear.clone());
            p.blue_trc = Some(linear);
            p.cicp = None;
            p
        };
        let mut bytes = profile.encode().unwrap();
        bytes[8] = major;
        bytes[9] = minor << 4;
        Bytes::new(bytes)
    }

    fn pixel_raster(encoding: PixelEncoding, pixel: &[u8], icc: Bytes) -> RasterImage {
        RasterImage::new(
            Bytes::new(pixel.to_vec()),
            PixelFormat { encoding, width: 1, height: 1 },
            Smart::Custom(icc),
        )
        .unwrap()
    }

    #[test]
    fn icc_version_fallback_and_conversion() {
        // ICC 4.2 fits in PDF 1.7; ICC 4.3 converts to sRGB (128 -> 188) in PDF 1.7
        // and stays untouched in PDF 2.0.
        let rgb42 = pixel_raster(PixelEncoding::Rgb8, &[128; 3], linear_icc(false, 4, 2));
        let rgb43 = pixel_raster(PixelEncoding::Rgb8, &[128; 3], linear_icc(false, 4, 3));
        assert_eq!(convert_raster(rgb42, false, PdfVersion::Pdf17).unwrap().2, None);
        assert_eq!(
            convert_raster(rgb43.clone(), false, PdfVersion::Pdf17).unwrap().2,
            Some((4, 3, Some("sRGB")))
        );
        assert_eq!(
            convert_to_fallback(
                rgb43.dynamic(),
                rgb43.icc().unwrap().as_bytes(),
                ImageColorspace::Rgb,
            ),
            Some(vec![188; 3])
        );
        assert_eq!(convert_raster(rgb43, false, PdfVersion::Pdf20).unwrap().2, None);

        // Linear gray ICC 4.3 converts to sGrey (128 -> 188).
        let gray43 = pixel_raster(PixelEncoding::Luma8, &[128], linear_icc(true, 4, 3));
        assert_eq!(
            convert_raster(gray43.clone(), false, PdfVersion::Pdf17).unwrap().2,
            Some((4, 3, Some("sGrey")))
        );
        assert_eq!(
            convert_to_fallback(
                gray43.dynamic(),
                gray43.icc().unwrap().as_bytes(),
                ImageColorspace::Luma,
            ),
            Some(vec![188])
        );

        // Unconvertible ICC 5.0 falls back with an omitted warning instead of failing.
        let rgb50 = pixel_raster(PixelEncoding::Rgb8, &[128; 3], linear_icc(false, 5, 0));
        assert_eq!(
            convert_raster(rgb50, false, PdfVersion::Pdf17).unwrap().2,
            Some((5, 0, None))
        );
    }
}
