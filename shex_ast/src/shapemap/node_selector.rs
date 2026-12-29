use crate::object_value::ObjectValue;
use crate::shapemap::Pattern;
use crate::shapemap::SHACLPathRef;
use crate::shapemap::ShapemapError;
use crate::shapemap::TripleTermPattern;
use prefixmap::DerefIri;
use prefixmap::IriRef;
use prefixmap::PrefixMap;
use prefixmap::error::PrefixMapError;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::{
    NeighsRDF, query::QueryRDF, term::IriOrBlankNode, term::Object, term::literal::ConcreteLiteral,
};
use serde::Serialize;
use std::fmt::Display;
use thiserror::Error;
// use tracing::trace;

/// A NodeSelector following [ShapeMap spec](https://shexspec.github.io/shape-map/#shapemap-structure) can be used to select RDF Nodes
///
#[derive(Debug, PartialEq, Clone, Serialize)]
pub enum NodeSelector {
    Node(ObjectValue),
    BNode(String),
    /// A triple term. [`ObjectValue`] has no blank nodes, but a triple term can have them.
    TripleTerm(Box<TripleTermPattern>),
    TriplePattern {
        subject: Pattern,
        path: SHACLPathRef,
        object: Pattern,
    },
    Sparql {
        query: String,
    },
    Generic {
        iri: IriS,
        param: String,
    },
}

impl NodeSelector {
    pub fn triple_pattern(subject: Pattern, path: SHACLPathRef, object: Pattern) -> NodeSelector {
        NodeSelector::TriplePattern { subject, path, object }
    }
    pub fn iri_unchecked(str: &str) -> NodeSelector {
        NodeSelector::Node(ObjectValue::iri(IriS::new_unchecked(str)))
    }

    pub fn iri_ref(iri: IriRef) -> NodeSelector {
        NodeSelector::Node(ObjectValue::iri_ref(iri))
    }

    pub fn literal(lit: ConcreteLiteral) -> NodeSelector {
        NodeSelector::Node(ObjectValue::literal(lit))
    }

    pub fn prefixed(alias: &str, local: &str) -> NodeSelector {
        NodeSelector::Node(ObjectValue::prefixed(alias, local))
    }

    pub fn bnode(label: impl Into<String>) -> NodeSelector {
        NodeSelector::BNode(label.into())
    }

    pub fn nodes<R>(&self, rdf: &R) -> Result<Vec<R::Term>, ShapemapError>
    where
        R: QueryRDF,
    {
        match self {
            NodeSelector::Node(value) => {
                let term = match value {
                    ObjectValue::IriRef(iri_ref) => {
                        let iri = iri_ref
                            .get_iri_prefixmap(&rdf.prefixmap().unwrap_or_default())
                            .map_err(|e| ShapemapError::ResolvingIriRef {
                                prefixmap: rdf.prefixmap().unwrap_or_default().to_string(),
                                iri_ref: iri_ref.to_string(),
                                error: e.to_string(),
                            })?;
                        let iri_term = R::Term::from(iri.into_owned());
                        Ok(iri_term.clone())
                    },
                    ObjectValue::Literal(sliteral) => {
                        let lit: R::Literal = sliteral.clone().into();
                        Ok(lit.into())
                    },
                    ObjectValue::TripleTerm(_) => {
                        let prefixmap = rdf.prefixmap().unwrap_or_default();
                        let value = value.clone().deref_iri(None, Some(&prefixmap)).map_err(|e| {
                            ShapemapError::PrefixMapError {
                                node: value.to_string(),
                                error: e.to_string(),
                            }
                        })?;
                        Ok(R::Term::from(Object::from(&value)))
                    },
                }?;
                Ok(vec![term])
            },
            NodeSelector::BNode(label) => {
                let term = R::Term::from(Object::BlankNode(label.clone()));
                Ok(vec![term])
            },
            NodeSelector::TripleTerm(term) => {
                let object = triple_term(term, &rdf.prefixmap().unwrap_or_default()).map_err(|error| {
                    ShapemapError::PrefixMapError {
                        node: term.to_string(),
                        error,
                    }
                })?;
                Ok(vec![R::Term::from(object)])
            },
            NodeSelector::Sparql { query } => {
                let nodes = resolve_query(rdf, query, &[])?;
                Ok(nodes)
            },
            NodeSelector::TriplePattern { subject, path, object } => {
                let mut vars = PatternVars::default();
                let subj_str = mk_vble(subject, &mut vars, &rdf.prefixmap().unwrap_or_default()).map_err(|e| {
                    ShapemapError::PrefixMapError {
                        node: subject.to_string(),
                        error: e.to_string(),
                    }
                })?;
                let path_str = mk_path_str(path, &rdf.prefixmap().unwrap_or_default())?;
                let obj_str = mk_vble(object, &mut vars, &rdf.prefixmap().unwrap_or_default()).map_err(|e| {
                    ShapemapError::PrefixMapError {
                        node: object.to_string(),
                        error: e.to_string(),
                    }
                })?;
                let bnodes: String = vars.bnodes.iter().map(|(var, _)| format!(" ?{var}")).collect();
                let query = format!("SELECT ?focus{bnodes} WHERE {{ {subj_str} {path_str} {obj_str} }}");
                let nodes = resolve_query(rdf, &query, &vars.bnodes)?;
                Ok(nodes)
            },
            _ => todo!(),
        }
    }

