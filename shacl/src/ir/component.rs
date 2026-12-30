use crate::ast::{ASTComponent, ASTSchema};
#[cfg(feature = "sparql")]
use crate::constraint_components::SelectedValidator;
use crate::constraint_components::{CustomConstraint, register_constraint};
use crate::ir::components::with_prefixes;
use crate::ir::components::{
    And, BasicSparql, Class, Closed, Datatype, Deactivated, Disjoint, Equals, Expression, HasValue, In, LanguageIn,
    LessThan, LessThanOrEquals, MaxCount, MaxExclusive, MaxInclusive, MaxLength, MaxListLength, MemberShape, MinCount,
    MinExclusive, MinInclusive, MinLength, MinListLength, Node, NodeByExpression, Nodekind, Not, Or, Pattern,
    QualifiedValueShape, RootClass, SingleLine, SomeValue, SubsetOf, UniqueLang, UniqueMembers, UniqueValuesFor, Xone,
};
use crate::ir::dg::{DependencyGraph, PosNeg};
use crate::ir::error::IRError;
use crate::ir::node_expr::IRNodeExpr;
use crate::ir::schema::IRSchema;
use crate::ir::shape::IRShape;
use crate::ir::shape_label_idx::ShapeLabelIdx;
use crate::ir::{convert_iri_ref, convert_value};
use crate::types::NodeKind;
use itertools::Itertools;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::term::literal::ConcreteLiteral;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{BuildRDF, SHACLPath};
use std::collections::{HashMap, HashSet};
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone)]
pub enum IRComponent {
    Class(Class),
    Datatype(Datatype),
    NodeKind(Nodekind),
    MinCount(MinCount),
    MaxCount(MaxCount),
    MinExclusive(MinExclusive),
    MaxExclusive(MaxExclusive),
    MinInclusive(MinInclusive),
    MaxInclusive(MaxInclusive),
    MinLength(MinLength),
    MaxLength(MaxLength),
    Pattern(Pattern),
    UniqueLang(UniqueLang),
    SingleLine(SingleLine),
    MinListLength(MinListLength),
    MaxListLength(MaxListLength),
    UniqueMembers(UniqueMembers),
    MemberShape(MemberShape),
    SomeValue(SomeValue),
    RootClass(RootClass),
    UniqueValuesFor(UniqueValuesFor),
    LanguageIn(LanguageIn),
    Equals(Equals),
    Disjoint(Disjoint),
    LessThan(LessThan),
    LessThanOrEquals(LessThanOrEquals),
    SubsetOf(SubsetOf),
    Or(Or),
    And(And),
    Not(Not),
    Xone(Xone),
    Node(Node),
    HasValue(HasValue),
    In(In),
    QualifiedValueShape(QualifiedValueShape),
    Closed(Closed),
    Deactivated(Deactivated),
    Expression(Expression),
    NodeByExpression(NodeByExpression),
    BasicSparql(BasicSparql),
    /// The use of a constraint component that the shapes graph declares.
    Custom(CustomConstraint),
}

