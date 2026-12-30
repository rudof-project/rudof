use crate::ast::{ASTComponent, ASTNodeExpr, ASTSchema, ASTShape};
use crate::constraint_components::{Declared, parse_constraint_components};
use crate::node_functions::parse_node_functions;
use crate::rdf::State;
use crate::rdf::error::ShaclParserError;
use crate::rdf::parsers::node_expr::node_expr_from_term;
use crate::rdf::parsers::{list_with_budget, node_shape, parse_rules, property_shape};
use crate::types::ClassHierarchy;
use itertools::Itertools;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::parser::RDFParse;
use rudof_rdf::rdf_core::parser::rdf_node_parser::constructors::{ParseBudget, SuccessParser};
use rudof_rdf::rdf_core::parser::rdf_node_parser::{ParserExt, RDFNodeParse};
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::Triple;
use rudof_rdf::rdf_core::vocabs::{RdfVocab, RdfsVocab, ShaclNodeExprVocab, ShaclVocab};
use rudof_rdf::rdf_core::{Any, FocusRDF, Matcher};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

pub struct ShaclParser<RDF: FocusRDF> {
    rdf_parser: RDFParse<RDF>,
    shapes: HashMap<Object, ASTShape>,
}

impl<RDF: FocusRDF> ShaclParser<RDF> {
    pub fn new(rdf: RDF) -> Self {
        Self {
            rdf_parser: RDFParse::new(rdf),
            shapes: HashMap::new(),
        }
    }

    pub fn parse(&mut self) -> Result<ASTSchema, ShaclParserError> {
        let pm = self.rdf_parser.prefixmap().unwrap_or_default();

        // A path, node expression or list shared by many shapes is parsed for each of them, so they share one budget
        let budget = Arc::default();
        let node_functions = parse_node_functions(self.rdf_parser.rdf_mut(), &budget)?;
        let components = parse_constraint_components(self.rdf_parser.rdf_mut())?;
        let rules = parse_rules(self.rdf_parser.rdf_mut(), &budget)?;
        let mut candidates = self.shapes_candidates(&budget, &components)?;
        candidates.extend(rules.shapes);
        let mut state: State = candidates.into();
        let parser = shape(budget, components.clone());
        while let Some(node) = state.pop_pending() {
            if !self.shapes.contains_key(&node) {
                self.rdf_parser.rdf_mut().set_focus(&node.clone().into());
                // rudof_rdf parses a SHACL path without a check, in about 300 KiB at the depth limit in a debug build
                let shape = crate::with_stack(|| parser.parse_focused(self.rdf_parser.rdf_mut()))?;
                self.shapes.insert(node, shape);
            }
        }

        Ok(
            ASTSchema::new()
                .with_prefixmap(pm)
                .with_shapes(self.shapes.clone())
                .with_class_hierarchy(self.class_hierarchy()?)
                .with_node_functions(node_functions)
                .with_constraint_components(components.to_vec())
                .with_rules(rules.rules), // TODO - Maybe avoid the shapes clone
        )
    }

    /// Parses a node expression from `term`.
    pub fn parse_node_expr(&mut self, term: &RDF::Term) -> Result<ASTNodeExpr, ShaclParserError> {
        let expr = ParseBudget::default().spend(self.rdf_parser.rdf_mut(), |rdf, steps| {
            node_expr_from_term(term, rdf, 0, steps)
        })?;

        Ok(expr)
    }

