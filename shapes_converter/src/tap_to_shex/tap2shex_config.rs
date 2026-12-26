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
    use coshamo::coshamo2shex;
    use dctap::{DCTap, TapConfig};
    use rudof_config::TomlConfig;
    use rudof_iri::IriS;
    use shex_ast::Schema;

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

    fn convert_csv(csv: &str) -> Schema {
        let dctap = DCTap::from_reader(csv.as_bytes(), &TapConfig::default()).expect("valid DCTAP CSV");
        let coshamo = Tap2ShExConfig::default().to_coshamo_converter().convert(&dctap);
        coshamo2shex(&coshamo.expect("valid DCTAP")).expect("the conversion to ShEx should succeed")
    }

    fn schema_to_shexc(schema: &Schema) -> String {
        let mut buffer = Vec::new();
        // `.without_colors()`: these tests assert on plain ShExC content,
        // not styling -- `ShExFormatter::default()` colorizes.
        shex_ast::ShExFormatter::default()
            .without_colors()
            .write_schema(schema, &mut buffer)
            .expect("serializing to ShExC should succeed");
        String::from_utf8(buffer).unwrap()
    }

    /// Regression test: `parse_node_constraint`'s single-`valueDataType`
    /// branch built a `NodeConstraint` with the datatype but never wrote it
    /// back to `*shape_expr`, so every property with exactly one
    /// `valueDataType` got a bare triple constraint (`<pred> .`) instead of
    /// `<pred> xsd:sometype` -- silently dropping the datatype.
    #[test]
    fn single_value_datatype_is_not_dropped() {
        let csv = "shapeID,propertyID,mandatory,repeatable,valueDataType\n\
                    User,name,TRUE,FALSE,xsd:string\n\
                    ,age,FALSE,FALSE,xsd:integer\n";

        let schema = convert_csv(csv);
        let shexc = schema_to_shexc(&schema);

        assert!(
            shexc.contains("xsd:string"),
            "expected the single valueDataType 'xsd:string' to survive conversion, got:\n{shexc}"
        );
        assert!(
            shexc.contains("xsd:integer"),
            "expected the single valueDataType 'xsd:integer' to survive conversion, got:\n{shexc}"
        );
        assert!(
            !shexc.contains(" . ") && !shexc.contains(" .;") && !shexc.contains(" .\n"),
            "expected no bare (datatype-less) triple constraints, got:\n{shexc}"
        );
    }

    /// A property with no `valueDataType` at all still gets a bare triple
    /// constraint -- that's correct, not a regression of the fix above.
    #[test]
    fn no_value_datatype_still_produces_a_bare_triple_constraint() {
        let csv = "shapeID,propertyID,mandatory,repeatable\nUser,knows,FALSE,TRUE\n";

        let schema = convert_csv(csv);
        let shexc = schema_to_shexc(&schema);

        assert!(
            shexc.contains("<http://default/knows> . *"),
            "expected a bare (datatype-less) triple constraint for 'knows', got:\n{shexc}"
        );
    }

    /// Multiple `valueDataType` values (space-separated -- see
    /// `dctap::tap_reader::get_strs` -- and already handled by the
    /// `datatypes` match arm before this fix) keep working: each becomes its
    /// own alternative in an OR of node constraints.
    #[test]
    fn multiple_value_datatypes_still_produce_an_alternation() {
        let csv = "shapeID,propertyID,mandatory,repeatable,valueDataType\n\
                    User,identifier,FALSE,FALSE,xsd:string xsd:integer\n";

        let schema = convert_csv(csv);
        let shexc = schema_to_shexc(&schema);

        assert!(shexc.contains("xsd:string"), "got:\n{shexc}");
        assert!(shexc.contains("xsd:integer"), "got:\n{shexc}");
        assert!(shexc.contains("OR"), "expected an alternation, got:\n{shexc}");
    }

    #[test]
    fn every_column_is_converted() {
        let csv = "shapeID,propertyID,valueNodeType,valueConstraint,valueConstraintType,valueShape,note\n\
                    Book,author,IRI,,,Person,Who wrote it\n\
                    ,state,literal,new|used,picklist,,\n\
                    ,isbn,,^[0-9]+$,pattern,,\n";
        let shexc = schema_to_shexc(&convert_csv(csv));
        for expected in [
            "IRI AND @<http://default/Person>",
            "\"Who wrote it\"",
            r#"[ "new" "used" ]"#,
            "/^[0-9]+$/",
        ] {
            assert!(shexc.contains(expected), "{expected} is not in:\n{shexc}");
        }
    }
}