impl IRComponent {
    /// Compiles an AST SHACL component to an IR SHACL Component
    /// It returns None for components that are not represented in the IR,
    /// such as sh:closed and sh:deactivated.
    /// It returns a vector of (PosNeg, ShapeLabelIdx) pairs for components that are represented in the IR.
    /// The vector is list of dependant shapes for cases with recursion
    // TODO - Update comment to match current behaviour
    pub fn compile(component: &ASTComponent, ast: &ASTSchema, ir: &mut IRSchema) -> Result<Self, IRError> {
        let result = match component.clone() {
            ASTComponent::Class(classes) => IRComponent::Class(Class::new(classes)),
            ASTComponent::Datatype(iris) => {
                let datatypes = iris.into_iter().map(convert_iri_ref).collect::<Result<_, _>>()?;
                IRComponent::Datatype(Datatype::new(datatypes))
            },
            ASTComponent::NodeKind(kinds) => IRComponent::NodeKind(Nodekind::new(kinds)),
            ASTComponent::MinCount(n) => IRComponent::MinCount(MinCount::new(n)),
            ASTComponent::MaxCount(n) => IRComponent::MaxCount(MaxCount::new(n)),
            ASTComponent::MinExclusive(lit) => IRComponent::MinExclusive(MinExclusive::new(lit)),
            ASTComponent::MaxExclusive(lit) => IRComponent::MaxExclusive(MaxExclusive::new(lit)),
            ASTComponent::MinInclusive(lit) => IRComponent::MinInclusive(MinInclusive::new(lit)),
            ASTComponent::MaxInclusive(lit) => IRComponent::MaxInclusive(MaxInclusive::new(lit)),
            ASTComponent::MinLength(l) => IRComponent::MinLength(MinLength::new(l)),
            ASTComponent::MaxLength(l) => IRComponent::MaxLength(MaxLength::new(l)),
            ASTComponent::Pattern { pattern, flags } => {
                let pattern = Pattern::new(pattern, flags)?;
                IRComponent::Pattern(pattern)
            },
            ASTComponent::SingleLine(value) => IRComponent::SingleLine(SingleLine::new(value)),
            ASTComponent::MinListLength(value) => IRComponent::MinListLength(MinListLength::new(value)),
            ASTComponent::MaxListLength(value) => IRComponent::MaxListLength(MaxListLength::new(value)),
            ASTComponent::UniqueMembers(value) => IRComponent::UniqueMembers(UniqueMembers::new(value)),
            ASTComponent::MemberShape(shape) => {
                let shape = ir.register_shape(&shape, None, ast)?;
                IRComponent::MemberShape(MemberShape::new(shape))
            },
            ASTComponent::SomeValue(shape) => {
                let shape = ir.register_shape(&shape, None, ast)?;
                IRComponent::SomeValue(SomeValue::new(shape))
            },
            ASTComponent::RootClass(value) => IRComponent::RootClass(RootClass::new(value)),
            ASTComponent::UniqueValuesFor(value) => IRComponent::UniqueValuesFor(UniqueValuesFor::new(value)),
            ASTComponent::UniqueLang(lang) => IRComponent::UniqueLang(UniqueLang::new(lang)),
            ASTComponent::LanguageIn(langs) => IRComponent::LanguageIn(LanguageIn::new(langs)),
            ASTComponent::Equals(path) => IRComponent::Equals(Equals::new(path)),
            ASTComponent::Disjoint(path) => IRComponent::Disjoint(Disjoint::new(path)),
            ASTComponent::LessThan(path) => IRComponent::LessThan(LessThan::new(path)),
            ASTComponent::SubsetOf(path) => IRComponent::SubsetOf(SubsetOf::new(path)),
            ASTComponent::LessThanOrEquals(path) => IRComponent::LessThanOrEquals(LessThanOrEquals::new(path)),
            ASTComponent::Or(objs) => {
                let idxs = ir.register_shapes(objs, ast)?;
                IRComponent::Or(Or::new(idxs))
            },
            ASTComponent::And(objs) => {
                let idxs = ir.register_shapes(objs, ast)?;
                IRComponent::And(And::new(idxs))
            },
            ASTComponent::Not(obj) => {
                let idx = ir.register_shape(&obj, None, ast)?;
                IRComponent::Not(Not::new(idx))
            },
            ASTComponent::Xone(objs) => {
                let idxs = ir.register_shapes(objs, ast)?;
                IRComponent::Xone(Xone::new(idxs))
            },
            ASTComponent::Closed {
                is_closed,
                by_types,
                ignored_properties,
            } => {
                let closed = Closed::new(is_closed, ignored_properties.into_iter().collect_vec());
                IRComponent::Closed(closed.with_by_types(by_types))
            },
            ASTComponent::Node(obj) => {
                let idx = ir.register_shape(&obj, None, ast)?;
                IRComponent::Node(Node::new(idx))
            },
            ASTComponent::HasValue(val) => {
                let term = convert_value(val)?;
                IRComponent::HasValue(HasValue::new(term))
            },
            ASTComponent::In(vals) => {
                let terms = vals.into_iter().map(convert_value).collect::<Result<Vec<_>, _>>()?;
                IRComponent::In(In::new(terms))
            },
            ASTComponent::QualifiedValueShape {
                shape,
                q_min_count,
                q_max_count,
                disjoint,
                siblings,
            } => {
                let idx = ir.register_shape(&shape, None, ast)?;
                let compiled_siblings = ir.register_shapes(siblings, ast)?;

                IRComponent::QualifiedValueShape(QualifiedValueShape::new(
                    idx,
                    q_min_count,
                    q_max_count,
                    disjoint,
                    compiled_siblings,
                ))
            },
            ASTComponent::Deactivated(d) => {
                let d = IRNodeExpr::compile(&d, ast, ir)?;
                IRComponent::Deactivated(Deactivated::new(d))
            },
            ASTComponent::Expression { expr, source } => {
                let expr = IRNodeExpr::compile(&expr, ast, ir)?;
                IRComponent::Expression(Expression::new(expr, source))
            },
            ASTComponent::NodeByExpression(expr) => {
                let expr = IRNodeExpr::compile(&expr, ast, ir)?;
                IRComponent::NodeByExpression(NodeByExpression::new(expr))
            },
            ASTComponent::BasicSparql {
                select,
                deactivated,
                prefixes,
                message,
                severity,
            } => {
                #[cfg(feature = "sparql")]
                check_prebinding(&select, prefixes.as_ref(), &["this"])?;
                ir.set_uses_sparql();
                ir.record_service(&with_prefixes(&select, prefixes.as_ref()));
                IRComponent::BasicSparql(
                    BasicSparql::new(select)
                        .with_deactivated(deactivated)
                        .with_prefixes(prefixes)
                        .with_message(message)
                        .with_severity(severity),
                )
            },
            ASTComponent::Custom(constraint) => {
                #[cfg(feature = "sparql")]
                check_validators(&constraint)?;
                ir.set_uses_sparql();
                let validators = &constraint.component.validators;
                for validator in [&validators.node, &validators.property, &validators.any]
                    .into_iter()
                    .flatten()
                {
                    ir.record_service(&with_prefixes(&validator.query, validator.prefixes.as_ref()));
                }
                IRComponent::Custom(constraint)
            },
        };

        Ok(result)
    }
}

