use std::fmt::{self, Debug, Formatter};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use ecow::eco_format;
use moxcms::{
    CmsError, ColorProfile, DataColorSpace, Layout, TransformF32Executor,
    TransformOptions,
};

use crate::diag::StrResult;
use crate::foundations::{Bytes, Cast};
use crate::visualize::{Cmyk, ProcessColor};

/// How colors outside the gamut of an output profile are mapped into it.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Hash, Cast)]
pub enum RenderingIntent {
    /// Compresses the whole color range so that relations between colors are
    /// kept. Best suited for photographic content.
    Perceptual,
    /// Keeps colors that the output device can reproduce exactly as they are
    /// and clips the others to the nearest reproducible color. White is mapped
    /// to the paper white.
    #[default]
    RelativeColorimetric,
    /// Favors vivid colors over accurate hues. Suited for business graphics.
    Saturation,
    /// Like relative colorimetric, but simulates the paper white instead of
    /// mapping white to it.
    AbsoluteColorimetric,
}

impl RenderingIntent {
    fn to_moxcms(self) -> moxcms::RenderingIntent {
        match self {
            Self::Perceptual => moxcms::RenderingIntent::Perceptual,
            Self::RelativeColorimetric => moxcms::RenderingIntent::RelativeColorimetric,
            Self::Saturation => moxcms::RenderingIntent::Saturation,
            Self::AbsoluteColorimetric => moxcms::RenderingIntent::AbsoluteColorimetric,
        }
    }
}

/// An ICC profile that describes the CMYK output device of a print job.
#[derive(Clone)]
pub struct OutputProfile {
    data: Bytes,
    profile: Arc<ColorProfile>,
}

impl OutputProfile {
    /// Parses an ICC profile and checks that it describes a CMYK device.
    pub fn new(data: Bytes) -> StrResult<Self> {
        let profile = ColorProfile::new_from_slice(&data)
            .map_err(|err| eco_format!("failed to read output profile ({err})"))?;
        if profile.color_space != DataColorSpace::Cmyk {
            return Err(eco_format!(
                "output profile must describe a CMYK device, but describes {:?}",
                profile.color_space,
            ));
        }
        Ok(Self { data, profile: Arc::new(profile) })
    }

    /// The raw bytes of the profile.
    pub fn data(&self) -> &Bytes {
        &self.data
    }

    /// Creates a transform from or to this profile, falling back to the
    /// perceptual tables when the profile lacks those for the requested
    /// intent. The ICC specification prescribes this fallback.
    fn transform(
        &self,
        intent: RenderingIntent,
        create: impl Fn(TransformOptions) -> Result<Arc<TransformF32Executor>, CmsError>,
    ) -> Result<Arc<TransformF32Executor>, CmsError> {
        let options = |intent: RenderingIntent| TransformOptions {
            rendering_intent: intent.to_moxcms(),
            ..TransformOptions::default()
        };
        create(options(intent)).or_else(|err| match err {
            CmsError::UnsupportedLutRenderingIntent(_) => {
                create(options(RenderingIntent::Perceptual))
            }
            err => Err(err),
        })
    }
}

impl Debug for OutputProfile {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "OutputProfile({} bytes)", self.data.len())
    }
}

impl Hash for OutputProfile {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.data.hash(state);
    }
}

impl Eq for OutputProfile {}

impl PartialEq for OutputProfile {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

/// Converts process colors into the CMYK space of an output device.
#[derive(Clone)]
pub struct CmykConversion {
    profile: OutputProfile,
    intent: RenderingIntent,
    from_srgb: Arc<TransformF32Executor>,
}

impl CmykConversion {
    /// Prepares the conversion. Fails if the profile has no tables for
    /// converting into the device space.
    pub fn new(profile: &OutputProfile, intent: RenderingIntent) -> StrResult<Self> {
        let srgb = ColorProfile::new_srgb();
        let from_srgb = profile
            .transform(intent, |options| {
                srgb.create_transform_f32(
                    Layout::Rgb,
                    &profile.profile,
                    Layout::Rgba,
                    options,
                )
            })
            .map_err(|err| {
                eco_format!("output profile cannot convert colors to CMYK ({err})")
            })?;
        Ok(Self { profile: profile.clone(), intent, from_srgb })
    }

