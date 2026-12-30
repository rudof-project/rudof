use crate::constraint_components::{ConstraintComponent, CustomConstraint, SparqlValidator};
use crate::ir::error::IRError;
use crate::types::MessageMap;
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use rudof_rdf::rdf_core::vocabs::{ShaclVocab, XsdVocab};

/// Writes the arguments of a constraint of the shape `id`.
pub(crate) fn register_constraint<RDF: BuildRDF>(
    constraint: &CustomConstraint,
    id: &Object,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let shape: RDF::Subject = id.clone().try_into().unwrap_or_else(|_| unreachable!());
    for (parameter, value) in &constraint.arguments {
        add(graph, &shape, parameter.path.clone(), RDF::object_as_term(value))?;
    }
    Ok(())
}

/// Writes the declaration of a component.
pub(crate) fn register_component<RDF: BuildRDF>(
    component: &ConstraintComponent,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let subject: RDF::Subject = component.iri.clone().into();
    graph
        .add_type(subject.clone(), ShaclVocab::sh_constraint_component())
        .map_err(|e| IRError::from_rdf_err::<RDF>("add type", e))?;
    for parameter in &component.parameters {
        let node = child(graph, &subject, ShaclVocab::sh_parameter())?;
        add(graph, &node, ShaclVocab::sh_path(), parameter.path.clone().into())?;
        if parameter.optional {
            let value: RDF::Literal = true.into();
            add(graph, &node, ShaclVocab::sh_optional(), value.into())?;
        }
    }
    let validators = &component.validators;
    for (validator, property, class, query) in [
        (
            &validators.node,
            ShaclVocab::sh_node_validator(),
            ShaclVocab::sh_sparql_select_validator(),
            ShaclVocab::sh_select(),
        ),
        (
            &validators.property,
            ShaclVocab::sh_property_validator(),
            ShaclVocab::sh_sparql_select_validator(),
            ShaclVocab::sh_select(),
        ),
        (
            &validators.any,
            ShaclVocab::sh_validator(),
            ShaclVocab::sh_sparql_ask_validator(),
            ShaclVocab::sh_ask(),
        ),
    ] {
        if let Some(validator) = validator {
            let node = child(graph, &subject, property)?;
            graph
                .add_type(node.clone(), class)
                .map_err(|e| IRError::from_rdf_err::<RDF>("add type", e))?;
            register_validator(validator, &node, query, graph)?;
        }
    }
    register_message(component.message.as_ref(), &subject, graph)
}

fn register_validator<RDF: BuildRDF>(
    validator: &SparqlValidator,
    node: &RDF::Subject,
    query: IriS,
    graph: &mut RDF,
) -> Result<(), IRError> {
    add_literal(graph, node, query, ConcreteLiteral::str(&validator.query))?;
    if let Some(prefixes) = &validator.prefixes {
        register_prefixes(prefixes, node, graph)?;
    }
    register_message(validator.message.as_ref(), node, graph)
}

pub(crate) fn register_prefixes<RDF: BuildRDF>(
    prefixes: &PrefixMap,
    node: &RDF::Subject,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let ontology = child(graph, node, ShaclVocab::sh_prefixes())?;
    for (prefix, namespace) in prefixes.iter() {
        let declaration = child(graph, &ontology, ShaclVocab::sh_declare())?;
        add_literal(
            graph,
            &declaration,
            ShaclVocab::sh_prefix(),
            ConcreteLiteral::str(prefix),
        )?;
        let namespace = ConcreteLiteral::lit_datatype(namespace.as_str(), &XsdVocab::xsd_any_uri().into());
        add_literal(graph, &declaration, ShaclVocab::sh_namespace(), namespace)?;
    }
    Ok(())
}

fn register_message<RDF: BuildRDF>(
    message: Option<&MessageMap>,
    node: &RDF::Subject,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let mut literals = message.into_iter().flat_map(MessageMap::iter_literals);
    literals.try_for_each(|literal| add_literal(graph, node, ShaclVocab::sh_message(), literal))
}

/// Adds a blank node as a value of `property`.
fn child<RDF: BuildRDF>(graph: &mut RDF, parent: &RDF::Subject, property: IriS) -> Result<RDF::Subject, IRError> {
    let node: RDF::Subject = graph
        .add_bnode()
        .map_err(|e| IRError::from_rdf_err::<RDF>("add a blank node", e))?
        .into();
    add(graph, parent, property, node.clone().into())?;
    Ok(node)
}

fn add_literal<RDF: BuildRDF>(
    graph: &mut RDF,
    subject: &RDF::Subject,
    property: IriS,
    literal: ConcreteLiteral,
) -> Result<(), IRError> {
    let literal: RDF::Literal = literal.into();
    add(graph, subject, property, literal.into())
}

fn add<RDF: BuildRDF>(
    graph: &mut RDF,
    subject: &RDF::Subject,
    property: IriS,
    value: RDF::Term,
) -> Result<(), IRError> {
    graph
        .add_triple(subject.clone(), property, value)
        .map_err(IRError::add_triple::<RDF>)
}
