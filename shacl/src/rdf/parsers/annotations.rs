use crate::ast::{ASTComponent, ASTNodeExpr};
use crate::rdf::parsers::node_expr::NodeExprsPropertyParser;
use crate::rdf::parsers::non_shape::message;
use crate::rdf::parsers::severity;
use crate::types::{Annotation, Annotations};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{
    ApplyRdfParser, ParseBudget, SortedValuesPropertyParser,
};
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::term::{Object, Triple};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, ShaclVocab};
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::mem::discriminant;
use std::sync::Arc;

/// Parses `sh:severity`, `sh:message` and `sh:deactivated` in the reifiers of the triples that declare
/// the constraints of the focus node. `components` has the order of the parser of components.
pub(crate) fn annotations<RDF: FocusRDF>(
    components: Vec<ASTComponent>,
    property_shapes: Vec<Object>,
    budget: Arc<ParseBudget>,
) -> impl RDFNodeParse<RDF, Output = Annotations<ASTNodeExpr>> {
    ApplyRdfParser::new(move |rdf: &mut RDF| {
        let mut annotations = Annotations::default();
        let reifies: RDF::IRI = RdfVocab::rdf_reifies().into();
        let has_reifiers = rdf
            .triples_with_predicate(&reifies)
            .map_err(|e| RDFError::DefaultError { msg: e.to_string() })?
            .next()
            .is_some();
        if !has_reifiers {
            return Ok(annotations);
        }

        let mut first = 0;
        for same in components.chunk_by(is_same_component) {
            let parameters = parameters(&same[0]);
            for (i, parameter) in parameters.iter().enumerate() {
                for (position, value) in values(rdf, parameter)?.iter().enumerate() {
                    let found = annotations_of(rdf, parameter, value, &budget)?;
                    if found.is_empty() {
                        continue;
                    }
                    let object = RDF::term_as_object(value)?;
                    for (j, component) in same.iter().enumerate() {
                        let is_declared = match component {
                            // The other parameters are about all the constraints of the shape
                            _ if i > 0 || same.len() == 1 => true,
                            ASTComponent::QualifiedValueShape { shape, .. } => *shape == object,
                            _ => position == j,
                        };
                        if is_declared {
                            let entry = annotations.components.entry(first + j).or_default();
                            entry.extend(found.iter().cloned());
                        }
                    }
                }
            }
            first += same.len();
        }
        for found in annotations.components.values() {
            check_only_one(found.iter().filter(|a| a.severity.is_some()).count(), "sh:severity")?;
        }

        let property = ShaclVocab::sh_property();
        for value in values(rdf, &property)? {
            let object = RDF::term_as_object(&value)?;
            let found = annotations_of(rdf, &property, &value, &budget)?;
            if let Some(expr) = found.into_iter().find_map(|a| a.deactivated)
                && let Some(position) = property_shapes.iter().position(|shape| *shape == object)
            {
                annotations.property_shapes.insert(position, expr);
            }
        }
        Ok(annotations)
    })
}

/// The annotations of the triple `focus parameter value`.
fn annotations_of<RDF: FocusRDF>(
    rdf: &mut RDF,
    parameter: &IriS,
    value: &RDF::Term,
    budget: &Arc<ParseBudget>,
) -> Result<Vec<Annotation<ASTNodeExpr>>, RDFError> {
    let focus = rdf.get_focus().cloned().ok_or(RDFError::NoFocusNodeError)?;
    let triple = RDF::Triple::new(rdf.get_focus_as_subject()?, parameter.clone(), value.clone());
    let reifiers: Vec<_> = rdf
        .reifiers_of_triple(&triple)
        .map_err(|e| RDFError::DefaultError { msg: e.to_string() })?
        .collect();

    let mut found = Vec::new();
    for reifier in reifiers {
        rdf.set_focus(&reifier.into());
        let severity = severity().optional().parse_focused(rdf)?;
        let message = message().optional().parse_focused(rdf)?;
        let mut deactivated =
            NodeExprsPropertyParser::new(ShaclVocab::sh_deactivated(), budget.clone()).parse_focused(rdf)?;
        check_only_one(deactivated.len(), "sh:deactivated")?;
        let deactivated = deactivated.pop().map(|(_, expr)| expr);
        if severity.is_some() || message.is_some() || deactivated.is_some() {
            found.push(Annotation {
                parameter: parameter.clone(),
                severity,
                message,
                deactivated,
            });
        }
    }
    rdf.set_focus(&focus);
    check_only_one(
        found.iter().filter(|a| a.deactivated.is_some()).count(),
        "sh:deactivated",
    )?;
    Ok(found)
}

fn check_only_one(found: usize, property: &str) -> Result<(), RDFError> {
    if found > 1 {
        return Err(RDFError::DefaultError {
            msg: format!("The reifiers of a constraint have at most one value for {property}, found {found}"),
        });
    }
    Ok(())
}

