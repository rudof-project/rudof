//! The constraints of RDF 1.2 in SHACL.
//!
//! SHACL Core has `sh:reifierShape` for the reifiers of a triple. The other constraints need node
//! expressions, and the ones about a triple with any predicate also need SPARQL.

use crate::shacl::ShapesBuilder;
use crate::{Cardinality, CoShaMoError, NodeKind, NonAsserted, OrderedSet, Path, Property, Shape, TripleTerm};
use crate::{ReifierBlock, Value, ValueConstraint};
use prefixmap::IriRef;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::SHACLPath;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use rudof_rdf::rdf_core::term::{IriOrBlankNode, Object};
use shacl::ast::{ASTComponent, ASTNodeExpr, ReifierInfo};
use shacl::sparql_functions::SparqlFunction;

type Result<T> = std::result::Result<T, CoShaMoError>;

fn call(function: SparqlFunction, arguments: impl IntoIterator<Item = ASTNodeExpr>) -> ASTNodeExpr {
    ASTNodeExpr::Function {
        function,
        arguments: arguments.into_iter().collect(),
    }
}

/// The node that the expression is about.
fn focus_node() -> ASTNodeExpr {
    ASTNodeExpr::Var("focusNode".to_owned())
}

/// The focus node of the shape, inside `shnex:flatMap`.
fn value() -> ASTNodeExpr {
    ASTNodeExpr::Var("value".to_owned())
}

/// `subject`, `predicate` or `object` of the focus node.
fn part(function: SparqlFunction) -> ASTNodeExpr {
    call(function, [focus_node()])
}

fn iri(iri: &IriS) -> ASTNodeExpr {
    ASTNodeExpr::Iri(IriRef::iri(iri.clone()))
}

fn string(text: &str) -> ASTNodeExpr {
    ASTNodeExpr::Literal(ConcreteLiteral::str(text))
}

fn path_values(path: SHACLPath, focus_node: Option<ASTNodeExpr>) -> ASTNodeExpr {
    ASTNodeExpr::PathValues {
        path,
        focus_node: focus_node.map(Box::new),
    }
}

/// `sparql:logical-and` and `sparql:logical-or` have two arguments. `None` without tests.
fn join(function: SparqlFunction, tests: Vec<ASTNodeExpr>) -> Option<ASTNodeExpr> {
    let mut tests = tests.into_iter().rev();
    let last = tests.next()?;
    Some(tests.fold(last, |rest, test| call(function, [test, rest])))
}

/// The test, or `false` if the focus node does not satisfy `condition`. Without the condition, the
/// functions of the test could give an error.
fn guarded(condition: SparqlFunction, test: ASTNodeExpr) -> ASTNodeExpr {
    let otherwise = ASTNodeExpr::Literal(ConcreteLiteral::boolean(false));
    call(SparqlFunction::If, [call(condition, [focus_node()]), test, otherwise])
}

/// True if the graph has the triple of the focus node, which has this predicate.
fn is_asserted(predicate: &IriS) -> ASTNodeExpr {
    let objects = path_values(SHACLPath::iri(predicate.clone()), Some(part(SparqlFunction::Subject)));
    let same = ASTNodeExpr::Intersection(vec![objects, part(SparqlFunction::Object)]);
    ASTNodeExpr::Exists(Box::new(same))
}

/// Finds the triple terms that are an error. A path needs a constant predicate, but a triple
/// pattern does not.
fn find_errors(asserted: bool) -> ASTComponent {
    let not = if asserted { "NOT " } else { "" };
    let select = format!(
        "SELECT $this WHERE {{
  FILTER isTRIPLE($this)
  BIND(SUBJECT($this) AS ?s) BIND(PREDICATE($this) AS ?p) BIND(OBJECT($this) AS ?o)
  FILTER {not}EXISTS {{ ?s ?p ?o }}
}}"
    );
    ASTComponent::BasicSparql {
        select,
        message: None,
        severity: None,
        deactivated: None,
        prefixes: None,
    }
}

/// The predicates of a triple term, if they are known.
fn known_predicates(predicate: &ValueConstraint) -> Option<Vec<&IriS>> {
    let ValueConstraint::Values(values) = predicate else {
        return None;
    };
    let iris = values.iter().map(|value| match value {
        Value::Iri(iri) => Some(iri),
        _ => None,
    });
    iris.collect()
}