    pub fn sparql(query: &str) -> NodeSelector {
        NodeSelector::Sparql {
            query: query.to_owned(),
        }
    }
}

fn mk_path_str(path: &SHACLPathRef, prefixmap: &PrefixMap) -> Result<String, ShapemapError> {
    match path {
        SHACLPathRef::Predicate { pred } => {
            let pred_resolved = prefixmap
                .resolve_iriref(pred.clone())
                .map_err(|e| ShapemapError::PrefixMapError {
                    node: pred.to_string(),
                    error: e.to_string(),
                })?;
            Ok(format!("<{pred_resolved}>"))
        },
        _ => todo!(),
    }
}

/// The variables of the query of a triple pattern, besides `?focus`.
#[derive(Default)]
struct PatternVars {
    wildcards: usize,
    /// In SPARQL a blank node is a variable, so the query selects them and the results are
    /// filtered by their label.
    bnodes: Vec<(String, String)>,
}

fn mk_vble(p: &Pattern, vars: &mut PatternVars, prefixmap: &PrefixMap) -> Result<String, PrefixMapError> {
    match p {
        Pattern::Node(object_value) => mk_term(object_value, prefixmap),
        Pattern::BNode(label) => {
            let var = format!("bnode{}", vars.bnodes.len());
            let term = format!("?{var}");
            vars.bnodes.push((var, label.clone()));
            Ok(term)
        },
        Pattern::TripleTerm(pattern) => Ok(format!(
            "<<( {} <{}> {} )>>",
            mk_vble(&pattern.subject, vars, prefixmap)?,
            prefixmap.resolve_iriref(pattern.predicate.clone())?,
            mk_vble(&pattern.object, vars, prefixmap)?
        )),
        // Two wildcards of a triple term can have different values
        Pattern::Wildcard => {
            vars.wildcards += 1;
            Ok(format!("?any{}", vars.wildcards))
        },
        Pattern::Focus => Ok("?focus".to_owned()),
    }
}

fn triple_term(term: &TripleTermPattern, prefixmap: &PrefixMap) -> Result<Object, String> {
    let resolve = |iri: &IriRef| prefixmap.resolve_iriref(iri.clone()).map_err(|e| e.to_string());
    let object = |pattern: &Pattern| match pattern {
        Pattern::Node(value) => {
            let value = value
                .clone()
                .deref_iri(None, Some(prefixmap))
                .map_err(|e| e.to_string())?;
            Ok(Object::from(&value))
        },
        Pattern::BNode(label) => Ok(Object::BlankNode(label.clone())),
        Pattern::TripleTerm(term) => triple_term(term, prefixmap),
        Pattern::Wildcard | Pattern::Focus => Err(format!("{pattern} cannot be in a triple term that is a node")),
    };
    let subject = match object(&term.subject)? {
        Object::Iri(iri) => IriOrBlankNode::Iri(iri),
        Object::BlankNode(label) => IriOrBlankNode::BlankNode(label),
        Object::Literal(_) | Object::Triple { .. } => {
            return Err(format!("{} cannot be the subject of a triple term", term.subject));
        },
    };
    Ok(Object::Triple {
        subject: Box::new(subject),
        predicate: resolve(&term.predicate)?,
        object: Box::new(object(&term.object)?),
    })
}

fn mk_term(value: &ObjectValue, prefixmap: &PrefixMap) -> Result<String, PrefixMapError> {
    match value {
        ObjectValue::IriRef(iri_ref) => Ok(format!("<{}>", prefixmap.resolve_iriref(iri_ref.clone())?)),
        ObjectValue::Literal(sliteral) => Ok(sliteral.to_string()),
        ObjectValue::TripleTerm(value) => Ok(format!(
            "<<( <{}> <{}> {} )>>",
            prefixmap.resolve_iriref(value.subject.clone())?,
            prefixmap.resolve_iriref(value.predicate.clone())?,
            mk_term(&value.object, prefixmap)?
        )),
    }
}

