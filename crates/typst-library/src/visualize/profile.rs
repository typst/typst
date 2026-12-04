use std::fmt::{self, Debug, Formatter};
use std::hash::{Hash, Hasher};

use ecow::eco_format;
use moxcms::{ColorProfile, DataColorSpace};

use crate::diag::StrResult;
use crate::foundations::Bytes;

/// An ICC profile that describes the CMYK output device of a print job.
#[derive(Clone)]
pub struct OutputProfile {
    data: Bytes,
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
        Ok(Self { data })
    }

    /// The raw bytes of the profile.
    pub fn data(&self) -> &Bytes {
        &self.data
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_output_profile_rejects_non_cmyk() {
        let srgb = ColorProfile::new_srgb().encode().unwrap();
        let err = OutputProfile::new(Bytes::new(srgb)).unwrap_err();
        assert!(err.contains("must describe a CMYK device"), "{err}");
        assert!(OutputProfile::new(Bytes::new(b"no icc")).is_err());
    }
}
