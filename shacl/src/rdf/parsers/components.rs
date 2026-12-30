use crate::ast::ASTComponent;
use crate::constraint_components::{Declared, custom_constraints};
use crate::rdf::parsers::basic_sparql;
use crate::rdf::parsers::{
    and, class, closed, datatype, deactivated, disjoint, equals, expression, has_value, in_component, language_in,
    less_than, less_than_or_equals, max_count, max_exclusive, max_inclusive, max_length, max_list_length, member_shape,
    min_count, min_exclusive, min_inclusive, min_length, min_list_length, node, node_by_expression, node_kind, not, or,
    pattern, qualified_value_shape, root_class, single_line, some_value, subset_of, unique_lang, unique_members,
    unique_values_for, xone,
};
use rudof_rdf::rdf_core::FocusRDF;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::ParseBudget;
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use std::sync::Arc;

/// `custom` has the components that the shapes graph declares.
pub(crate) fn components<RDF: FocusRDF>(
    budget: Arc<ParseBudget>,
    custom: Declared,
) -> impl RDFNodeParse<RDF, Output = Vec<ASTComponent>> {
    let mut parsers: Vec<Box<dyn RDFNodeParse<RDF, Output = Vec<ASTComponent>>>> = vec![
        // Value type
        Box::new(node_kind(budget.clone())),
        Box::new(datatype(budget.clone())),
        // Cardinality
        Box::new(min_count()),
        Box::new(max_count()),
        // Value range
        Box::new(min_inclusive()),
        Box::new(min_exclusive()),
        Box::new(max_inclusive()),
        Box::new(max_exclusive()),
        // String based
        Box::new(min_length()),
        Box::new(max_length()),
        Box::new(pattern()),
        Box::new(single_line()),
        Box::new(language_in(budget.clone())),
        Box::new(unique_lang()),
        // List constraint components - SHACL 1.2
        Box::new(member_shape()),
        Box::new(min_list_length()),
        Box::new(max_list_length()),
        Box::new(unique_members()),
        // Property pair
        Box::new(equals(budget.clone())),
        Box::new(disjoint(budget.clone())),
        Box::new(less_than(budget.clone())),
        Box::new(less_than_or_equals(budget.clone())),
        Box::new(subset_of(budget.clone())),
        // Logical constraint components
        Box::new(not()),
        Box::new(and(budget.clone())),
        Box::new(or(budget.clone())),
        Box::new(xone(budget.clone())),
        // Shape based constraint components
        Box::new(node()),
        // property is handled differently
        Box::new(qualified_value_shape()),
        Box::new(some_value()),
        // Node expression based constraint components - SHACL 1.2
        Box::new(expression(budget.clone())),
        Box::new(node_by_expression(budget.clone())),
        // Other
        Box::new(closed(budget.clone())),
        Box::new(has_value()),
        Box::new(root_class(budget.clone())),
        Box::new(unique_values_for(budget.clone())),
        Box::new(in_component(budget.clone())),
        // Non-validating constraint components

        // SPARQL based constraints and SPARQL based constraint components
        Box::new(basic_sparql()),
        // TODO: deactivated is not a shape component...move this code elsewhere?
        Box::new(deactivated(budget.clone())),
    ];
    for component in custom.iter() {
        parsers.push(Box::new(custom_constraints(component.clone())));
    }

    Box::new(class(budget)).combine_many(parsers)
}
