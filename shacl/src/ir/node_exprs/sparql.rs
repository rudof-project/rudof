use crate::error::IRError;
use crate::ir::IRSchema;
use crate::ir::components::with_prefixes;
use crate::ir::error::NodeExprEvalError;
use crate::node_functions::Scope;
use crate::validator::engine::Engine;
use prefixmap::PrefixMap;
use rudof_rdf::rdf_core::NeighsRDF;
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
        scope: &Scope<Rdf::Term>,
        runner: &mut dyn Engine<Rdf>,
        _: &IRSchema,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        let query = with_prefixes(&self.query, Some(&self.prefixes));
        let bindings = bindings::<Rdf>(focus, scope)?;
        let bindings: Vec<_> = bindings.iter().map(|(name, term)| (name.as_str(), *term)).collect();
        Ok(runner.select_values(store, &query, &bindings)?)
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

    /// The query with the value of the expression.
    pub(crate) fn to_query(&self) -> String {
        let query = format!("SELECT ({} AS ?result) WHERE {{ }}", self.expr);
        with_prefixes(&query, Some(&self.prefixes))
    }

    pub fn prefixes(&self) -> &PrefixMap {
        &self.prefixes
    }

    pub fn evaluate<Rdf: NeighsRDF + Debug>(
        &self,
        store: &Rdf,
        focus: &Rdf::Term,
        scope: &Scope<Rdf::Term>,
        runner: &mut dyn Engine<Rdf>,
        _: &IRSchema,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        let query = self.to_query();
        let bindings = bindings::<Rdf>(focus, scope)?;
        let bindings: Vec<_> = bindings.iter().map(|(name, term)| (name.as_str(), *term)).collect();
        Ok(runner.select_values(store, &query, &bindings)?)
    }
}

impl Display for SparqlExpr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "SparqlExpr({})", self.expr)
    }
}

/// `$this` bound to the focus node, each scope variable bound to its value, and in the body of a
/// function, `$arg0`, `$arg1`... bound to the arguments.
fn bindings<'a, Rdf: NeighsRDF>(
    focus: &'a Rdf::Term,
    scope: &'a Scope<Rdf::Term>,
) -> Result<Vec<(String, &'a Rdf::Term)>, IRError> {
    if scope.variables().contains_key("this") {
        return Err(NodeExprEvalError::SparqlThisInScope.into());
    }
    let mut bindings = vec![("this".to_owned(), focus)];
    // Sorted, so the query text does not depend on the order of the map
    let mut vars: Vec<_> = scope
        .variables()
        .iter()
        .map(|(name, term)| (name.clone(), term))
        .collect();
    vars.sort_by(|a, b| a.0.cmp(&b.0));
    bindings.extend(vars);
    bindings.extend(scope.values().map(|(i, term)| (format!("arg{i}"), term)));
    Ok(bindings)
}

/// Whether a query or an expression can read the focus node, which is `$this`. A comment or a string
/// with `$this` also counts.
pub(crate) fn mentions_this(sparql: &str) -> bool {
    sparql.contains("$this") || sparql.contains("?this")
}