#[derive(Debug, Error)]
pub enum NodeSelectorError {}

impl NodeSelect for NodeSelector {
    fn select<S>(&self, _rdf: S) -> Result<Vec<S::Term>, NodeSelectorError>
    where
        S: NeighsRDF,
    {
        match self {
            NodeSelector::Node(_node) => {
                todo!()
            },
            NodeSelector::BNode(_) | NodeSelector::TripleTerm(_) => todo!(),
            NodeSelector::TriplePattern { subject, path, object } => match (subject, path, object) {
                (Pattern::Focus, _pred, Pattern::Wildcard) => todo!(),
                (Pattern::Focus, _pred, Pattern::Node(_node)) => todo!(),
                (Pattern::Wildcard, _pred, Pattern::Focus) => todo!(),
                (Pattern::Node(_n), _pred, Pattern::Focus) => todo!(),
                (_, _, _) => todo!(),
            },
            NodeSelector::Sparql { .. } => todo!(),
            NodeSelector::Generic { .. } => todo!(),
        }
    }
}

#[expect(dead_code)]
trait NodeSelect {
    fn select<S>(&self, rdf: S) -> Result<Vec<S::Term>, NodeSelectorError>
    where
        S: NeighsRDF;
}

/// The values of the first variable of `query`, in the solutions where each variable of `bnodes`
/// is the blank node with that label.
fn resolve_query<R>(rdf: &R, query: &str, bnodes: &[(String, String)]) -> Result<Vec<R::Term>, ShapemapError>
where
    R: QueryRDF,
{
    let mut results = Vec::new();
    //trace!("Resolving SPARQL NodeSelector query for rdf\nQuery:\n{query}");
    let query_solutions = rdf
        .query_select(query)
        .map_err(|e| ShapemapError::NodeSelectorQueryError {
            query: query.to_owned(),
            error: e.to_string(),
        })?;
    // trace!("SPARQL NodeSelector query solutions: {}", query_solutions.count());
    for solution in query_solutions.iter() {
        let variables = solution.variables();
        // trace!("SPARQL NodeSelector variables: {:?}", variables);
        let has_bnodes = bnodes.iter().all(|(var, label)| {
            let found = variables.iter().find(|v| v.as_str() == var);
            found
                .and_then(|v| solution.find_solution(v))
                .is_some_and(|term| *term == R::Term::from(Object::BlankNode(label.clone())))
        });
        if !has_bnodes {
            continue;
        }
        if let Some(variable) = variables.first()
            && let Some(value) = solution.find_solution(variable)
        {
            results.push(value.clone())
        }
    }
    Ok(results)
}

impl Display for NodeSelector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NodeSelector::Node(object_value) => {
                write!(f, "{object_value}")?;
                Ok(())
            },
            NodeSelector::BNode(label) => {
                write!(f, "_:{label}")?;
                Ok(())
            },
            NodeSelector::TripleTerm(term) => write!(f, "{term}"),
            NodeSelector::TriplePattern { subject, path, object } => {
                write!(
                    f,
                    "TriplePattern {{ subject: {subject}, path: {path}, object: {object} }}"
                )?;
                Ok(())
            },
            NodeSelector::Sparql { query } => {
                write!(f, "SPARQL \"\"\"{query}\"\"\"")?;
                Ok(())
            },
            NodeSelector::Generic { .. } => todo!(),
        }
    }
}

impl DerefIri for NodeSelector {
    fn deref_iri(self, base: Option<&IriS>, prefixmap: Option<&PrefixMap>) -> Result<Self, prefixmap::DerefError>
    where
        Self: Sized,
    {
        match self {
            NodeSelector::Node(object_value) => {
                let deref = object_value.deref_iri(base, prefixmap)?;
                Ok(NodeSelector::Node(deref))
            },
            NodeSelector::BNode(label) => Ok(NodeSelector::BNode(label)),
            NodeSelector::TripleTerm(term) => Ok(NodeSelector::TripleTerm(term.deref_iri(base, prefixmap)?)),
            NodeSelector::TriplePattern { subject, path, object } => {
                let subject = subject.deref_iri(base, prefixmap)?;
                let path = path.deref_iri(base, prefixmap)?;
                let object = object.deref_iri(base, prefixmap)?;
                Ok(NodeSelector::TriplePattern { subject, path, object })
            },
            NodeSelector::Sparql { query } => {
                // TODO: Maybe deref SPARQL query...
                Ok(NodeSelector::Sparql { query })
            },
            NodeSelector::Generic { iri, param } => Ok(NodeSelector::Generic { iri, param }),
        }
    }
}