/// The blocks that `sh:reifierShape` can represent: all the reifiers conform to the same shape.
pub(crate) fn core_reifiers(path: &Path, property: &Property) -> Option<Vec<ReifierBlock>> {
    if !path.is_predicate() {
        return None;
    }
    let groups = property.reifier_groups()?.into_iter();
    groups
        .map(|mut blocks| {
            let block = blocks.pop().filter(|_| blocks.is_empty())?;
            let is_core = block.cardinality.min() <= 1 && block.cardinality.max().is_none();
            is_core.then_some(block)
        })
        .collect()
}

/// The non-asserted triples that a closed shape does not allow.
pub(crate) fn forbidden_paths(shape: &Shape) -> Vec<Path> {
    if !shape.closed_non_asserted() {
        return Vec::new();
    }
    let mut own = OrderedSet::new();
    let mut other: Option<OrderedSet<IriS>> = None;
    for (path, _) in shape.triple_properties() {
        match path {
            Path::NonAsserted(NonAsserted::Predicate(predicate)) => _ = own.insert(predicate.clone()),
            Path::NonAsserted(NonAsserted::Except(except)) => {
                let except = except.iter().filter(|p| other.as_ref().is_none_or(|o| o.contains(p)));
                other = Some(except.cloned().collect());
            },
            _ => {},
        }
    }
    match other {
        None => vec![Path::NonAsserted(NonAsserted::Except(own))],
        Some(except) => {
            let missing = except.into_iter().filter(|predicate| !own.contains(predicate));
            missing.map(|p| Path::NonAsserted(NonAsserted::Predicate(p))).collect()
        },
    }
}

/// True if the constraint needs an `sh:expression` or an `sh:sparql` about the node. In a property
/// shape, they do not see a value as the focus node.
pub(crate) fn needs_node_shape(constraint: &ValueConstraint) -> bool {
    matches!(
        constraint,
        ValueConstraint::TripleTerm(_) | ValueConstraint::Language(_) | ValueConstraint::Direction(_)
    )
}