impl IRComponent {
    pub fn register<RDF: BuildRDF>(
        &self,
        id: &Object,
        graph: &mut RDF,
        shape_map: &HashMap<ShapeLabelIdx, IRShape>,
    ) -> Result<(), IRError> {
        match self {
            IRComponent::Class(c) => {
                let classes = c.classes().iter().map(RDF::object_as_term).collect();
                register_list_or_term(classes, ShaclVocab::sh_class(), id, graph)
            },
            IRComponent::Datatype(d) => {
                let datatypes = d.datatypes().iter().map(|iri| iri.clone().into()).collect();
                register_list_or_term(datatypes, ShaclVocab::sh_datatype(), id, graph)
            },
            IRComponent::NodeKind(nk) => {
                let kinds = nk.node_kinds().iter().map(|kind| match kind {
                    NodeKind::Iri => ShaclVocab::sh_iri_ref(),
                    NodeKind::Lit => ShaclVocab::sh_literal_ref(),
                    NodeKind::BNode => ShaclVocab::sh_blank_node_ref(),
                    NodeKind::BNodeOrIri => ShaclVocab::sh_blank_node_or_iri_ref(),
                    NodeKind::BNodeOrLit => ShaclVocab::sh_blank_node_or_literal_ref(),
                    NodeKind::IriOrLit => ShaclVocab::sh_iri_or_literal_ref(),
                    NodeKind::TripleTerm => ShaclVocab::sh_triple_term_ref(),
                });
                let kinds = kinds.map(|iri| iri.clone().into()).collect();
                register_list_or_term(kinds, ShaclVocab::sh_node_kind(), id, graph)
            },
            IRComponent::MinCount(mc) => {
                register_integer(mc.min_count() as isize, ShaclVocab::sh_min_count(), id, graph)
            },
            IRComponent::MaxCount(mc) => {
                register_integer(mc.max_count() as isize, ShaclVocab::sh_max_count(), id, graph)
            },
            IRComponent::MinExclusive(me) => {
                register_literal(me.min_exclusive(), ShaclVocab::sh_min_exclusive(), id, graph)
            },
            IRComponent::MaxExclusive(me) => {
                register_literal(me.max_exclusive(), ShaclVocab::sh_max_exclusive(), id, graph)
            },
            IRComponent::MinInclusive(mi) => {
                register_literal(mi.min_inclusive(), ShaclVocab::sh_min_inclusive(), id, graph)
            },
            IRComponent::MaxInclusive(mi) => {
                register_literal(mi.max_inclusive(), ShaclVocab::sh_max_inclusive(), id, graph)
            },
            IRComponent::MinLength(ml) => register_integer(ml.min_length(), ShaclVocab::sh_min_length(), id, graph),
            IRComponent::MaxLength(ml) => register_integer(ml.max_length(), ShaclVocab::sh_max_length(), id, graph),
            IRComponent::Pattern(p) => {
                if let Some(flags) = p.flags() {
                    register_literal(&ConcreteLiteral::str(flags), ShaclVocab::sh_flags(), id, graph)?;
                }
                register_literal(&ConcreteLiteral::str(p.pattern()), ShaclVocab::sh_pattern(), id, graph)
            },
            IRComponent::SingleLine(c) => register_boolean(c.single_line(), ShaclVocab::sh_single_line(), id, graph),
            IRComponent::MinListLength(c) => {
                register_integer(c.min_list_length(), ShaclVocab::sh_min_list_length(), id, graph)
            },
            IRComponent::MaxListLength(c) => {
                register_integer(c.max_list_length(), ShaclVocab::sh_max_list_length(), id, graph)
            },
            IRComponent::UniqueMembers(c) => {
                register_boolean(c.unique_members(), ShaclVocab::sh_unique_members(), id, graph)
            },
            IRComponent::MemberShape(c) => register_term(
                &shape_map.get(&c.shape()).unwrap().id().clone().into(),
                ShaclVocab::sh_member_shape(),
                id,
                graph,
            ),
            IRComponent::SomeValue(c) => register_term(
                &shape_map.get(&c.shape()).unwrap().id().clone().into(),
                ShaclVocab::sh_some_value(),
                id,
                graph,
            ),
            IRComponent::RootClass(c) => {
                let classes = c.classes().iter().map(|iri| iri.clone().into()).collect();
                register_list_or_term(classes, ShaclVocab::sh_root_class(), id, graph)
            },
            IRComponent::UniqueValuesFor(c) => {
                let properties = c.properties().iter().map(|iri| iri.clone().into()).collect();
                register_list_or_term(properties, ShaclVocab::sh_unique_values_for(), id, graph)
            },
            IRComponent::UniqueLang(ul) => register_boolean(ul.unique_lang(), ShaclVocab::sh_unique_lang(), id, graph),
            IRComponent::LanguageIn(li) => {
                let langs = li.langs().iter().map(|lang| {
                    let lang: RDF::Literal = ConcreteLiteral::str(&lang.to_string()).into();
                    lang.into()
                });
                let list = graph
                    .add_rdf_list(langs.collect())
                    .map_err(|e| IRError::from_rdf_err::<RDF>("add sh:languageIn list", e))?;
                register_term(&list, ShaclVocab::sh_language_in(), id, graph)
            },
            IRComponent::Equals(eq) => register_path(eq.path(), ShaclVocab::sh_equals(), id, graph),
            IRComponent::Disjoint(d) => register_path(d.path(), ShaclVocab::sh_disjoint(), id, graph),
            IRComponent::LessThan(lt) => register_path(lt.path(), ShaclVocab::sh_less_than(), id, graph),
            IRComponent::SubsetOf(s) => register_path(s.path(), ShaclVocab::sh_subset_of(), id, graph),
            IRComponent::LessThanOrEquals(lte) => {
                register_path(lte.path(), ShaclVocab::sh_less_than_or_equals(), id, graph)
            },
            IRComponent::Or(or) => register_shape_list(or.shapes(), ShaclVocab::sh_or(), id, graph, shape_map),
            IRComponent::And(and) => register_shape_list(and.shapes(), ShaclVocab::sh_and(), id, graph, shape_map),
            IRComponent::Not(not) => register_term(
                // TODO - Throw error instead of unwrap
                &shape_map.get(not.shape()).unwrap().id().clone().into(),
                ShaclVocab::sh_not(),
                id,
                graph,
            ),
            IRComponent::Xone(xone) => register_shape_list(xone.shapes(), ShaclVocab::sh_xone(), id, graph, shape_map),
            IRComponent::Node(n) => register_term(
                // TODO - Throw error instead of unwrap
                &shape_map.get(n.shape()).unwrap().id().clone().into(),
                ShaclVocab::sh_node(),
                id,
                graph,
            ),
            IRComponent::HasValue(hv) => match hv.value() {
                Object::Iri(iri) => register_iri(iri, ShaclVocab::sh_has_value(), id, graph),
                Object::Literal(lit) => register_literal(lit, ShaclVocab::sh_has_value(), id, graph),
                _ => unreachable!(),
            },
            IRComponent::In(i) => {
                let values = i.values().iter().map(RDF::object_as_term).collect();
                let list = graph
                    .add_rdf_list(values)
                    .map_err(|e| IRError::from_rdf_err::<RDF>("add sh:in list", e))?;
                register_term(&list, ShaclVocab::sh_in(), id, graph)
            },
            IRComponent::QualifiedValueShape(qvs) => {
                if let Some(value) = qvs.qualified_min_count() {
                    register_integer(value, ShaclVocab::sh_qualified_min_count(), id, graph)?;
                }

                if let Some(value) = qvs.qualified_max_count() {
                    register_integer(value, ShaclVocab::sh_qualified_max_count(), id, graph)?;
                }

                if let Some(value) = qvs.qualified_value_shapes_disjoint() {
                    register_boolean(value, ShaclVocab::sh_qualified_value_shapes_disjoint(), id, graph)?;
                }

                let idx = qvs.shape();
                let shape = shape_map.get(idx).ok_or(IRError::ShapeNotFound(*idx))?;

                register_term(
                    &shape.id().clone().into(),
                    ShaclVocab::sh_qualified_value_shape(),
                    id,
                    graph,
                )
            },
            IRComponent::Closed(closed) => {
                if closed.by_types() {
                    register_iri(&ShaclVocab::sh_by_types(), ShaclVocab::sh_closed(), id, graph)?;
                } else {
                    register_boolean(closed.is_closed(), ShaclVocab::sh_closed(), id, graph)?;
                }

                if closed.ignored_properties().is_empty() {
                    return Ok(());
                }
                // The parser reads them as a set, so sort them for a stable output
                let properties = closed.ignored_properties().iter().sorted();
                let list = graph
                    .add_rdf_list(properties.map(|iri| Object::iri(iri.clone()).into()).collect())
                    .map_err(|e| IRError::from_rdf_err::<RDF>("add sh:ignoredProperties list", e))?;
                register_term(&list, ShaclVocab::sh_ignored_properties(), id, graph)
            },
            IRComponent::Deactivated(deactivated) => {
                let value = deactivated.is_deactivated().register(graph, shape_map)?;
                register_term(&value, ShaclVocab::sh_deactivated(), id, graph)
            },
            IRComponent::Expression(expression) => {
                let value = expression.expr().register(graph, shape_map)?;
                register_term(&value, ShaclVocab::sh_expression(), id, graph)
            },
            IRComponent::NodeByExpression(nbe) => {
                let value = nbe.expr().register(graph, shape_map)?;
                register_term(&value, ShaclVocab::sh_node_by_expression(), id, graph)
            },
            IRComponent::BasicSparql(sparql) => {
                // Create a blank node to hold the constraint properties
                let bn = graph
                    .add_bnode()
                    .map_err(|e| IRError::from_rdf_err::<RDF>("add_bnode for sh:sparql", e))?;
                let bn_subj: RDF::Subject = bn.into();
                let bn_term: RDF::Term = bn_subj.clone().into();
                let bn_obj = RDF::term_as_object(&bn_term)?;

                // Register bnode stuff
                register_literal(
                    &ConcreteLiteral::str(sparql.select()),
                    ShaclVocab::sh_select(),
                    &bn_obj,
                    graph,
                )?;

                if let Some(message) = sparql.message() {
                    message
                        .iter_literals()
                        .try_for_each(|lit| register_literal(&lit, ShaclVocab::sh_message(), &bn_obj, graph))?;
                }

                if let Some(severity) = sparql.severity() {
                    let severity: IriS = severity.into();
                    register_iri(&severity, ShaclVocab::sh_severity(), &bn_obj, graph)?;
                }

                if let Some(deactivated) = sparql.deactivated() {
                    register_boolean(deactivated, ShaclVocab::sh_deactivated(), &bn_obj, graph)?;
                }

                if let Some(prefixes) = sparql.prefixes() {
                    prefixes
                        .iter()
                        .try_for_each(|(_, iri)| register_iri(iri, ShaclVocab::sh_prefixes(), &bn_obj, graph))?;
                }

                // Register sh:sparql bnode
                register_term(&bn_term, ShaclVocab::sh_sparql(), id, graph)
            },
            IRComponent::Custom(constraint) => register_constraint(constraint, id, graph),
        }
    }
}