    /// Shapes candidates are defined in Appendix A of SHACL spec (Syntax rules)
    /// The text is:
    /// A shape is an IRI or blank node s that fulfills at least one of the following conditions in the shapes graph:
    /// - s is a SHACL instance of sh:NodeShape or sh:PropertyShape.
    /// - s is subject of a triple that has sh:targetClass, sh:targetNode, sh:targetObjectsOf or sh:targetSubjectsOf as predicate.
    /// - s is subject of a triple that has a parameter as predicate.
    /// - s is a value of a shape-expecting, non-list-taking parameter such as sh:node,
    ///   or a member of a SHACL list that is a value of a shape-expecting and list-taking parameter such as sh:or.
    fn shapes_candidates(
        &mut self,
        budget: &Arc<ParseBudget>,
        components: &Declared,
    ) -> Result<Vec<Object>, ShaclParserError> {
        // instances of `sh:NodeShape`
        let mut node_shapes_instances = self.get_triples::<_, RDF::IRI, RDF::Term>(
            &Any,
            &RdfVocab::rdf_type().into(),
            &ShaclVocab::sh_node_shape().into(),
        )?;
        // instances of `sh:PropertyShape`
        let property_shapes_instances = self.get_triples::<_, RDF::IRI, RDF::Term>(
            &Any,
            &RdfVocab::rdf_type().into(),
            &ShaclVocab::sh_property_shape().into(),
        )?;
        // instances of `sh:ShapeClass`, a subclass of `sh:NodeShape`
        let shape_class_instances = self.get_triples::<_, RDF::IRI, RDF::Term>(
            &Any,
            &RdfVocab::rdf_type().into(),
            &ShaclVocab::sh_shape_class().into(),
        )?;
        // instances of `sh:Shape`
        let shape_instances = self.get_triples::<_, RDF::IRI, RDF::Term>(
            &Any,
            &RdfVocab::rdf_type().into(),
            &ShaclVocab::sh_shape().into(),
        )?;
        // subjects of sh:targetClass
        let subjects_target_class =
            self.get_triples::<_, RDF::IRI, _>(&Any, &ShaclVocab::sh_target_class().into(), &Any)?;
        // subjects of sh:targetSubjectsOf
        let subjects_target_subjects_of =
            self.get_triples::<_, RDF::IRI, _>(&Any, &ShaclVocab::sh_target_subjects_of().into(), &Any)?;
        // subjects of sh:targetObjectsOf
        let subjects_target_objects_of =
            self.get_triples::<_, RDF::IRI, _>(&Any, &ShaclVocab::sh_target_objects_of().into(), &Any)?;
        // subjects of sh:targetNode
        let subjects_target_node =
            self.get_triples::<_, RDF::IRI, _>(&Any, &ShaclVocab::sh_target_node().into(), &Any)?;
        // subjects of sh:targetWhere
        let subjects_target_where =
            self.get_triples::<_, RDF::IRI, _>(&Any, &ShaclVocab::sh_target_where().into(), &Any)?;
        // Search shape expecting parameters: https://www.w3.org/TR/shacl12-core/#dfn-shape-expecting
        // elements of `sh:and` list
        let sh_and_values = self.get_triples_list(&ShaclVocab::sh_and().into(), "sh:and", budget, |v, ctx| {
            ShaclParserError::ValueNotExpected {
                iri: ctx.to_owned(),
                expected: "subject".to_owned(),
                found: v.to_string(),
            }
        })?;
        // elements of `sh:or` list
        let sh_or_values = self.get_triples_list(&ShaclVocab::sh_or().into(), "sh:or", budget, |v, ctx| {
            ShaclParserError::ValueNotExpected {
                iri: ctx.to_owned(),
                expected: "object".to_owned(),
                found: v.to_string(),
            }
        })?;
        // elements of `sh:not` list
        let sh_not_values = self.objects_with_predicate(&ShaclVocab::sh_not().into())?;
        // subjects with property `sh:property`
        let subjects_property = self.objects_with_predicate(&ShaclVocab::sh_property().into())?;
        // elements of `sh:node` list
        let sh_qualified_value_shape_nodes =
            self.objects_with_predicate(&ShaclVocab::sh_qualified_value_shape().into())?;
        // elements of `sh:node` list
        let sh_node_values = self.objects_with_predicate(&ShaclVocab::sh_node().into())?;
        // values of `sh:condition`
        let sh_condition_values = self.objects_with_predicate(&ShaclVocab::sh_condition().into())?;
        // values of `sh:someValue` and `sh:memberShape`
        let sh_some_value_values = self.objects_with_predicate(&ShaclVocab::sh_some_value().into())?;
        let sh_member_shape_values = self.objects_with_predicate(&ShaclVocab::sh_member_shape().into())?;
        // elements of `sh:xone` list
        let sh_xone_values = self.get_triples_list(&ShaclVocab::sh_xone().into(), "sh:xone", budget, |v, ctx| {
            ShaclParserError::ValueNotExpected {
                iri: ctx.to_owned(),
                expected: "subject".to_owned(),
                found: v.to_string(),
            }
        })?;
        // elements of `sh:reifierShape` list
        let sh_reifier_shape_values = self.objects_with_predicate(&ShaclVocab::sh_reifier_shape().into())?;
        // values of `sh:targetWhere`
        let sh_target_where_values = self.objects_with_predicate(&ShaclVocab::sh_target_where().into())?;
        // SHACL 1.2 node expressions
        let shnex_nodes_matching_values =
            self.objects_with_predicate(&ShaclNodeExprVocab::shnex_nodes_matching().into())?;
        let shnex_filter_shape_values =
            self.objects_with_predicate(&ShaclNodeExprVocab::shnex_filter_shape().into())?;
        let shnex_find_first_values = self.objects_with_predicate(&ShaclNodeExprVocab::shnex_find_first().into())?;
        let shnex_match_all_values = self.objects_with_predicate(&ShaclNodeExprVocab::shnex_match_all().into())?;

        node_shapes_instances.extend(property_shapes_instances);
        node_shapes_instances.extend(shape_instances);
        node_shapes_instances.extend(shape_class_instances);
        node_shapes_instances.extend(subjects_target_class);
        node_shapes_instances.extend(subjects_target_subjects_of);
        node_shapes_instances.extend(subjects_target_objects_of);
        node_shapes_instances.extend(subjects_target_node);
        node_shapes_instances.extend(subjects_target_where);
        node_shapes_instances.extend(sh_and_values);
        node_shapes_instances.extend(sh_or_values);
        node_shapes_instances.extend(sh_not_values);
        node_shapes_instances.extend(subjects_property);
        node_shapes_instances.extend(sh_qualified_value_shape_nodes);
        node_shapes_instances.extend(sh_node_values);
        node_shapes_instances.extend(sh_condition_values);
        node_shapes_instances.extend(sh_some_value_values);
        node_shapes_instances.extend(sh_member_shape_values);
        node_shapes_instances.extend(sh_xone_values);
        node_shapes_instances.extend(sh_reifier_shape_values);
        node_shapes_instances.extend(sh_target_where_values);
        node_shapes_instances.extend(shnex_nodes_matching_values);
        node_shapes_instances.extend(shnex_filter_shape_values);
        node_shapes_instances.extend(shnex_find_first_values);
        node_shapes_instances.extend(shnex_match_all_values);
        // subjects of the parameters of the custom constraint components
        for parameter in components.iter().flat_map(|component| &component.parameters) {
            let subjects = self.get_triples::<_, RDF::IRI, _>(&Any, &parameter.path.clone().into(), &Any)?;
            node_shapes_instances.extend(subjects);
        }

        Ok(node_shapes_instances
            .into_iter()
            .map(|s| RDF::subject_as_node(&s))
            .try_collect()?)
    }