impl ShapesBuilder<'_> {
    /// The components of a constraint that [`needs_node_shape`].
    pub(crate) fn add_node_expressions(&mut self, constraint: &ValueConstraint) -> Result<Vec<ASTComponent>> {
        Ok(match constraint {
            ValueConstraint::TripleTerm(triple_term) => self.convert_triple_term(triple_term)?,
            ValueConstraint::Language(lang) => {
                // The language tags are not case-sensitive
                let lang_of_node = call(SparqlFunction::LCase, [part(SparqlFunction::Lang)]);
                let same = call(
                    SparqlFunction::Equals,
                    [lang_of_node, string(&lang.as_str().to_lowercase())],
                );
                vec![self.expression(guarded(SparqlFunction::HasLang, same))]
            },
            ValueConstraint::Direction(direction) => {
                let direction = string(&direction.to_string());
                let same = call(SparqlFunction::Equals, [part(SparqlFunction::LangDir), direction]);
                vec![self.expression(guarded(SparqlFunction::HasLangDir, same))]
            },
            _ => Vec::new(),
        })
    }

    pub(crate) fn has_node_expressions(&self) -> bool {
        self.has_node_expressions
    }

    fn expression(&mut self, expr: ASTNodeExpr) -> ASTComponent {
        self.has_node_expressions = true;
        let source = self.new_id("expression");
        ASTComponent::Expression { expr, source }
    }

    fn convert_triple_term(&mut self, triple_term: &TripleTerm) -> Result<Vec<ASTComponent>> {
        let mut tests = Vec::new();
        let functions = [
            SparqlFunction::Subject,
            SparqlFunction::Predicate,
            SparqlFunction::Object,
        ];
        for (function, constraint) in functions.into_iter().zip(triple_term.parts()) {
            tests.extend(self.test_part(function, constraint)?);
        }
        let mut components = Vec::new();
        if let Some(asserted) = triple_term.asserted {
            match known_predicates(&triple_term.predicate) {
                Some(predicates) => {
                    let is_only = predicates.len() == 1;
                    let predicates = predicates.into_iter().map(|predicate| {
                        let same = call(
                            SparqlFunction::SameTerm,
                            [part(SparqlFunction::Predicate), iri(predicate)],
                        );
                        if is_only {
                            is_asserted(predicate)
                        } else {
                            call(SparqlFunction::LogicalAnd, [same, is_asserted(predicate)])
                        }
                    });
                    let test = join(SparqlFunction::LogicalOr, predicates.collect());
                    tests.extend(test.map(|test| {
                        if asserted {
                            test
                        } else {
                            call(SparqlFunction::LogicalNot, [test])
                        }
                    }));
                },
                None => components.push(find_errors(asserted)),
            }
        }
        components.push(match join(SparqlFunction::LogicalAnd, tests) {
            Some(tests) => self.expression(guarded(SparqlFunction::IsTriple, tests)),
            None => ASTComponent::NodeKind(vec![NodeKind::TripleTerm.into()]),
        });
        Ok(components)
    }

    /// Tests a part of the triple term in the focus node.
    fn test_part(&mut self, function: SparqlFunction, constraint: &ValueConstraint) -> Result<Option<ASTNodeExpr>> {
        Ok(Some(match constraint {
            ValueConstraint::Any => return Ok(None),
            ValueConstraint::NodeKind(NodeKind::Iri) => call(SparqlFunction::IsIri, [part(function)]),
            ValueConstraint::Values(values) if values.len() == 1 && matches!(values.first(), Some(Value::Iri(_))) => {
                let predicate = known_predicates(constraint).unwrap_or_default().into_iter().map(iri);
                call(SparqlFunction::SameTerm, [part(function)].into_iter().chain(predicate))
            },
            _ => ASTNodeExpr::MatchAll {
                match_all: self.shared_shape_id(constraint)?,
                nodes: Box::new(part(function)),
            },
        }))
    }

    /// The triple terms of the triples of the focus node with a path.
    fn triples(&mut self, path: &Path) -> Result<ASTNodeExpr> {
        let (nodes, flat_map) = match path {
            Path::Predicate(predicate) => (
                path_values(SHACLPath::iri(predicate.clone()), None),
                call(SparqlFunction::Triple, [value(), iri(predicate), focus_node()]),
            ),
            Path::Inverse(predicate) => (
                path_values(SHACLPath::inverse(SHACLPath::iri(predicate.clone())), None),
                call(SparqlFunction::Triple, [focus_node(), iri(predicate), value()]),
            ),
            Path::NonAsserted(kind) => {
                // No path goes from a node to the triple terms, so it searches all the nodes
                let values = |iris: Vec<&IriS>| {
                    ValueConstraint::Values(iris.into_iter().map(|iri| Value::Iri(iri.clone())).collect())
                };
                let (predicate, own_part) = match kind {
                    NonAsserted::Predicate(p) => (values(vec![p]), SparqlFunction::Subject),
                    NonAsserted::Inverse(p) => (values(vec![p]), SparqlFunction::Object),
                    NonAsserted::Except(others) => (values(others.iter().collect()).negate(), SparqlFunction::Subject),
                };
                let triple_term = ValueConstraint::from(TripleTerm {
                    predicate,
                    asserted: Some(false),
                    ..TripleTerm::default()
                });
                let some = ReifierBlock {
                    reifier: ValueConstraint::Any,
                    cardinality: Cardinality::new(1, None),
                };
                let reified = Property::default().with_reifiers([some]).triple().clone();
                let nodes = self.shared_shape_id(&ValueConstraint::and([reified, triple_term]))?;
                let is_own = call(SparqlFunction::SameTerm, [part(own_part), value()]);
                (
                    ASTNodeExpr::NodesMatching(nodes),
                    ASTNodeExpr::IfExpression {
                        if_condition: Box::new(is_own),
                        then: Some(Box::new(focus_node())),
                        else_expression: None,
                    },
                )
            },
            _ => {
                return Err(CoShaMoError::not_implemented(format!(
                    "a constraint on the triples of the path {path} in SHACL"
                )));
            },
        };
        Ok(ASTNodeExpr::FlatMap {
            flat_map: Box::new(flat_map),
            nodes: Box::new(nodes),
        })
    }

    /// All the triples with the path satisfy the constraint.
    pub(crate) fn match_triples(&mut self, path: &Path, constraint: &ValueConstraint) -> Result<Option<ASTComponent>> {
        if constraint.is_any() || *constraint == TripleTerm::default().into() {
            return Ok(None);
        }
        let expr = ASTNodeExpr::MatchAll {
            match_all: self.shared_shape_id(constraint)?,
            nodes: Box::new(self.triples(path)?),
        };
        Ok(Some(self.expression(expr)))
    }

    /// The number of triples with the path that satisfy the constraint.
    pub(crate) fn count_triples(
        &mut self,
        path: &Path,
        constraint: &ValueConstraint,
        cardinality: Cardinality,
    ) -> Result<Vec<ASTComponent>> {
        if cardinality == Cardinality::ANY {
            return Ok(Vec::new());
        }
        let mut triples = self.triples(path)?;
        if !constraint.is_any() && *constraint != TripleTerm::default().into() {
            triples = ASTNodeExpr::Filter {
                filter_shape: self.shared_shape_id(constraint)?,
                nodes: Box::new(triples),
            };
        }
        let compare = |function, n: u32| {
            let count = ASTNodeExpr::Count(Box::new(triples.clone()));
            let n = ASTNodeExpr::Literal(ConcreteLiteral::integer(n.into()));
            call(function, [count, n])
        };
        let exists = ASTNodeExpr::Exists(Box::new(triples.clone()));
        let tests = match (cardinality.min(), cardinality.max()) {
            (0, Some(0)) => vec![call(SparqlFunction::LogicalNot, [exists])],
            (min, Some(max)) if min == max => vec![compare(SparqlFunction::Equals, min)],
            (min, max) => {
                let min = match min {
                    0 => None,
                    1 => Some(exists),
                    min => Some(compare(SparqlFunction::GreaterThanOrEqual, min)),
                };
                let max = max.map(|max| compare(SparqlFunction::LessThanOrEqual, max));
                min.into_iter().chain(max).collect()
            },
        };
        Ok(tests.into_iter().map(|test| self.expression(test)).collect())
    }

    /// `sh:reifierShape` and `sh:reificationRequired`.
    pub(crate) fn add_reifier_info(&mut self, blocks: &[ReifierBlock]) -> Result<Option<ReifierInfo>> {
        let required = blocks.iter().any(|block| block.cardinality.min() > 0);
        let mut reifiers: Vec<_> = blocks.iter().map(|block| &block.reifier).collect();
        reifiers.retain(|reifier| !reifier.is_any());
        if required && reifiers.is_empty() {
            // Without sh:reifierShape, sh:reificationRequired has no effect
            reifiers.push(&ValueConstraint::Any);
        }
        let shapes = reifiers
            .into_iter()
            .map(|r| self.shape_id(r))
            .collect::<Result<Vec<_>>>()?;
        Ok((!shapes.is_empty()).then(|| ReifierInfo::new(required, shapes)))
    }

    /// The shape of a constraint in a node expression. Equal constraints have the same shape,
    /// because a schema usually repeats them.
    fn shared_shape_id(&mut self, constraint: &ValueConstraint) -> Result<IriOrBlankNode> {
        let id = if let Some(id) = self.shared.get(constraint) {
            id.clone()
        } else {
            let id = self.shape_id(constraint)?;
            self.shared.insert(constraint.clone(), id.clone());
            id
        };
        match id {
            Object::Iri(iri) => Ok(IriOrBlankNode::Iri(iri)),
            Object::BlankNode(id) => Ok(IriOrBlankNode::BlankNode(id)),
            other => Err(CoShaMoError::ShaclError {
                error: format!("{other} cannot be a shape"),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CoShaMo, ShEx2CoShaMo, coshamo2shacl};
    use shacl::ir::{IRComponent, IRSchema};
    use shex_ast::ShExParser;

    fn from_shex(shex: &str) -> CoShaMo {
        let source = IriS::new_unchecked("http://e.org/schema");
        let prefixes = "PREFIX : <http://e.org/> PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>";
        let schema = ShExParser::parse(&format!("{prefixes} {shex}"), None, &source).unwrap();
        ShEx2CoShaMo::default().convert(&schema).unwrap()
    }

    fn to_shacl(shex: &str) -> IRSchema {
        coshamo2shacl(&from_shex(shex)).unwrap_or_else(|e| panic!("{shex}: {e}"))
    }

    fn components(schema: &IRSchema) -> impl Iterator<Item = &IRComponent> {
        schema.iter().flat_map(|(_, shape)| shape.components())
    }

    fn count(schema: &IRSchema, is_counted: impl Fn(&IRComponent) -> bool) -> usize {
        components(schema).filter(|component| is_counted(component)).count()
    }

    fn expressions(schema: &IRSchema) -> usize {
        count(schema, |c| matches!(c, IRComponent::Expression(_)))
    }

    fn reifier_info(schema: &IRSchema) -> Option<&shacl::ir::ReifierInfo> {
        schema.iter().find_map(|(_, shape)| shape.reifier_info())
    }

    #[test]
    fn reifiers_with_the_same_shape_need_no_node_expression() {
        // sh:reificationRequired has no effect without sh:reifierShape, so the shape can be empty
        for (shex, required) in [
            (":S { :p IRI {| :q . |} * }", false),
            (":S { :p IRI {| :q . |} + }", true),
            (":S { :p IRI {| . |} + }", true),
        ] {
            let schema = to_shacl(shex);
            assert_eq!(expressions(&schema), 0, "{shex}");
            let info = reifier_info(&schema).unwrap_or_else(|| panic!("{shex}: no sh:reifierShape"));
            assert_eq!(
                (info.reification_required(), info.reifier_shape().len()),
                (required, 1),
                "{shex}"
            );
            let back = crate::Shacl2CoShaMo::default().convert(&schema).unwrap();
            assert_eq!(back.shapes(), from_shex(shex).shapes(), "{shex}");
        }
        for shex in [
            ":S { :p IRI {| :q . |} }",
            ":S { :p IRI {| :q . |} + {| :r . |} * }",
            ":S { ^:p IRI {| :q . |} * }",
        ] {
            let schema = to_shacl(shex);
            assert!(reifier_info(&schema).is_none(), "{shex}");
            assert!(expressions(&schema) > 0, "{shex}");
        }
    }

    #[test]
    fn an_impossible_number_of_triples_is_impossible_in_shacl() {
        // At least one, and none
        let schema = to_shacl(":S { NONASSERTED :p . {0} } AND { NONASSERTED :p . + }");
        let on_shape = |schema: &IRSchema| {
            let shape = schema.get_shape(&Object::iri(IriS::new_unchecked("http://e.org/S")));
            shape.unwrap().components().len()
        };
        assert_eq!(on_shape(&schema), 2);
        assert_eq!(on_shape(&to_shacl(":S { NONASSERTED :p . {0} }")), 1);
    }

    #[test]
    fn only_an_unknown_predicate_needs_sparql() {
        let sparql = |shex| count(&to_shacl(shex), |c| matches!(c, IRComponent::BasicSparql(_)));
        assert_eq!(sparql(":S { NONASSERTED :p IRI }"), 0);
        assert_eq!(sparql(":S ASSERTED <<( . [ :p :q ] . )>>"), 0);
        assert_eq!(sparql(":S ASSERTED <<( . . . )>>"), 1);
        assert_eq!(sparql(":S CLOSED NONASSERTED { :p . }"), 1);
    }

    #[test]
    fn the_prefixes_of_the_node_expressions_are_in_the_schema() {
        let has_prefix = |shex| to_shacl(shex).prefix_map().find("shnex").is_some();
        assert!(has_prefix(":S { NONASSERTED :p IRI }"));
        assert!(!has_prefix(":S { :p IRI }"));
    }

    #[test]
    fn recursion_only_works_outside_the_node_expressions() {
        for shex in [
            ":S { :says <<( . :p @:S )>> ? }",
            ":S { NONASSERTED :p @:S * }",
            ":S { :p . {| @:S |} }",
        ] {
            let error = coshamo2shacl(&from_shex(shex)).unwrap_err().to_string();
            assert!(
                error.contains("a recursive reference to http://e.org/S"),
                "{shex}: {error}"
            );
        }
        for shex in [":S { :p @:S * {| :q . |} }", ":S { :p . * {| @:S |} * }"] {
            to_shacl(shex);
        }
    }
}
