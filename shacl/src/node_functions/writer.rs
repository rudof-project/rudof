use crate::ir::Shapes;
use crate::ir::error::IRError;
use crate::ir::node_expr::IRNodeExpr;
use crate::node_functions::{FunctionKind, NodeFunction};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::vocabs::{RdfsVocab, ShaclVocab};

/// Writes the declaration of a function to `graph`.
pub(crate) fn register_function<RDF: BuildRDF>(
    iri: &IriS,
    function: &NodeFunction<IRNodeExpr>,
    graph: &mut RDF,
    shapes: &Shapes,
) -> Result<(), IRError> {
    let (class, superclass) = match function.kind {
        FunctionKind::List => (
            ShaclVocab::sh_list_parameter_expression_function(),
            ShaclVocab::sh_list_parameter_expression(),
        ),
        FunctionKind::Named => (
            ShaclVocab::sh_named_parameter_expression_function(),
            ShaclVocab::sh_named_parameter_expression(),
        ),
    };
    let subject: RDF::Subject = iri.clone().into();
    graph
        .add_type(subject.clone(), class)
        .map_err(|e| IRError::from_rdf_err::<RDF>("add type", e))?;
    let body = function.body.register(graph, shapes)?;
    let superclass: RDF::Term = superclass.into();
    let mut arcs = vec![
        (RdfsVocab::rdfs_subclass_of_str(), superclass),
        (ShaclVocab::sh_body_expression(), body),
    ];

    for parameter in &function.parameters {
        let node: RDF::Subject = graph
            .add_bnode()
            .map_err(|e| IRError::from_rdf_err::<RDF>("add a function parameter", e))?
            .into();
        arcs.push((ShaclVocab::sh_parameter(), node.clone().into()));
        graph
            .add_triple(node.clone(), ShaclVocab::sh_path(), parameter.path.clone())
            .map_err(IRError::add_triple::<RDF>)?;
        let flags = [
            (parameter.key, ShaclVocab::sh_key_parameter()),
            (parameter.optional, ShaclVocab::sh_optional()),
        ];
        for (_, property) in flags.into_iter().filter(|(is_set, _)| *is_set) {
            let value: RDF::Literal = true.into();
            graph
                .add_triple(node.clone(), property, value)
                .map_err(IRError::add_triple::<RDF>)?;
        }
    }

    for (property, value) in arcs {
        graph
            .add_triple(subject.clone(), property, value)
            .map_err(IRError::add_triple::<RDF>)?;
    }
    Ok(())
}