impl IRComponent {
    pub fn add_edges(
        &self,
        idx: ShapeLabelIdx,
        dg: &mut DependencyGraph,
        posneg: PosNeg,
        ir: &IRSchema,
        cache: &mut HashSet<ShapeLabelIdx>,
    ) {
        match self {
            IRComponent::Or(or) => {
                for shape_idx in or.shapes() {
                    if let Some(shape) = ir.get_shape_from_idx(shape_idx) {
                        dg.add_edge(idx, *shape_idx, posneg);
                        if cache.contains(shape_idx) {
                            continue;
                        }
                        cache.insert(*shape_idx);
                        shape.add_edges(*shape_idx, dg, posneg, ir, cache);
                    }
                }
            },
            IRComponent::And(and) => {
                for shape_idx in and.shapes() {
                    if let Some(shape) = ir.get_shape_from_idx(shape_idx) {
                        dg.add_edge(idx, *shape_idx, posneg);
                        if cache.contains(shape_idx) {
                            continue;
                        }
                        cache.insert(*shape_idx);
                        shape.add_edges(*shape_idx, dg, posneg, ir, cache);
                    }
                }
            },
            IRComponent::Not(not) => {
                let shape_idx = not.shape();
                if let Some(shape) = ir.get_shape_from_idx(shape_idx) {
                    // A shape that conforms makes sh:not fail, so it is a negation in any context
                    dg.add_edge(idx, *shape_idx, PosNeg::Neg);
                    if !cache.contains(shape_idx) {
                        cache.insert(*shape_idx);
                        shape.add_edges(*shape_idx, dg, posneg, ir, cache);
                    }
                }
            },
            IRComponent::Xone(xone) => {
                for shape_idx in xone.shapes() {
                    if let Some(shape) = ir.get_shape_from_idx(shape_idx) {
                        // A shape that conforms can make sh:xone fail, so it is a negation in any context
                        dg.add_edge(idx, *shape_idx, PosNeg::Neg);
                        if cache.contains(shape_idx) {
                            continue;
                        }
                        cache.insert(*shape_idx);
                        shape.add_edges(*shape_idx, dg, posneg, ir, cache);
                    }
                }
            },
            IRComponent::Node(node) => add_shape_edges(idx, *node.shape(), dg, posneg, ir, cache),
            IRComponent::MemberShape(c) => add_shape_edges(idx, c.shape(), dg, posneg, ir, cache),
            IRComponent::SomeValue(c) => add_shape_edges(idx, c.shape(), dg, posneg, ir, cache),
            IRComponent::QualifiedValueShape(qvs) => {
                // With sh:qualifiedMaxCount, a value node that conforms can make it fail, as in sh:xone
                let shape_posneg = if qvs.qualified_max_count().is_some() {
                    PosNeg::Neg
                } else {
                    posneg
                };
                dg.add_edge(idx, *qvs.shape(), shape_posneg);
                // A value node is counted only if it does not conform to a sibling shape, as in sh:not
                for sibling in qvs.siblings() {
                    dg.add_edge(idx, *sibling, PosNeg::Neg);
                }
            },
            IRComponent::Deactivated(d) => d.is_deactivated().add_edges(idx, dg, posneg, ir, cache),
            IRComponent::Expression(e) => e.expr().add_edges(idx, dg, posneg, ir, cache),
            IRComponent::NodeByExpression(nbe) => nbe.expr().add_edges(idx, dg, posneg, ir, cache),
            IRComponent::Class(_)
            | IRComponent::Datatype(_)
            | IRComponent::NodeKind(_)
            | IRComponent::MinCount(_)
            | IRComponent::MaxCount(_)
            | IRComponent::MinExclusive(_)
            | IRComponent::MaxExclusive(_)
            | IRComponent::MinInclusive(_)
            | IRComponent::MaxInclusive(_)
            | IRComponent::MinLength(_)
            | IRComponent::MaxLength(_)
            | IRComponent::Pattern(_)
            | IRComponent::UniqueLang(_)
            | IRComponent::SingleLine(_)
            | IRComponent::MinListLength(_)
            | IRComponent::MaxListLength(_)
            | IRComponent::UniqueMembers(_)
            | IRComponent::RootClass(_)
            | IRComponent::UniqueValuesFor(_)
            | IRComponent::LanguageIn(_)
            | IRComponent::Equals(_)
            | IRComponent::Disjoint(_)
            | IRComponent::LessThan(_)
            | IRComponent::LessThanOrEquals(_)
            | IRComponent::SubsetOf(_)
            | IRComponent::HasValue(_)
            | IRComponent::In(_)
            | IRComponent::Closed(_)
            | IRComponent::BasicSparql(_)
            | IRComponent::Custom(_) => {},
        }
    }
}