fn values<RDF: FocusRDF>(rdf: &mut RDF, property: &IriS) -> Result<Vec<RDF::Term>, RDFError> {
    SortedValuesPropertyParser::new(property.clone()).parse_focused(rdf)
}

/// Two custom components can have the same parameter.
fn is_same_component(a: &ASTComponent, b: &ASTComponent) -> bool {
    match (a, b) {
        (ASTComponent::Custom(a), ASTComponent::Custom(b)) => a.component.iri == b.component.iri,
        _ => discriminant(a) == discriminant(b),
    }
}

/// The parameters of a constraint. The first one has a value for each constraint.
fn parameters(component: &ASTComponent) -> Vec<IriS> {
    match component {
        ASTComponent::Class(_) => vec![ShaclVocab::sh_class()],
        ASTComponent::Datatype(_) => vec![ShaclVocab::sh_datatype()],
        ASTComponent::NodeKind(_) => vec![ShaclVocab::sh_node_kind()],
        ASTComponent::MinCount(_) => vec![ShaclVocab::sh_min_count()],
        ASTComponent::MaxCount(_) => vec![ShaclVocab::sh_max_count()],
        ASTComponent::MinExclusive(_) => vec![ShaclVocab::sh_min_exclusive()],
        ASTComponent::MaxExclusive(_) => vec![ShaclVocab::sh_max_exclusive()],
        ASTComponent::MinInclusive(_) => vec![ShaclVocab::sh_min_inclusive()],
        ASTComponent::MaxInclusive(_) => vec![ShaclVocab::sh_max_inclusive()],
        ASTComponent::MinLength(_) => vec![ShaclVocab::sh_min_length()],
        ASTComponent::MaxLength(_) => vec![ShaclVocab::sh_max_length()],
        ASTComponent::Pattern { .. } => vec![ShaclVocab::sh_pattern(), ShaclVocab::sh_flags()],
        ASTComponent::UniqueLang(_) => vec![ShaclVocab::sh_unique_lang()],
        ASTComponent::LanguageIn(_) => vec![ShaclVocab::sh_language_in()],
        ASTComponent::SingleLine(_) => vec![ShaclVocab::sh_single_line()],
        ASTComponent::MinListLength(_) => vec![ShaclVocab::sh_min_list_length()],
        ASTComponent::MaxListLength(_) => vec![ShaclVocab::sh_max_list_length()],
        ASTComponent::UniqueMembers(_) => vec![ShaclVocab::sh_unique_members()],
        ASTComponent::MemberShape(_) => vec![ShaclVocab::sh_member_shape()],
        ASTComponent::SomeValue(_) => vec![ShaclVocab::sh_some_value()],
        ASTComponent::RootClass(_) => vec![ShaclVocab::sh_root_class()],
        ASTComponent::UniqueValuesFor(_) => vec![ShaclVocab::sh_unique_values_for()],
        ASTComponent::Equals(_) => vec![ShaclVocab::sh_equals()],
        ASTComponent::Disjoint(_) => vec![ShaclVocab::sh_disjoint()],
        ASTComponent::LessThan(_) => vec![ShaclVocab::sh_less_than()],
        ASTComponent::LessThanOrEquals(_) => vec![ShaclVocab::sh_less_than_or_equals()],
        ASTComponent::SubsetOf(_) => vec![ShaclVocab::sh_subset_of()],
        ASTComponent::Or(_) => vec![ShaclVocab::sh_or()],
        ASTComponent::And(_) => vec![ShaclVocab::sh_and()],
        ASTComponent::Not(_) => vec![ShaclVocab::sh_not()],
        ASTComponent::Xone(_) => vec![ShaclVocab::sh_xone()],
        ASTComponent::Closed { .. } => vec![ShaclVocab::sh_closed(), ShaclVocab::sh_ignored_properties()],
        ASTComponent::Node(_) => vec![ShaclVocab::sh_node()],
        ASTComponent::HasValue(_) => vec![ShaclVocab::sh_has_value()],
        ASTComponent::In(_) => vec![ShaclVocab::sh_in()],
        ASTComponent::QualifiedValueShape { .. } => vec![
            ShaclVocab::sh_qualified_value_shape(),
            ShaclVocab::sh_qualified_min_count(),
            ShaclVocab::sh_qualified_max_count(),
            ShaclVocab::sh_qualified_value_shapes_disjoint(),
        ],
        ASTComponent::Deactivated(_) => vec![ShaclVocab::sh_deactivated()],
        ASTComponent::Expression { .. } => vec![ShaclVocab::sh_expression()],
        ASTComponent::NodeByExpression(_) => vec![ShaclVocab::sh_node_by_expression()],
        ASTComponent::BasicSparql { .. } => vec![ShaclVocab::sh_sparql()],
        ASTComponent::Custom(constraint) => constraint.arguments.iter().map(|(p, _)| p.path.clone()).collect(),
    }
}