    /// The classes of the shapes graph, only if a shape depends on them.
    fn class_hierarchy(&self) -> Result<ClassHierarchy, ShaclParserError> {
        let is_by_types = |c: &ASTComponent| matches!(c, ASTComponent::Closed { by_types: true, .. });
        let is_needed = self.shapes.values().any(|shape| match shape {
            ASTShape::NodeShape(shape) => !shape.conditions().is_empty() || shape.components().iter().any(is_by_types),
            ASTShape::PropertyShape(shape) => {
                !shape.conditions().is_empty() || shape.components().iter().any(is_by_types)
            },
        });
        if !is_needed {
            return Ok(ClassHierarchy::default());
        }

        let mut superclasses: BTreeMap<Object, BTreeSet<Object>> = BTreeMap::new();
        let mut subclasses: HashMap<Object, Vec<Object>> = HashMap::new();
        for (class, superclass) in self.pairs(&RdfsVocab::rdfs_subclass_of_str())? {
            subclasses.entry(superclass.clone()).or_default().push(class.clone());
            superclasses.entry(class).or_default().insert(superclass);
        }
        // The instances of rdfs:Class and of its subclasses, such as sh:ShapeClass
        let mut metaclasses = HashSet::new();
        let mut pending = vec![
            Object::iri(RdfsVocab::rdfs_class()),
            Object::iri(ShaclVocab::sh_shape_class()),
        ];
        while let Some(class) = pending.pop() {
            if metaclasses.insert(class.clone()) {
                pending.extend(subclasses.get(&class).into_iter().flatten().cloned());
            }
        }
        let types = self.pairs(&RdfVocab::rdf_type())?;
        let classes = types.into_iter().filter(|(_, class)| metaclasses.contains(class));
        Ok(ClassHierarchy::new(
            classes.map(|(node, _)| node).collect(),
            superclasses,
        ))
    }