/// Adds the edge to a shape that must conform, and the edges of that shape.
fn add_shape_edges(
    idx: ShapeLabelIdx,
    shape_idx: ShapeLabelIdx,
    dg: &mut DependencyGraph,
    posneg: PosNeg,
    ir: &IRSchema,
    cache: &mut HashSet<ShapeLabelIdx>,
) {
    if let Some(shape) = ir.get_shape_from_idx(&shape_idx) {
        dg.add_edge(idx, shape_idx, posneg);
        if cache.insert(shape_idx) {
            shape.add_edges(shape_idx, dg, posneg, ir, cache);
        }
    }
}

fn register_integer<RDF: BuildRDF>(
    value: isize,
    predicate: IriS,
    node: &Object,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let value = value as i128;
    let literal: RDF::Literal = value.into();
    register_term(&literal.into(), predicate, node, graph)
}

fn register_boolean<RDF: BuildRDF>(
    value: bool,
    predicate: IriS,
    node: &Object,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let literal: RDF::Literal = value.into();
    register_term(&literal.into(), predicate, node, graph)
}

fn register_literal<RDF: BuildRDF>(
    value: &ConcreteLiteral,
    predicate: IriS,
    node: &Object,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let literal: RDF::Literal = value.clone().into();
    register_term(&literal.into(), predicate, node, graph)
}

