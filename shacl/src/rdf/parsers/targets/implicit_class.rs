use crate::ast::ASTTarget;
use crate::types::Target;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{FocusParser, InstancesParser};
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::vocabs::{RdfsVocab, ShaclVocab};
use rudof_rdf::rdf_core::{FocusRDF, RDFError};

pub(crate) fn targets_implicit_class<RDF: FocusRDF>() -> impl RDFNodeParse<RDF, Output = Vec<ASTTarget>> {
    InstancesParser::new(RdfsVocab::rdfs_class())
        .and(InstancesParser::new(ShaclVocab::sh_property_shape()))
        .and(InstancesParser::new(ShaclVocab::sh_node_shape()))
        .and(InstancesParser::new(ShaclVocab::sh_shape_class()))
        .and(FocusParser::new())
        .flat_map(
            move |((((class, property_shapes), node_shapes), shape_classes), focus): (_, RDF::Term)| {
                // A shape that is also a class, or a sh:ShapeClass, which is both
                let result: Result<Vec<ASTTarget>, RDFError> = class
                    .into_iter()
                    .filter(|t: &RDF::Subject| property_shapes.contains(t) || node_shapes.contains(t))
                    .chain(shape_classes)
                    .map(Into::into)
                    .filter(|t: &RDF::Term| t.clone() == focus)
                    // A node that is declared both ways has one target
                    .take(1)
                    .map(|t: RDF::Term| {
                        let t_name = t.to_string();
                        let obj = t
                            .clone()
                            .try_into()
                            .map_err(|_| RDFError::FailedTermToObjectError { term: t_name })?;
                        Ok(Target::ImplicitClass(obj))
                    })
                    .collect();
                result
            },
        )
}