    /// The subject and the object of each triple of a predicate.
    fn pairs(&self, predicate: &IriS) -> Result<Vec<(Object, Object)>, ShaclParserError> {
        let predicate: RDF::IRI = predicate.clone().into();
        let to_object = |term: RDF::Term| {
            RDF::term_as_object(&term).map_err(|e| ShaclParserError::TriplesLookupError(e.to_string()))
        };
        self.rdf_parser
            .rdf()
            .triples_matching(&Any, &predicate, &Any)
            .map_err(|e| ShaclParserError::TriplesLookupError(e.to_string()))?
            .map(|triple| {
                let (subject, _, object) = triple.into_components();
                Ok((to_object(subject.into())?, to_object(object)?))
            })
            .collect()
    }

    fn get_triples<S, P, O>(&self, s: &S, p: &P, o: &O) -> Result<HashSet<RDF::Subject>, ShaclParserError>
    where
        S: Matcher<RDF::Subject>,
        P: Matcher<RDF::IRI>,
        O: Matcher<RDF::Term>,
    {
        Ok(self
            .rdf_parser
            .rdf()
            .triples_matching(s, p, o)
            .map_err(|e| ShaclParserError::TriplesLookupError(e.to_string()))?
            .map(Triple::into_subject)
            .collect())
    }

    fn get_triples_list(
        &mut self,
        pred: &RDF::IRI,
        context: &str,
        budget: &Arc<ParseBudget>,
        err_fn: impl Fn(RDF::Term, &str) -> ShaclParserError,
    ) -> Result<HashSet<RDF::Subject>, ShaclParserError> {
        let mut rs = HashSet::new();

        for subject in self.objects_with_predicate(pred)? {
            self.rdf_parser.set_focus(&subject.into());
            let vs = list_with_budget(budget.clone()).parse_focused(self.rdf_parser.rdf_mut())?;
            for v in vs {
                if let Ok(subj) = term_to_subject::<RDF>(&v, context) {
                    rs.insert(subj);
                } else {
                    return Err(err_fn(v, context));
                }
            }
        }

        Ok(rs)
    }

    fn objects_with_predicate(&self, pred: &RDF::IRI) -> Result<HashSet<RDF::Subject>, ShaclParserError> {
        let msg = format!("objects with predicate {pred}");
        let subjects = self
            .rdf_parser
            .rdf()
            .triples_with_predicate(pred)
            .map_err(|e| ShaclParserError::TriplesLookupError(e.to_string()))?
            .map(Triple::into_object)
            .flat_map(|t| term_to_subject::<RDF>(&t, msg.as_str()))
            .collect();
        Ok(subjects)
    }
}

fn term_to_subject<RDF: FocusRDF>(term: &RDF::Term, context: &str) -> Result<RDF::Subject, ShaclParserError> {
    RDF::term_as_subject(term).map_err(|_| ShaclParserError::ExpectedSubject {
        term: term.to_string(),
        context: context.to_owned(),
    })
}

fn shape<RDF: FocusRDF + 'static>(
    budget: Arc<ParseBudget>,
    components: Declared,
) -> impl RDFNodeParse<RDF, Output = ASTShape> {
    node_shape(budget.clone(), components.clone())
        .then(move |ns| SuccessParser::new(ASTShape::NodeShape(Box::new(ns))))
        .or(property_shape(budget, components).then(|ps| SuccessParser::new(ASTShape::PropertyShape(Box::new(ps)))))
}