fn register_iri<RDF: BuildRDF>(value: &IriS, predicate: IriS, node: &Object, graph: &mut RDF) -> Result<(), IRError> {
    register_term(&value.clone().into(), predicate, node, graph)
}

fn register_path<RDF: BuildRDF>(
    path: &SHACLPath,
    predicate: IriS,
    node: &Object,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let path = graph
        .add_shacl_path(path)
        .map_err(|e| IRError::from_rdf_err::<RDF>("add a path", e))?;
    register_term(&path, predicate, node, graph)
}

/// Writes the only term, or a list if there are more.
fn register_list_or_term<RDF: BuildRDF>(
    mut terms: Vec<RDF::Term>,
    predicate: IriS,
    node: &Object,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let value = if terms.len() == 1 {
        terms.remove(0)
    } else {
        graph
            .add_rdf_list(terms)
            .map_err(|e| IRError::from_rdf_err::<RDF>("add a list", e))?
    };
    register_term(&value, predicate, node, graph)
}

fn register_shape_list<RDF: BuildRDF>(
    shapes: &[ShapeLabelIdx],
    predicate: IriS,
    node: &Object,
    graph: &mut RDF,
    shape_map: &HashMap<ShapeLabelIdx, IRShape>,
) -> Result<(), IRError> {
    let ids = shapes.iter().map(|idx| {
        let shape = shape_map.get(idx).ok_or(IRError::ShapeNotFound(*idx))?;
        Ok(shape.id().clone().into())
    });
    let list = graph
        .add_rdf_list(ids.collect::<Result<Vec<RDF::Term>, IRError>>()?)
        .map_err(|e| IRError::from_rdf_err::<RDF>("add a list of shapes", e))?;
    register_term(&list, predicate, node, graph)
}

