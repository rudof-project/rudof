mod concat;
mod conforms_to_shape;
mod count;
mod distinct;
mod empty;
mod exists;
mod filter;
mod find_first;
mod flat_map;
mod if_expr;
mod instances_of;
mod intersection;
mod iri;
mod limit;
mod list;
mod literal;
mod match_all;
mod max;
mod min;
mod nodes_matching;
mod offset;
mod order_by;
mod path_values;
mod remove;
mod sparql;
mod sum;
mod triple_term;
mod var;

use crate::error::{IRError, NodeExprEvalError};
use std::fmt::Display;

pub use concat::Concat;
pub use conforms_to_shape::ConformsToShape;
pub use count::Count;
pub use distinct::Distinct;
pub use empty::Empty;
pub use exists::Exists;
pub use filter::Filter;
pub use find_first::FindFirst;
pub use flat_map::FlatMap;
pub use if_expr::IfExpression;
pub use instances_of::InstancesOf;
pub use intersection::Intersection;
pub use iri::Iri;
pub use limit::Limit;
pub use list::List;
pub use literal::Literal;
pub use match_all::MatchAll;
pub use max::Max;
pub use min::Min;
pub use nodes_matching::NodesMatching;
pub use offset::Offset;
pub use order_by::OrderBy;
pub use path_values::PathValues;
pub use remove::Remove;
pub use sparql::{Select, SparqlExpr};
pub(crate) use sparql::{has_blank_node, mentions_this, values_clause};
pub use sum::Sum;
pub use triple_term::TripleTerm;
pub use var::Var;

/// The value of an argument that must be one node. An argument without nodes is unbound.
pub(crate) fn single_node<T>(mut nodes: Vec<T>, function: &impl Display, i: usize) -> Result<Option<T>, IRError> {
    if nodes.len() > 1 {
        return Err(NodeExprEvalError::MultipleArgumentNodes {
            expr: function.to_string(),
            arg: (i + 1).to_string(),
            found: nodes.len(),
        }
        .into());
    }
    Ok(nodes.pop())
}
