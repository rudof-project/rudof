use crate::ast::ASTNodeExpr;
use crate::node_functions::{arg, function_call};
use crate::rdf::parsers::node_expr::concat::concat;
use crate::rdf::parsers::node_expr::conforms_to_shape::conforms_to_shape;
use crate::rdf::parsers::node_expr::count::count;
use crate::rdf::parsers::node_expr::distinct::distinct;
use crate::rdf::parsers::node_expr::empty::empty;
use crate::rdf::parsers::node_expr::exists::exists;
use crate::rdf::parsers::node_expr::filter_shape::filter_shape;
use crate::rdf::parsers::node_expr::find_first::find_first;
use crate::rdf::parsers::node_expr::flat_map::flat_map;
use crate::rdf::parsers::node_expr::if_expression::if_expresion;
use crate::rdf::parsers::node_expr::instances_of::instances_of;
use crate::rdf::parsers::node_expr::intersection::intersection;
use crate::rdf::parsers::node_expr::limit::limit;
use crate::rdf::parsers::node_expr::list::list;
use crate::rdf::parsers::node_expr::match_all::match_all;
use crate::rdf::parsers::node_expr::max::max;
use crate::rdf::parsers::node_expr::min::min;
use crate::rdf::parsers::node_expr::nodes_matching::nodes_matching;
use crate::rdf::parsers::node_expr::offset::offset;
use crate::rdf::parsers::node_expr::order_by::order_by;
use crate::rdf::parsers::node_expr::path_values::path_values;
use crate::rdf::parsers::node_expr::remove::remove;
use crate::rdf::parsers::node_expr::sparql::{select, sparql_expr};
use crate::rdf::parsers::node_expr::sum::sum;
use crate::rdf::parsers::node_expr::var::var;
use crate::rdf::parsers::node_expr::{Neighs, to_object};
use crate::rdf::parsers::utils::take_steps;
use crate::sparql_functions::sparql_function;
use prefixmap::IriRef;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::rdf_node_parser::RDFNodeParse;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{
    MAX_PATH_DEPTH, NeighborhoodParser, ParseBudget, SortedValuesPropertyParser,
};
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{FocusRDF, RDFError};
use std::collections::HashSet;
use std::marker::PhantomData;
use std::sync::Arc;

/// Parses every value of `property` on the focus node as a node expression.
#[derive(Debug, Clone)]
pub(crate) struct NodeExprsPropertyParser<RDF> {
    property: IriS,
    budget: Arc<ParseBudget>,
    _marker: PhantomData<RDF>,
}

impl<RDF> NodeExprsPropertyParser<RDF> {
    pub fn new(property: IriS, budget: Arc<ParseBudget>) -> Self {
        Self {
            property,
            budget,
            _marker: PhantomData,
        }
    }
}

impl<RDF> RDFNodeParse<RDF> for NodeExprsPropertyParser<RDF>
where
    RDF: FocusRDF,
{
    type Output = Vec<(Object, ASTNodeExpr)>;

    fn parse_focused(&self, rdf: &mut RDF) -> Result<Self::Output, RDFError> {
        let focus = rdf.get_focus().cloned();
        let values = SortedValuesPropertyParser::new(self.property.clone()).parse_focused(rdf)?;

        let exprs = values
            .iter()
            .map(|value| {
                let source = to_object::<RDF>(value)?;
                let expr = self
                    .budget
                    .spend(rdf, |rdf, steps| node_expr_from_term(value, rdf, 0, steps))?;
                Ok((source, expr))
            })
            .collect();

        if let Some(focus) = &focus {
            rdf.set_focus(focus);
        }

        exprs
    }
}

/// Parses `term` as a node expression nested `depth` levels deep, taking one of the `steps` left
/// for each expression and path.
pub(crate) fn node_expr_from_term<RDF: FocusRDF>(
    term: &RDF::Term,
    rdf: &mut RDF,
    depth: usize,
    steps: &mut usize,
) -> Result<ASTNodeExpr, RDFError> {
    // Bounded as SHACL paths are: a cyclic expression would nest forever, and a blank node
    // used twice is parsed twice, so N nested `shnex:concat ( _:x _:x )` would make 2^N
    if depth > MAX_PATH_DEPTH {
        return Err(RDFError::DefaultError {
            msg: format!("{term} is a cyclic node expression, or nests more than {MAX_PATH_DEPTH} levels"),
        });
    }
    take_steps(term, steps, 1)?;

    match to_object::<RDF>(term)? {
        Object::Iri(iri) => Ok(ASTNodeExpr::Iri(IriRef::iri(iri))),
        Object::Literal(lit) => Ok(ASTNodeExpr::Literal(lit)),
        Object::BlankNode(_) => crate::with_stack(|| blank_node_expr(term, rdf, depth, steps)),
        triple @ Object::Triple { .. } => Ok(ASTNodeExpr::TripleTerm(triple)),
    }
}

/// Identifies which kind of node expression a blank node carries, and parses it.
fn blank_node_expr<RDF: FocusRDF>(
    term: &RDF::Term,
    rdf: &mut RDF,
    depth: usize,
    steps: &mut usize,
) -> Result<ASTNodeExpr, RDFError> {
    rdf.set_focus(term);

    let neighs: Neighs<RDF> = NeighborhoodParser::new().parse_focused(rdf)?;
    // A step per arc, so that a shared node expression with many other triples cannot multiply the work
    take_steps(term, steps, neighs.values().map(HashSet::len).sum())?;
    let expr_fns = [
        // First, because it rejects any other property
        sparql_function,
        empty,
        var,
        path_values,
        exists,
        if_expresion,
        distinct,
        intersection,
        concat,
        remove,
        limit,
        offset,
        order_by,
        flat_map,
        count,
        min,
        max,
        sum,
        instances_of,
        nodes_matching,
        conforms_to_shape,
        list,
        filter_shape,
        find_first,
        match_all,
        select,
        sparql_expr,
        arg,
        // Last, because it searches the declarations of the shapes graph
        function_call,
    ];

    for fun in expr_fns {
        if let Some(expr) = fun(&neighs, rdf, term, depth + 1, steps)? {
            return Ok(expr);
        }
    }

    Err(RDFError::DefaultError {
        msg: format!("{term} is not a well-formed node expression"),
    })
}
