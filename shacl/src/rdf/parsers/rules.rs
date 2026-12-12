//! Parses the SHACL inference rules of a shapes graph.
//!
//! See <https://www.w3.org/TR/shacl12-inference-rules/>.

use crate::ast::{ASTNodeExpr, ASTRule, ASTRuleKind, ASTRuleSet, ASTRules, SparqlRuleQuery, TripleRuleExprs};
use crate::rdf::error::ShaclParserError;
use crate::rdf::parsers::collect_prefixes;
use crate::rdf::parsers::node_expr::node_expr_from_term;
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::FocusRDF;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::ParseBudget;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use rudof_rdf::rdf_core::term::{Object, Triple};
use rudof_rdf::rdf_core::vocabs::{OwlVocab, RdfVocab, ShaclVocab};
use rust_decimal::Decimal;
use std::collections::{BTreeSet, HashMap, HashSet};

const SH: &str = "http://www.w3.org/ns/shacl#";

fn sh(local: &str) -> IriS {
    IriS::new_unchecked(&format!("{SH}{local}"))
}

/// The rules of a shapes graph, and the nodes that the rules use as shapes.
pub(crate) struct ParsedRules {
    pub rules: ASTRules,
    /// The shapes that link to rules and the conditions of the rules.
    pub shapes: Vec<Object>,
}

pub(crate) fn parse_rules<RDF: FocusRDF>(rdf: &mut RDF, budget: &ParseBudget) -> Result<ParsedRules, ShaclParserError> {
    let links = with_predicate(rdf, &sh("rule"))?;
    let mut rule_nodes: BTreeSet<Object> = links.iter().map(|(_, rule)| rule.clone()).collect();
    rule_nodes.extend(with_predicate(rdf, &sh("hasRule"))?.into_iter().map(|(_, rule)| rule));
    for class in ["Rule", "SPARQLRule", "TripleRule"] {
        rule_nodes.extend(instances_of(rdf, &sh(class))?);
    }

    let mut shapes_of: HashMap<Object, Vec<Object>> = HashMap::new();
    for (shape, rule) in &links {
        shapes_of.entry(rule.clone()).or_default().push(shape.clone());
    }

    let mut shapes: Vec<Object> = links.into_iter().map(|(shape, _)| shape).collect();
    let mut rules = Vec::new();
    for node in rule_nodes {
        let mut rule = parse_rule(rdf, &node, budget)?;
        rule.shapes = shapes_of.remove(&node).unwrap_or_default();
        rule.shapes.sort_by_key(ToString::to_string);
        rule.shapes.dedup();
        shapes.extend(rule.conditions.iter().cloned());
        rules.push(rule);
    }

    let mut rule_sets = HashMap::new();
    for node in instances_of(rdf, &sh("RuleSet"))? {
        let rule_set = ASTRuleSet {
            rules: objects(rdf, &node, &sh("hasRule"))?,
            includes: objects(rdf, &node, &sh("includesRuleSet"))?,
            rule_processors: objects(rdf, &node, &sh("ruleProcessor"))?,
        };
        rule_sets.insert(node, rule_set);
    }

    let entailments = with_predicate(rdf, &ShaclVocab::sh_entailment())?
        .into_iter()
        .map(|(_, value)| value)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    Ok(ParsedRules {
        rules: ASTRules {
            rules,
            rule_sets,
            entailments,
        },
        shapes,
    })
}

