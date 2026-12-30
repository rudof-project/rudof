use crate::error::IRError;
use crate::ir::IRSchema;
use crate::ir::error::NodeExprEvalError;
use crate::node_functions::Scope;
use crate::validator::constraints::inject_values_into_where;
use crate::validator::engine::Engine;
use prefixmap::PrefixMap;
use rudof_rdf::rdf_core::NeighsRDF;
use rudof_rdf::rdf_core::term::Object;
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
        let header = prefix_header(&self.prefixes);
        let bindings = bindings::<Rdf>(focus, scope)?;
        if has_blank_node::<Rdf>(&bindings)? {
            let query = format!("{header}{}", self.query);
            return Ok(runner.select_values_prebound(store, &query, &bindings)?);
        }
        let query = format!(
            "{header}{}",
            inject_values_into_where(&self.query, &values_clause(&bindings))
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
        scope: &Scope<Rdf::Term>,
        runner: &mut dyn Engine<Rdf>,
        _: &IRSchema,
    ) -> Result<Vec<Rdf::Term>, IRError> {
        let header = prefix_header(&self.prefixes);
        let bindings = bindings::<Rdf>(focus, scope)?;
        if has_blank_node::<Rdf>(&bindings)? {
            let query = format!("{header}SELECT ({} AS ?result) WHERE {{ }}", self.expr);
            return Ok(runner.select_values_prebound(store, &query, &bindings)?);
        }
        let query = format!(
            "{header}SELECT ({} AS ?result) WHERE {{ {} }}",
            self.expr,
            values_clause(&bindings)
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

/// `$this` bound to the focus node, and each scope variable bound to its value.
fn bindings<'a, Rdf: NeighsRDF>(
    focus: &'a Rdf::Term,
    scope: &'a Scope<Rdf::Term>,
) -> Result<Vec<(&'a str, &'a Rdf::Term)>, IRError> {
    if scope.variables().contains_key("this") {
        return Err(NodeExprEvalError::SparqlThisInScope.into());
    }
    let mut bindings = vec![("this", focus)];
    // Sorted, so the query text does not depend on the order of the map
    let mut vars: Vec<_> = scope
        .variables()
        .iter()
        .map(|(name, term)| (name.as_str(), term))
        .collect();
    vars.sort_by(|a, b| a.0.cmp(b.0));
    bindings.extend(vars);
    Ok(bindings)
}

/// Whether a query or an expression can read the focus node, which is `$this`. A comment or a string
/// with `$this` also counts.
pub(crate) fn mentions_this(sparql: &str) -> bool {
    sparql.contains("$this") || sparql.contains("?this")
}

/// SPARQL has no syntax for a given blank node, so a VALUES clause cannot bind one.
pub(crate) fn has_blank_node<Rdf: NeighsRDF>(bindings: &[(&str, &Rdf::Term)]) -> Result<bool, IRError> {
    for (_, term) in bindings {
        if matches!(Rdf::term_as_object(term)?, Object::BlankNode(_)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A VALUES clause that binds each variable of `bindings` to its term.
pub(crate) fn values_clause<T: Display>(bindings: &[(&str, &T)]) -> String {
    let names = bindings
        .iter()
        .map(|(n, _)| format!("?{n}"))
        .collect::<Vec<_>>()
        .join(" ");
    let terms = bindings
        .iter()
        .map(|(_, t)| t.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    format!("VALUES ({names}) {{ ({terms}) }}")
}