    /// Converts a color into device CMYK, returning it with its opacity.
    ///
    /// CMYK colors are already device colors and stay unchanged. Gray colors
    /// use only black ink, which keeps black text free of registration
    /// problems. All other colors go through the profile.
    pub fn convert(&self, color: ProcessColor) -> (Cmyk, f32) {
        let alpha = color.alpha().unwrap_or(1.0);
        let cmyk = match color {
            ProcessColor::Cmyk(cmyk) => cmyk,
            ProcessColor::Luma(luma) => Cmyk {
                c: 0.0,
                m: 0.0,
                y: 0.0,
                k: 1.0 - luma.luma.clamp(0.0, 1.0),
            },
            color => {
                // Colors from wider spaces can lie outside of sRGB. Such colors
                // are clipped before they enter the profile.
                let rgb = color.to_rgb();
                let input = [rgb.red, rgb.green, rgb.blue].map(|v| v.clamp(0.0, 1.0));
                let mut out = [0.0; 4];
                self.from_srgb
                    .transform(&input, &mut out)
                    .expect("transform accepts one RGB pixel");
                let [c, m, y, k] = out.map(|v| v.clamp(0.0, 1.0));
                Cmyk { c, m, y, k }
            }
        };
        (cmyk, alpha)
    }
}

impl Debug for CmykConversion {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        f.debug_struct("CmykConversion")
            .field("profile", &self.profile)
            .field("intent", &self.intent)
            .finish()
    }
}

impl Hash for CmykConversion {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.profile.hash(state);
        self.intent.hash(state);
    }
}

impl Eq for CmykConversion {}

impl PartialEq for CmykConversion {
    fn eq(&self, other: &Self) -> bool {
        self.profile == other.profile && self.intent == other.intent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visualize::{Luma, Rgb};

    const SYNTHETIC: &[u8] = include_bytes!("../../../../tests/data/synthetic-cmyk.icc");

    fn synthetic() -> OutputProfile {
        OutputProfile::new(Bytes::new(SYNTHETIC)).unwrap()
    }

    fn conversion() -> CmykConversion {
        CmykConversion::new(&synthetic(), RenderingIntent::RelativeColorimetric).unwrap()
    }

    fn rgb(r: f32, g: f32, b: f32, a: f32) -> ProcessColor {
        ProcessColor::Rgb(Rgb::new(r, g, b, a))
    }

    fn approx(cmyk: Cmyk) -> [i32; 4] {
        [cmyk.c, cmyk.m, cmyk.y, cmyk.k].map(|v| (v * 100.0).round() as i32)
    }

    #[test]
    fn test_output_profile_rejects_non_cmyk() {
        let srgb = ColorProfile::new_srgb().encode().unwrap();
        let err = OutputProfile::new(Bytes::new(srgb)).unwrap_err();
        assert!(err.contains("must describe a CMYK device"), "{err}");
        assert!(OutputProfile::new(Bytes::new(b"no icc")).is_err());
    }

    #[test]
    fn test_conversion_requires_device_tables() {
        let profile = OutputProfile::new(Bytes::new(typst_assets::icc::CMYK_TO_XYZ));
        let err = CmykConversion::new(&profile.unwrap(), RenderingIntent::Perceptual)
            .unwrap_err();
        assert!(err.contains("cannot convert colors to CMYK"), "{err}");
    }

    #[test]
    fn test_conversion_goes_through_profile() {
        let (cmyk, alpha) = conversion().convert(rgb(0.7529, 0.2235, 0.1686, 0.5));
        assert_eq!(approx(cmyk), [11, 96, 98, 32]);
        assert_eq!(alpha, 0.5);
    }

    #[test]
    fn test_conversion_keeps_cmyk_and_puts_gray_on_black_ink() {
        let cmyk = Cmyk { c: 0.1, m: 0.2, y: 0.3, k: 0.4 };
        assert_eq!(conversion().convert(ProcessColor::Cmyk(cmyk)), (cmyk, 1.0));
        let (gray, _) = conversion().convert(ProcessColor::Luma(Luma::new(0.25, 1.0)));
        assert_eq!(approx(gray), [0, 0, 0, 75]);
    }
}