fn parse_rule<RDF: FocusRDF>(rdf: &mut RDF, node: &Object, budget: &ParseBudget) -> Result<ASTRule, ShaclParserError> {
    let types = objects(rdf, node, &RdfVocab::rdf_type())?;
    let kind = if types.contains(&Object::iri(sh("SPARQLRule"))) {
        sparql_rule(rdf, node)?
    } else if types.contains(&Object::iri(sh("TripleRule"))) {
        triple_rule(rdf, node, budget)?
    } else if let Some(template) = template_of(rdf, &types)? {
        template_rule(rdf, node, &template)?
    } else {
        ASTRuleKind::Unsupported(types)
    };

    let mut rule = ASTRule::new(node.clone(), kind);
    rule.deactivated = boolean(rdf, node, &ShaclVocab::sh_deactivated())?;
    rule.run_once = boolean(rdf, node, &sh("runOnce"))?;
    rule.layer = number(rdf, node, &sh("layer"))?;
    rule.order = number(rdf, node, &ShaclVocab::sh_order())?;
    rule.conditions = with_superclasses(rdf, objects(rdf, node, &sh("condition"))?)?;
    rule.rule_processors = objects(rdf, node, &sh("ruleProcessor"))?;
    rule.expected_predicates = objects(rdf, node, &sh("expectedPredicate"))?
        .into_iter()
        .filter_map(|o| match o {
            Object::Iri(iri) => Some(iri),
            _ => None,
        })
        .collect();
    Ok(rule)
}

/// `conditions`, and the superclasses of those that are shape classes that are shape classes too.
fn with_superclasses<RDF: FocusRDF>(rdf: &RDF, conditions: Vec<Object>) -> Result<Vec<Object>, ShaclParserError> {
    let subclass_of = IriS::new_unchecked("http://www.w3.org/2000/01/rdf-schema#subClassOf");
    let mut out = Vec::new();
    let mut pending: Vec<Object> = conditions.iter().filter(|c| is_shape_class(rdf, c)).cloned().collect();
    while let Some(class) = pending.pop() {
        for superclass in objects(rdf, &class, &subclass_of)? {
            if is_shape_class(rdf, &superclass) && !conditions.contains(&superclass) && !out.contains(&superclass) {
                out.push(superclass.clone());
                pending.push(superclass);
            }
        }
    }
    let mut conditions = conditions;
    conditions.extend(out);
    Ok(conditions)
}

/// Whether `node` is a SHACL instance of both `sh:NodeShape` and `rdfs:Class`.
fn is_shape_class<RDF: FocusRDF>(rdf: &RDF, node: &Object) -> bool {
    let Ok(types) = objects(rdf, node, &RdfVocab::rdf_type()) else {
        return false;
    };
    let rdfs_class = Object::iri(IriS::new_unchecked("http://www.w3.org/2000/01/rdf-schema#Class"));
    types.contains(&Object::iri(sh("ShapeClass")))
        || (types.contains(&Object::iri(ShaclVocab::sh_node_shape())) && types.contains(&rdfs_class))
}

/// The query of a `sh:SPARQLRule`.
fn sparql_rule<RDF: FocusRDF>(rdf: &mut RDF, node: &Object) -> Result<ASTRuleKind, ShaclParserError> {
    Ok(match construct_query(rdf, node)? {
        Ok(query) => ASTRuleKind::Sparql(SparqlRuleQuery {
            query,
            bindings: Vec::new(),
        }),
        Err(msg) => ASTRuleKind::Invalid(msg),
    })
}

/// The `sh:construct` of `node`, with the prefixes it declares.
fn construct_query<RDF: FocusRDF>(rdf: &mut RDF, node: &Object) -> Result<Result<String, String>, ShaclParserError> {
    let constructs = objects(rdf, node, &sh("construct"))?;
    let construct = match constructs.as_slice() {
        [Object::Literal(lit)] => lit.lexical_form(),
        [] => return Ok(Err(format!("{node} has no value for sh:construct"))),
        _ => return Ok(Err(format!("{node} must have one string as the value of sh:construct"))),
    };
    let prefixes = prefixes(rdf, node)?;
    let mut query: String = prefixes
        .iter()
        .map(|(prefix, iri)| format!("PREFIX {prefix}: <{iri}>\n"))
        .collect();
    query.push_str(&construct);
    Ok(Ok(query))
}

