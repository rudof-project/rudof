use coshamo::Dctap2CoShaMo;
use dctap::TapConfig;
use prefixmap::PrefixMap;
use rudof_config::TomlConfig;
use rudof_iri::IriS;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Tap2ShExConfig {
    #[serde(rename = "base_iri", skip_serializing_if = "Option::is_none")]
    pub(crate) base_iri: Option<IriS>,
    #[serde(rename = "datatype_base_iri", skip_serializing_if = "Option::is_none")]
    pub(crate) datatype_base_iri: Option<IriS>,
    #[serde(rename = "prefixmap", skip_serializing_if = "PrefixMap::is_empty")]
    pub(crate) prefixmap: PrefixMap,
    #[serde(rename = "dctap", skip_serializing)]
    pub(crate) dctap: TapConfig,
}

impl Tap2ShExConfig {
    pub fn new() -> Self {
        Self {
            base_iri: Self::default_base_iri(),
            datatype_base_iri: Self::default_datatype_base_iri(),
            prefixmap: Self::default_prefixmap(),
            dctap: Self::default_dctap(),
        }
    }

    #[must_use]
    pub fn with_base_iri(mut self, iri: Option<IriS>) -> Self {
        self.base_iri = iri;
        self
    }

    #[must_use]
    pub fn with_datatype_base_iri(mut self, iri: Option<IriS>) -> Self {
        self.datatype_base_iri = iri;
        self
    }

    #[must_use]
    pub fn with_prefixmap(mut self, prefixmap: PrefixMap) -> Self {
        self.prefixmap = prefixmap;
        self
    }

    #[must_use]
    pub fn with_dctap(mut self, cfg: TapConfig) -> Self {
        self.dctap = cfg;
        self
    }
}

impl Tap2ShExConfig {
    pub fn base_iri(&self) -> Option<&IriS> {
        self.base_iri.as_ref()
    }

    pub fn datatype_base_iri(&self) -> Option<&IriS> {
        self.datatype_base_iri.as_ref()
    }

    pub fn prefixmap(&self) -> &PrefixMap {
        &self.prefixmap
    }

    pub fn dctap(&self) -> &TapConfig {
        &self.dctap
    }
}

/// Serde stuff
#[rustfmt::skip]
impl Tap2ShExConfig {
    #[inline] fn default_base_iri() -> Option<IriS> { Some(IriS::new_unchecked("http://default/")) }
    #[inline] fn default_datatype_base_iri() -> Option<IriS> { None }
    #[inline] fn default_prefixmap() -> PrefixMap { PrefixMap::basic() }
    #[inline] fn default_dctap() -> TapConfig { TapConfig::default() }
}

impl Tap2ShExConfig {
    /// The converter from DCTAP to CoShaMo with this configuration.
    pub fn to_coshamo_converter(&self) -> Dctap2CoShaMo {
        Dctap2CoShaMo::default()
            .with_base(self.base_iri.clone())
            .with_prefixmap(self.prefixmap.clone())
            .with_value_shape_delimiter(self.dctap.value_shape_delimiter())
    }
}

impl Default for Tap2ShExConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl TomlConfig for Tap2ShExConfig {}

#[cfg(test)]
mod tests {
    use super::Tap2ShExConfig;
    use rudof_config::TomlConfig;
    use rudof_iri::IriS;

    #[test]
    fn defaults() {
        let c = Tap2ShExConfig::default();
        assert_eq!(c.base_iri(), Tap2ShExConfig::default_base_iri().as_ref());
        assert_eq!(c.prefixmap(), &Tap2ShExConfig::default_prefixmap());
    }

    #[test]
    fn partial_toml_fills_remaining_defaults() {
        let c = Tap2ShExConfig::from_toml_str(r#"base_iri = "http://ex/""#).unwrap();
        assert_eq!(c.base_iri().map(IriS::as_str), Some("http://ex/"));
    }

    #[test]
    fn toml_round_trip() {
        let c = Tap2ShExConfig::default().with_base_iri(Some(IriS::new_unchecked("http://ex/")));
        let s = c.to_toml_string().unwrap();
        let d = Tap2ShExConfig::from_toml_str(&s).unwrap();
        assert_eq!(c, d);
    }
}
