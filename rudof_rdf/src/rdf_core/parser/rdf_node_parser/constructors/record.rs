use crate::rdf_core::parser::rdf_node_parser::RDFNodeParse;
use crate::rdf_core::parser::rdf_node_parser::constructors::SortedValuesPropertyParser;
use crate::rdf_core::{FocusRDF, RDFError};
use rudof_iri::IriS;
use std::collections::BTreeMap;
use std::marker::PhantomData;

/// A property of a [`RecordParser`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    property: IriS,
    required: bool,
}

impl Field {
    pub fn required(property: IriS) -> Self {
        Self {
            property,
            required: true,
        }
    }

    pub fn optional(property: IriS) -> Self {
        Self {
            property,
            required: false,
        }
    }
}

/// Parser of a set of properties of the focus node.
///
/// The properties are data, so a program can build the parser from what it reads at run time, such
/// as a declaration in the same graph.
///
/// Returns `None` if a required property has no values. The values have a stable order.
#[derive(Debug, Clone)]
pub struct RecordParser<RDF> {
    fields: Vec<Field>,
    _marker: PhantomData<RDF>,
}

impl<RDF> RecordParser<RDF> {
    pub fn new(fields: Vec<Field>) -> Self {
        Self {
            fields,
            _marker: PhantomData,
        }
    }
}

impl<RDF> RDFNodeParse<RDF> for RecordParser<RDF>
where
    RDF: FocusRDF,
{
    /// The values of each property that has some.
    type Output = Option<BTreeMap<IriS, Vec<RDF::Term>>>;

    fn parse_focused(&self, rdf: &mut RDF) -> Result<Self::Output, RDFError> {
        let mut record = BTreeMap::new();
        for Field { property, required } in &self.fields {
            let values = SortedValuesPropertyParser::new(property.clone()).parse_focused(rdf)?;
            if !values.is_empty() {
                record.insert(property.clone(), values);
            } else if *required {
                return Ok(None);
            }
        }
        Ok(Some(record))
    }
}