/// The prefixes of the values of `sh:prefixes` at `node`, or, without one, those that the shapes
/// graph declares for itself.
fn prefixes<RDF: FocusRDF>(rdf: &mut RDF, node: &Object) -> Result<PrefixMap, ShaclParserError> {
    let mut sources = objects(rdf, node, &ShaclVocab::sh_prefixes())?;
    if sources.is_empty() {
        for class in [
            OwlVocab::owl_ontology(),
            sh("ShapesGraph"),
            sh("RulesGraph"),
            sh("DataGraph"),
        ] {
            sources.extend(instances_of(rdf, &class)?);
        }
        // A graph that declares prefixes for itself need not have a type, as in the test suite
        if sources.is_empty() {
            sources.extend(
                with_predicate(rdf, &ShaclVocab::sh_declare())?
                    .into_iter()
                    .map(|(declarer, _)| declarer),
            );
        }
    } else {
        // `sh:prefixes/(^owl:versionIRI)?`
        let mut versioned = Vec::new();
        for source in &sources {
            versioned.extend(subjects(
                rdf,
                &IriS::new_unchecked("http://www.w3.org/2002/07/owl#versionIRI"),
                source,
            )?);
        }
        sources.extend(versioned);
    }

    let mut pm = PrefixMap::new();
    let mut visited = HashSet::new();
    for source in sources {
        collect_prefixes(rdf, &RDF::object_as_term(&source), &mut pm, &mut visited);
    }
    Ok(pm)
}

/// The SPARQL rule template among `types`, a SHACL instance of `sh:SPARQLRuleTemplate`.
fn template_of<RDF: FocusRDF>(rdf: &RDF, types: &[Object]) -> Result<Option<Object>, ShaclParserError> {
    let templates = instances_of(rdf, &sh("SPARQLRuleTemplate"))?;
    Ok(types.iter().find(|t| templates.contains(t)).cloned())
}

/// The query of a rule whose type is the SPARQL rule template `template`.
fn template_rule<RDF: FocusRDF>(
    rdf: &mut RDF,
    node: &Object,
    template: &Object,
) -> Result<ASTRuleKind, ShaclParserError> {
    let query = match construct_query(rdf, template)? {
        Ok(query) => query,
        Err(msg) => return Ok(ASTRuleKind::Invalid(msg)),
    };
    let mut bindings = Vec::new();
    for parameter in objects(rdf, template, &ShaclVocab::sh_parameter())? {
        let Some(Object::Iri(path)) = objects(rdf, &parameter, &ShaclVocab::sh_path())?.into_iter().next() else {
            return Ok(ASTRuleKind::Invalid(format!(
                "a parameter of {template} has no IRI as the value of sh:path"
            )));
        };
        let name = local_name(&path);
        match objects(rdf, node, &path)?.into_iter().next() {
            Some(value) => bindings.push((name, value)),
            None if boolean(rdf, &parameter, &ShaclVocab::sh_optional())? => {},
            None => {
                return Ok(ASTRuleKind::Invalid(format!(
                    "{node} has no value for the parameter {path} of {template}"
                )));
            },
        }
    }
    Ok(ASTRuleKind::Sparql(SparqlRuleQuery { query, bindings }))
}

/// The node expressions of a `sh:TripleRule`.
fn triple_rule<RDF: FocusRDF>(
    rdf: &mut RDF,
    node: &Object,
    budget: &ParseBudget,
) -> Result<ASTRuleKind, ShaclParserError> {
    let mut exprs = TripleRuleExprs {
        subject: None,
        predicate: None,
        object: None,
    };
    for (property, slot) in [
        ("subject", &mut exprs.subject),
        ("predicate", &mut exprs.predicate),
        ("object", &mut exprs.object),
    ] {
        let values = objects(rdf, node, &sh(property))?;
        let expr = match values.as_slice() {
            [] => None,
            [value] => match node_expr(rdf, value, budget) {
                Ok(expr) => Some(expr),
                Err(e) => return Ok(ASTRuleKind::Invalid(format!("sh:{property} of {node}: {e}"))),
            },
            _ => return Ok(ASTRuleKind::Invalid(format!("{node} has more than one sh:{property}"))),
        };
        *slot = expr;
    }
    Ok(ASTRuleKind::Triple(Box::new(exprs)))
}