fn register_term<RDF: BuildRDF>(
    value: &RDF::Term,
    predicate: IriS,
    node: &Object,
    graph: &mut RDF,
) -> Result<(), IRError> {
    let node: RDF::Subject = node.clone().try_into().unwrap_or_else(|_| unreachable!());
    graph
        .add_triple(node, predicate, value.clone())
        .map_err(|e| IRError::from_rdf_err::<RDF>("add triple", e))
}

impl From<&IRComponent> for IriS {
    fn from(value: &IRComponent) -> Self {
        match value {
            IRComponent::Class(_) => ShaclVocab::sh_class_constraint_component(),
            IRComponent::Datatype(_) => ShaclVocab::sh_datatype_constraint_component(),
            IRComponent::NodeKind(_) => ShaclVocab::sh_node_kind_constraint_component(),
            IRComponent::MinCount(_) => ShaclVocab::sh_min_count_constraint_component(),
            IRComponent::MaxCount(_) => ShaclVocab::sh_max_count_constraint_component(),
            IRComponent::MinExclusive(_) => ShaclVocab::sh_min_exclusive_constraint_component(),
            IRComponent::MaxExclusive(_) => ShaclVocab::sh_max_exclusive_constraint_component(),
            IRComponent::MinInclusive(_) => ShaclVocab::sh_min_inclusive_constraint_component(),
            IRComponent::MaxInclusive(_) => ShaclVocab::sh_max_inclusive_constraint_component(),
            IRComponent::MinLength(_) => ShaclVocab::sh_min_length_constraint_component(),
            IRComponent::MaxLength(_) => ShaclVocab::sh_max_length_constraint_component(),
            IRComponent::Pattern(_) => ShaclVocab::sh_pattern_constraint_component(),
            IRComponent::SingleLine(_) => ShaclVocab::sh_single_line_constraint_component(),
            IRComponent::MinListLength(_) => ShaclVocab::sh_min_list_length_constraint_component(),
            IRComponent::MaxListLength(_) => ShaclVocab::sh_max_list_length_constraint_component(),
            IRComponent::UniqueMembers(_) => ShaclVocab::sh_unique_members_constraint_component(),
            IRComponent::MemberShape(_) => ShaclVocab::sh_member_shape_constraint_component(),
            IRComponent::SomeValue(_) => ShaclVocab::sh_some_value_constraint_component(),
            IRComponent::RootClass(_) => ShaclVocab::sh_root_class_constraint_component(),
            IRComponent::UniqueValuesFor(_) => ShaclVocab::sh_unique_values_for_constraint_component(),
            IRComponent::UniqueLang(_) => ShaclVocab::sh_unique_lang_constraint_component(),
            IRComponent::LanguageIn(_) => ShaclVocab::sh_language_in_constraint_component(),
            IRComponent::Equals(_) => ShaclVocab::sh_equals_constraint_component(),
            IRComponent::Disjoint(_) => ShaclVocab::sh_disjoint_constraint_component(),
            IRComponent::LessThan(_) => ShaclVocab::sh_less_than_constraint_component(),
            IRComponent::LessThanOrEquals(_) => ShaclVocab::sh_less_than_or_equals_constraint_component(),
            IRComponent::SubsetOf(_) => ShaclVocab::sh_subset_of_constraint_component(),
            IRComponent::Or(_) => ShaclVocab::sh_or_constraint_component(),
            IRComponent::And(_) => ShaclVocab::sh_and_constraint_component(),
            IRComponent::Not(_) => ShaclVocab::sh_not_constraint_component(),
            IRComponent::Xone(_) => ShaclVocab::sh_xone_constraint_component(),
            IRComponent::Node(_) => ShaclVocab::sh_node_constraint_component(),
            IRComponent::HasValue(_) => ShaclVocab::sh_has_value_constraint_component(),
            IRComponent::In(_) => ShaclVocab::sh_in_constraint_component(),
            IRComponent::QualifiedValueShape(_) => ShaclVocab::sh_qualified_value_shape_constraint_component(),
            IRComponent::Closed(_) => ShaclVocab::sh_closed_constraint_component(),
            IRComponent::Deactivated(_) => ShaclVocab::sh_deactivated_constraint_component(),
            IRComponent::Expression(_) => ShaclVocab::sh_expression_constraint_component(),
            IRComponent::NodeByExpression(_) => ShaclVocab::sh_node_by_expression_constraint_component(),
            IRComponent::BasicSparql(_) => ShaclVocab::sh_sparql_constraint_component(),
            IRComponent::Custom(constraint) => constraint.component.iri.clone(),
        }
    }
}

