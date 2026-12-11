use crate::error::IRError;
use crate::ir::IRSchema;
use crate::ir::error::NodeExprEvalError;
use crate::validator::constraints::inject_values_into_where;
use crate::validator::engine::Engine;
use prefixmap::PrefixMap;
use rudof_rdf::rdf_core::NeighsRDF;
use rudof_rdf::rdf_core::term::Object;
use std::collections::HashMap;
use std::fmt::{Debug, Display, Formatter};

/// `sh:select`: the bindings of the only variable a SPARQL SELECT query projects.
#[derive(Debug, Clone)]
pub struct Select {
    query: String,
    prefixes: PrefixMap,
}

impl Select {
    pub fn new(query: String, prefixes: PrefixMap) -> Self {
        Self { query, prefixes }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn prefixes(&self) -> &PrefixMap {
        &self.prefixes
    }

    pub fn evaluate<Rdf: NeighsRDF + Debug>(
        &self,
        store: &Rdf,
        focus: &Rdf::Term,
        scope: &HashMap<String, Rdf::Term>,
        runner: &mut dyn Engine<Rdf>,
        _: &IRSchema,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        let values = values_clause::<Rdf>(focus, scope)?;
        let query = format!(
            "{}{}",
            prefix_header(&self.prefixes),
            inject_values_into_where(&self.query, &values)
        );
        Ok(runner.select_values(store, &query)?)
    }
}

impl Display for Select {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "Select({})", self.query)
    }
}

/// `sh:sparqlExpr`: the value of a SPARQL expression.
#[derive(Debug, Clone)]
pub struct SparqlExpr {
    expr: String,
    prefixes: PrefixMap,
}

impl SparqlExpr {
    pub fn new(expr: String, prefixes: PrefixMap) -> Self {
        Self { expr, prefixes }
    }

    pub fn expr(&self) -> &str {
        &self.expr
    }

    pub fn prefixes(&self) -> &PrefixMap {
        &self.prefixes
    }

    pub fn evaluate<Rdf: NeighsRDF + Debug>(
        &self,
        store: &Rdf,
        focus: &Rdf::Term,
        scope: &HashMap<String, Rdf::Term>,
        runner: &mut dyn Engine<Rdf>,
        _: &IRSchema,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        let values = values_clause::<Rdf>(focus, scope)?;
        let query = format!(
            "{}SELECT ({} AS ?result) WHERE {{ {values} }}",
            prefix_header(&self.prefixes),
            self.expr
        );
        Ok(runner.select_values(store, &query)?)
    }
}

impl Display for SparqlExpr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "SparqlExpr({})", self.expr)
    }
}

fn prefix_header(prefixes: &PrefixMap) -> String {
    prefixes
        .iter()
        .map(|(prefix, iri)| format!("PREFIX {prefix}: <{iri}>\n"))
        .collect()
}

/// Pre-binds `$this` to the focus node and each scope variable to its value.
fn values_clause<Rdf: NeighsRDF>(focus: &Rdf::Term, scope: &HashMap<String, Rdf::Term>) -> Result<String, IRError> {
    if scope.contains_key("this") {
        return Err(NodeExprEvalError::SparqlThisInScope.into());
    }

    let mut names = vec!["this".to_owned()];
    let mut terms = vec![sparql_term::<Rdf>(focus)?];
    // Sorted, so the query text does not depend on the order of the map
    let mut vars: Vec<_> = scope.iter().collect();
    vars.sort_by(|a, b| a.0.cmp(b.0));
    for (name, term) in vars {
        names.push(name.clone());
        terms.push(sparql_term::<Rdf>(term)?);
    }

    let names = names.iter().map(|n| format!("?{n}")).collect::<Vec<_>>().join(" ");
    Ok(format!("VALUES ({names}) {{ ({}) }}", terms.join(" ")))
}

/// SPARQL has no syntax for a given blank node, so a VALUES clause cannot bind one.
fn sparql_term<Rdf: NeighsRDF>(term: &Rdf::Term) -> Result<String, IRError> {
    match Rdf::term_as_object(term)? {
        Object::BlankNode(_) => Err(NodeExprEvalError::SparqlBlankNode(term.to_string()).into()),
        _ => Ok(term.to_string()),
    }
}
