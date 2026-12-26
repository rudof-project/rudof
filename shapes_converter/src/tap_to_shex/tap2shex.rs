//! Struct that converts DCTAP to ShEx schemas
//!
//!
use coshamo::coshamo2shex;
use dctap::DCTap;
use shex_ast::Schema;

use crate::{Tap2ShExConfig, Tap2ShExError};

/// Converts DCTAP profiles to ShEx through [`CoShaMo`](coshamo::CoShaMo).
pub struct Tap2ShEx {
    config: Tap2ShExConfig,
}

impl Tap2ShEx {
    pub fn new(config: &Tap2ShExConfig) -> Self {
        Tap2ShEx { config: config.clone() }
    }

    pub fn convert(&self, tap: &DCTap) -> Result<Schema, Tap2ShExError> {
        let coshamo = self.config.to_coshamo_converter().convert(tap)?;
        Ok(coshamo2shex(&coshamo)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dctap::{DCTap, TapConfig};

    fn convert_csv(csv: &str) -> Schema {
        let dctap = DCTap::from_reader(csv.as_bytes(), &TapConfig::default()).expect("valid DCTAP CSV");
        Tap2ShEx::new(&Tap2ShExConfig::default())
            .convert(&dctap)
            .expect("DCTAP to ShEx conversion should succeed")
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
