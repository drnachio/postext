use super::IccProfile;
use crate::{Error, Result};
use std::sync::OnceLock;

/// The compact D50 sRGB profile distributed by Postext.
pub fn srgb_profile_bytes() -> &'static [u8] {
    include_bytes!("../../data/srgb.icc")
}

/// Metadata for one of the catalog's press conditions. Including the
/// actual profile bytes is optional through the press-profiles feature.
#[derive(Clone, Copy, Debug)]
pub struct PressProfile {
    /// Stable identifier in the publication's print settings.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// OutputConditionIdentifier for a PDF output intent.
    pub registry_name: &'static str,
    /// Descriptive printing condition.
    pub condition: &'static str,
    /// Substrate class.
    pub paper: &'static str,
    /// Recommended total ink limit in percent.
    pub ink_limit: f64,
}
impl PressProfile {
    /// Look up a profile by its Postext identifier.
    pub fn find(id: &str) -> Option<&'static Self> {
        press_profiles().iter().find(|p| p.id == id)
    }
    /// Load the embedded profile. Without catalog bytes, a caller can
    /// instead use IccProfile::parse with its own in-memory data.
    pub fn load(&self) -> Result<IccProfile> {
        #[cfg(feature = "press-profiles")]
        if let Some(bytes) = built_in(self.id) {
            return IccProfile::parse(bytes);
        }
        Err(Error::Resource(format!("no bundled profile for {}", self.id)))
    }
}

/// All known output conditions in catalog order.
pub fn press_profiles() -> &'static [PressProfile] {
    static DATA: OnceLock<Vec<PressProfile>> = OnceLock::new();
    static SOURCE: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| {
        let v = SOURCE
            .get_or_init(|| serde_json::from_str(include_str!("../../data/press.json")).expect("catalog fixture"));
        v.as_array()
            .unwrap()
            .iter()
            .map(|p| PressProfile {
                id: p["id"].as_str().unwrap(),
                name: p["name"].as_str().unwrap(),
                registry_name: p["registryName"].as_str().unwrap(),
                condition: p["condition"].as_str().unwrap(),
                paper: p["paper"].as_str().unwrap(),
                ink_limit: p["inkLimit"].as_f64().unwrap(),
            })
            .collect()
    })
}

#[cfg(feature = "press-profiles")]
fn built_in(id: &str) -> Option<&'static [u8]> {
    macro_rules! catalog{
        ($($name:literal),+)=>{match id{
            $($name=>Some(include_bytes!(concat!("../../../../../packages/postext/icc/",$name,".icc")))),+,
            _=>None
        }}
    }
    catalog!(
        "fogra27",
        "fogra28",
        "fogra29",
        "fogra30",
        "fogra39",
        "fogra40",
        "fogra45",
        "fogra47",
        "fogra51",
        "fogra52",
        "gracol2006",
        "ifra26",
        "snap2007",
        "swop3",
        "swop5"
    )
}