fn node_expr<RDF: FocusRDF>(
    rdf: &mut RDF,
    value: &Object,
    budget: &ParseBudget,
) -> Result<ASTNodeExpr, ShaclParserError> {
    let term = RDF::object_as_term(value);
    Ok(budget.spend(rdf, |rdf, steps| node_expr_from_term(&term, rdf, 0, steps))?)
}

/// The name of the variable of a parameter: the local name of its path.
fn local_name(iri: &IriS) -> String {
    let s = iri.as_str();
    s.rsplit(['#', '/', ':']).next().unwrap_or(s).to_owned()
}

fn boolean<RDF: FocusRDF>(rdf: &RDF, node: &Object, pred: &IriS) -> Result<bool, ShaclParserError> {
    Ok(objects(rdf, node, pred)?.iter().any(|o| match o {
        Object::Literal(ConcreteLiteral::BooleanLiteral(b)) => *b,
        Object::Literal(lit) => lit.lexical_form() == "true",
        _ => false,
    }))
}

fn number<RDF: FocusRDF>(rdf: &RDF, node: &Object, pred: &IriS) -> Result<Decimal, ShaclParserError> {
    Ok(objects(rdf, node, pred)?
        .iter()
        .find_map(|o| match o {
            Object::Literal(lit) => lit.lexical_form().parse::<Decimal>().ok(),
            _ => None,
        })
        .unwrap_or(Decimal::ZERO))
}

/// The objects of `node` for `pred`, sorted.
fn objects<RDF: FocusRDF>(rdf: &RDF, node: &Object, pred: &IriS) -> Result<Vec<Object>, ShaclParserError> {
    let terms = rdf.objects_for(&RDF::object_as_term(node), &pred.clone().into())?;
    let mut objects: Vec<Object> = terms.iter().map(RDF::term_as_object).collect::<Result<_, _>>()?;
    objects.sort_by_key(ToString::to_string);
    Ok(objects)
}

/// The subjects with `object` for `pred`, sorted.
fn subjects<RDF: FocusRDF>(rdf: &RDF, pred: &IriS, object: &Object) -> Result<Vec<Object>, ShaclParserError> {
    let terms = rdf.subjects_for(&pred.clone().into(), &RDF::object_as_term(object))?;
    let mut subjects: Vec<Object> = terms.iter().map(RDF::term_as_object).collect::<Result<_, _>>()?;
    subjects.sort_by_key(ToString::to_string);
    Ok(subjects)
}

/// The subjects and objects of the triples with `pred`, sorted.
fn with_predicate<RDF: FocusRDF>(rdf: &RDF, pred: &IriS) -> Result<Vec<(Object, Object)>, ShaclParserError> {
    let triples = rdf
        .triples_with_predicate(&pred.clone().into())
        .map_err(|e| ShaclParserError::TriplesLookupError(e.to_string()))?;
    let mut pairs = Vec::new();
    for triple in triples {
        let (s, _, o) = triple.into_components();
        pairs.push((RDF::subject_as_node(&s)?, RDF::term_as_object(&o)?));
    }
    pairs.sort_by_key(|(s, o)| (s.to_string(), o.to_string()));
    pairs.dedup();
    Ok(pairs)
}

/// The SHACL instances of `class`, following `rdfs:subClassOf`.
fn instances_of<RDF: FocusRDF>(rdf: &RDF, class: &IriS) -> Result<BTreeSet<Object>, ShaclParserError> {
    let class = RDF::iris_as_term(class);
    let instances = rdf
        .shacl_instances_of(&class)
        .map_err(|e| ShaclParserError::TriplesLookupError(e.to_string()))?;
    let mut out = BTreeSet::new();
    for s in instances {
        out.insert(RDF::subject_as_node(&s)?);
    }
    Ok(out)
}