impl Display for IRComponent {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            IRComponent::Class(cls) => write!(f, " {cls}"),
            IRComponent::Datatype(dt) => write!(f, " {dt}"),
            IRComponent::NodeKind(nk) => write!(f, " {nk}"),
            IRComponent::MinCount(n) => write!(f, " {n}"),
            IRComponent::MaxCount(mn) => write!(f, " {mn}"),
            IRComponent::MinExclusive(n) => write!(f, " {n}"),
            IRComponent::MaxExclusive(n) => write!(f, " {n}"),
            IRComponent::MinInclusive(n) => write!(f, " {n}"),
            IRComponent::MaxInclusive(n) => write!(f, " {n}"),
            IRComponent::MinLength(n) => write!(f, " {n}"),
            IRComponent::MaxLength(n) => write!(f, " {n}"),
            IRComponent::Pattern(pt) => write!(f, " {pt}"),
            IRComponent::SingleLine(c) => write!(f, " {c}"),
            IRComponent::MinListLength(c) => write!(f, " {c}"),
            IRComponent::MaxListLength(c) => write!(f, " {c}"),
            IRComponent::UniqueMembers(c) => write!(f, " {c}"),
            IRComponent::MemberShape(c) => write!(f, " {c}"),
            IRComponent::SomeValue(c) => write!(f, " {c}"),
            IRComponent::RootClass(c) => write!(f, " {c}"),
            IRComponent::UniqueValuesFor(c) => write!(f, " {c}"),
            IRComponent::UniqueLang(ul) => write!(f, " {ul}"),
            IRComponent::LanguageIn(l) => write!(f, " {l}"),
            IRComponent::Equals(e) => write!(f, " {e}"),
            IRComponent::Disjoint(p) => write!(f, " {p}"),
            IRComponent::LessThan(p) => write!(f, " {p}"),
            IRComponent::LessThanOrEquals(p) => write!(f, " {p}"),
            IRComponent::SubsetOf(p) => write!(f, " {p}"),
            IRComponent::Or(or) => write!(f, " {or}"),
            IRComponent::And(and) => write!(f, " {and}"),
            IRComponent::Not(not) => write!(f, " {not}"),
            IRComponent::Xone(xone) => write!(f, " {xone}"),
            IRComponent::Node(n) => write!(f, " {n}"),
            IRComponent::HasValue(v) => write!(f, " HasValue({v})"),
            IRComponent::In(vs) => write!(f, " {vs}"),
            IRComponent::QualifiedValueShape(qvs) => write!(f, " {qvs}"),
            IRComponent::Closed(closed) => write!(f, "{closed}"),
            IRComponent::Deactivated(deactivated) => write!(f, "{deactivated}"),
            IRComponent::Expression(expression) => write!(f, " {expression}"),
            IRComponent::NodeByExpression(nbe) => write!(f, " {nbe}"),
            IRComponent::BasicSparql(sparql) => write!(f, " {sparql}"),
            IRComponent::Custom(constraint) => write!(f, " {constraint}"),
        }
    }
}

/// Fails if a query of a SPARQL-based constraint breaks a restriction of pre-binding.
#[cfg(feature = "sparql")]
fn check_prebinding(query: &str, prefixes: Option<&prefixmap::PrefixMap>, prebound: &[&str]) -> Result<(), IRError> {
    match super::prebinding::prebinding_violation(&with_prefixes(query, prefixes), prebound) {
        Some(violation) => Err(IRError::SparqlPrebinding {
            query: query.to_owned(),
            violation: violation.to_string(),
        }),
        None => Ok(()),
    }
}

/// Checks the pre-binding in the queries of a custom component.
#[cfg(feature = "sparql")]
fn check_validators(constraint: &CustomConstraint) -> Result<(), IRError> {
    let component = &constraint.component;
    let parameters = component.parameters.iter().map(|p| p.name.as_str());
    let in_select: Vec<_> = std::iter::once("this").chain(parameters).collect();
    let mut in_ask = in_select.clone();
    in_ask.push("value");
    for selected in [component.validator(false), component.validator(true)]
        .into_iter()
        .flatten()
    {
        let (validator, prebound) = match selected {
            SelectedValidator::Select(validator) => (validator, &in_select),
            SelectedValidator::Ask(validator) => (validator, &in_ask),
        };
        check_prebinding(&validator.query, validator.prefixes.as_ref(), prebound)?;
    }
    Ok(())
}
