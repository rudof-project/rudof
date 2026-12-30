mod core;
mod sparql;
#[cfg(feature = "sparql")]
pub(crate) use sparql::prebound::select_prebound;
#[cfg(feature = "sparql")]
mod test;

use crate::error::ValidationError;
use crate::ir::components::{
    And, Datatype, Deactivated, Expression, HasValue, In, LanguageIn, MaxCount, MaxListLength, MemberShape, MinCount,
    MinListLength, Node, NodeByExpression, Not, Or, QualifiedValueShape, RootClass, SingleLine, SomeValue, SubsetOf,
    UniqueLang, UniqueMembers, UniqueValuesFor, Xone,
};
use crate::ir::{IRComponent, IRSchema, IRShape};
use crate::types::MessageMap;
use crate::validator::engine::Engine;
use crate::validator::iteration::IterationStrategy;
#[cfg(feature = "sparql")]
use crate::validator::iteration::ValueNodeIteration;
use crate::validator::nodes::ValueNodes;
use crate::validator::report::{Evidence, ValidationOutcome, ValidationResult};
use either::Either;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_core::query::QueryRDF;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::{NeighsRDF, Rdf, SHACLPath};
use std::fmt::Debug;
use std::marker::PhantomData;

// TODO - Move to crate::validator
pub trait Validator<RDF: NeighsRDF + Debug> {
    fn validate(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &RDF,
        engine: &mut dyn Engine<RDF>,
        value_nodes: &ValueNodes<RDF>,
        source_shape: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError>;
}
// TODO - Move to crate::validator
pub trait NativeValidator<RDF: NeighsRDF> {
    fn validate_native(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &RDF,
        engine: &mut dyn Engine<RDF>,
        value_nodes: &ValueNodes<RDF>,
        source_shape: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError>;
}
// TODO - Move to crate::validator
#[cfg(feature = "sparql")]
pub trait BasicSparqlValidator<RDF: QueryRDF + NeighsRDF + Debug> {
    fn validate_sparql(
        &self,
        component: &IRComponent,
        shape: &IRShape,
        store: &RDF,
        engine: &mut dyn Engine<RDF>,
        value_nodes: &ValueNodes<RDF>,
        source_shape: Option<&IRShape>,
        maybe_path: Option<&SHACLPath>,
        shapes_graph: &IRSchema,
    ) -> Result<ValidationOutcome, ValidationError>;
}

macro_rules! impl_validators_via_validate {
    ($ty:ty) => {
        impl<S> crate::validator::constraints::NativeValidator<S> for $ty
        where
            S: rudof_rdf::rdf_core::NeighsRDF + std::fmt::Debug + 'static,
        {
            fn validate_native(
                &self,
                component: &crate::ir::IRComponent,
                shape: &crate::ir::IRShape,
                store: &S,
                engine: &mut dyn crate::validator::engine::Engine<S>,
                value_nodes: &crate::validator::nodes::ValueNodes<S>,
                source_shape: Option<&crate::ir::IRShape>,
                maybe_path: Option<&rudof_rdf::rdf_core::SHACLPath>,
                shapes_graph: &crate::ir::IRSchema,
            ) -> Result<crate::validator::report::ValidationOutcome, crate::validator::error::ValidationError> {
                self.validate(
                    component,
                    shape,
                    store,
                    engine,
                    value_nodes,
                    source_shape,
                    maybe_path,
                    shapes_graph,
                )
            }
        }

        #[cfg(feature = "sparql")]
        impl<S> crate::validator::constraints::BasicSparqlValidator<S> for $ty
        where
            S: rudof_rdf::rdf_core::query::QueryRDF + rudof_rdf::rdf_core::NeighsRDF + std::fmt::Debug + 'static,
        {
            fn validate_sparql(
                &self,
                component: &crate::ir::IRComponent,
                shape: &crate::ir::IRShape,
                store: &S,
                engine: &mut dyn crate::validator::engine::Engine<S>,
                value_nodes: &crate::validator::nodes::ValueNodes<S>,
                source_shape: Option<&crate::ir::IRShape>,
                maybe_path: Option<&rudof_rdf::rdf_core::SHACLPath>,
                shapes_graph: &crate::ir::IRSchema,
            ) -> Result<crate::validator::report::ValidationOutcome, crate::validator::error::ValidationError> {
                self.validate(
                    component,
                    shape,
                    store,
                    engine,
                    value_nodes,
                    source_shape,
                    maybe_path,
                    shapes_graph,
                )
            }
        }
    };
}

// TODO - Maybe this can be replaced with blanket implementation
// TODO - If the remaining constraint are equal for native and sparql
impl_validators_via_validate!(MinCount);
impl_validators_via_validate!(MaxCount);
impl_validators_via_validate!(Or);
impl_validators_via_validate!(And);
impl_validators_via_validate!(Not);
impl_validators_via_validate!(Xone);
impl_validators_via_validate!(Deactivated);
impl_validators_via_validate!(In);
impl_validators_via_validate!(HasValue);
impl_validators_via_validate!(Node);
impl_validators_via_validate!(QualifiedValueShape);
impl_validators_via_validate!(LanguageIn);
impl_validators_via_validate!(UniqueLang);
impl_validators_via_validate!(Datatype);
impl_validators_via_validate!(SubsetOf);
impl_validators_via_validate!(Expression);
impl_validators_via_validate!(NodeByExpression);
impl_validators_via_validate!(SingleLine);
impl_validators_via_validate!(MinListLength);
impl_validators_via_validate!(MaxListLength);
impl_validators_via_validate!(UniqueMembers);
impl_validators_via_validate!(MemberShape);
impl_validators_via_validate!(SomeValue);
impl_validators_via_validate!(RootClass);
impl_validators_via_validate!(UniqueValuesFor);

// TODO - move to crate::shacl_component
pub(crate) struct ShaclComponent<'a, S> {
    component: &'a IRComponent,
    _marker: PhantomData<S>,
}

// TODO - move to crate::shacl_component
impl<'a, S> ShaclComponent<'a, S> {
    pub fn new(component: &'a IRComponent) -> Self {
        Self {
            component,
            _marker: PhantomData,
        }
    }

    pub fn component(&self) -> &'a IRComponent {
        self.component
    }
}

// TODO - Move to crate::deref
pub(crate) trait ValidatorDeref<'a, V: ?Sized + 'a> {
    fn deref(&self) -> &'a V;
}

impl<'a, S: NeighsRDF + Debug + 'static> ValidatorDeref<'a, dyn NativeValidator<S> + 'a> for ShaclComponent<'a, S> {
    fn deref(&self) -> &'a dyn NativeValidator<S> {
        match self.component() {
            IRComponent::Class(inner) => inner,
            IRComponent::Datatype(inner) => inner,
            IRComponent::NodeKind(inner) => inner,
            IRComponent::MinCount(inner) => inner,
            IRComponent::MaxCount(inner) => inner,
            IRComponent::MinExclusive(inner) => inner,
            IRComponent::MaxExclusive(inner) => inner,
            IRComponent::MinInclusive(inner) => inner,
            IRComponent::MaxInclusive(inner) => inner,
            IRComponent::MinLength(inner) => inner,
            IRComponent::MaxLength(inner) => inner,
            IRComponent::Pattern(inner) => inner,
            IRComponent::UniqueLang(inner) => inner,
            IRComponent::SingleLine(inner) => inner,
            IRComponent::MinListLength(inner) => inner,
            IRComponent::MaxListLength(inner) => inner,
            IRComponent::UniqueMembers(inner) => inner,
            IRComponent::MemberShape(inner) => inner,
            IRComponent::SomeValue(inner) => inner,
            IRComponent::RootClass(inner) => inner,
            IRComponent::UniqueValuesFor(inner) => inner,
            IRComponent::LanguageIn(inner) => inner,
            IRComponent::Equals(inner) => inner,
            IRComponent::Disjoint(inner) => inner,
            IRComponent::LessThan(inner) => inner,
            IRComponent::LessThanOrEquals(inner) => inner,
            IRComponent::SubsetOf(inner) => inner,
            IRComponent::Or(inner) => inner,
            IRComponent::And(inner) => inner,
            IRComponent::Not(inner) => inner,
            IRComponent::Xone(inner) => inner,
            IRComponent::Node(inner) => inner,
            IRComponent::HasValue(inner) => inner,
            IRComponent::In(inner) => inner,
            IRComponent::QualifiedValueShape(inner) => inner,
            IRComponent::Closed(inner) => inner,
            IRComponent::Deactivated(inner) => inner,
            IRComponent::Expression(inner) => inner,
            IRComponent::NodeByExpression(inner) => inner,
            IRComponent::BasicSparql(inner) => inner,
            IRComponent::Custom(inner) => inner,
        }
    }
}

#[cfg(feature = "sparql")]
impl<'a, S: QueryRDF + NeighsRDF + Debug + 'static> ValidatorDeref<'a, dyn BasicSparqlValidator<S> + 'a>
    for ShaclComponent<'a, S>
{
    fn deref(&self) -> &'a dyn BasicSparqlValidator<S> {
        match self.component() {
            IRComponent::Class(inner) => inner,
            IRComponent::Datatype(inner) => inner,
            IRComponent::NodeKind(inner) => inner,
            IRComponent::MinCount(inner) => inner,
            IRComponent::MaxCount(inner) => inner,
            IRComponent::MinExclusive(inner) => inner,
            IRComponent::MaxExclusive(inner) => inner,
            IRComponent::MinInclusive(inner) => inner,
            IRComponent::MaxInclusive(inner) => inner,
            IRComponent::MinLength(inner) => inner,
            IRComponent::MaxLength(inner) => inner,
            IRComponent::Pattern(inner) => inner,
            IRComponent::UniqueLang(inner) => inner,
            IRComponent::SingleLine(inner) => inner,
            IRComponent::MinListLength(inner) => inner,
            IRComponent::MaxListLength(inner) => inner,
            IRComponent::UniqueMembers(inner) => inner,
            IRComponent::MemberShape(inner) => inner,
            IRComponent::SomeValue(inner) => inner,
            IRComponent::RootClass(inner) => inner,
            IRComponent::UniqueValuesFor(inner) => inner,
            IRComponent::LanguageIn(inner) => inner,
            IRComponent::Equals(inner) => inner,
            IRComponent::Disjoint(inner) => inner,
            IRComponent::LessThan(inner) => inner,
            IRComponent::LessThanOrEquals(inner) => inner,
            IRComponent::SubsetOf(inner) => inner,
            IRComponent::Or(inner) => inner,
            IRComponent::And(inner) => inner,
            IRComponent::Not(inner) => inner,
            IRComponent::Xone(inner) => inner,
            IRComponent::Node(inner) => inner,
            IRComponent::HasValue(inner) => inner,
            IRComponent::In(inner) => inner,
            IRComponent::QualifiedValueShape(inner) => inner,
            IRComponent::Closed(inner) => inner,
            IRComponent::Deactivated(inner) => inner,
            IRComponent::Expression(inner) => inner,
            IRComponent::NodeByExpression(inner) => inner,
            IRComponent::BasicSparql(inner) => inner,
            IRComponent::Custom(inner) => inner,
        }
    }
}

/// A result of `component` about `focus`, with the message of the shape if it has one.
fn violation(
    component: &IRComponent,
    shape: &IRShape,
    focus: Object,
    maybe_path: Option<&SHACLPath>,
    msg: &str,
) -> ValidationResult {
    let mut message = MessageMap::from(msg);
    if let Some(m) = shape.message() {
        message = message.merge(m.to_owned(), true);
    }
    ValidationResult::new(focus, Object::iri(component.into()), shape.severity().clone())
        .with_source(Some(shape.id().clone()))
        .with_path(maybe_path.cloned())
        .with_message(message)
}

fn apply<S: Rdf, I: IterationStrategy<S>>(
    component: &IRComponent,
    shape: &IRShape,
    value_nodes: &ValueNodes<S>,
    strategy: I,
    evaluator: impl Fn(&I::Item) -> Result<bool, ValidationError>,
    msg: impl Fn(&I::Item) -> String,
    maybe_path: Option<&SHACLPath>,
) -> Result<ValidationOutcome, ValidationError> {
    let outcome = strategy
        .iterate(value_nodes)
        .flat_map(|(focus_node, item)| {
            let focus = S::term_as_object(focus_node).ok()?;
            let component_obj = Object::iri(component.into());
            let shape_id = shape.id();
            let source = Some(shape_id);
            let value = strategy.to_object(item);

            let condition = evaluator(item).ok()?;
            if condition {
                let mut msg = MessageMap::from(msg(item).as_str());
                if let Some(m) = shape.message() {
                    msg = msg.merge(m.to_owned(), true);
                }
                Some(Either::Left(
                    ValidationResult::new(focus, component_obj, shape.severity().clone())
                        .with_source(source.cloned())
                        .with_message(msg)
                        .with_path(maybe_path.cloned())
                        .with_value(value),
                ))
            } else {
                Some(Either::Right(
                    Evidence::new(focus, component_obj)
                        .with_source(source.cloned())
                        .with_path(maybe_path.cloned())
                        .with_value(value),
                ))
            }
        })
        .fold(ValidationOutcome::new(), |mut acc, item| {
            match item {
                Either::Left(violation) => acc.push_violation(violation),
                Either::Right(evidence) => acc.push_evidence(evidence),
            }
            acc
        });
    Ok(outcome)
}

// TODO - Extract common logic with above fn?
fn apply_with_focus<S: Rdf, I: IterationStrategy<S>>(
    component: &IRComponent,
    shape: &IRShape,
    value_nodes: &ValueNodes<S>,
    strategy: I,
    evaluator: impl Fn(&S::Term, &I::Item) -> Result<bool, ValidationError>,
    msg: &str,
    maybe_path: Option<&SHACLPath>,
) -> Result<ValidationOutcome, ValidationError> {
    let outcome = strategy
        .iterate(value_nodes)
        .flat_map(|(focus_node, item)| {
            let focus = S::term_as_object(focus_node).ok()?;
            let component_obj = Object::iri(component.into());
            let shape_id = shape.id();
            let source = Some(shape_id);
            let value = strategy.to_object(item);
            match evaluator(focus_node, item) {
                Ok(true) => Some(Either::Left(
                    ValidationResult::new(focus, component_obj, shape.severity().clone())
                        .with_source(source.cloned())
                        .with_message(MessageMap::from(msg))
                        .with_path(maybe_path.cloned())
                        .with_value(value),
                )),
                Ok(false) => Some(Either::Right(
                    Evidence::new(focus, component_obj)
                        .with_source(source.cloned())
                        .with_path(maybe_path.cloned())
                        .with_value(value),
                )),
                Err(_) => None,
            }
        })
        .fold(ValidationOutcome::new(), |mut acc, item| {
            match item {
                Either::Left(violation) => acc.push_violation(violation),
                Either::Right(evidence) => acc.push_evidence(evidence),
            }
            acc
        });

    Ok(outcome)
}

/// Validate with a boolean evaluator. If the evaluator returns true, it means there is a violation
fn validate_with<S: Rdf, I: IterationStrategy<S>>(
    component: &IRComponent,
    shape: &IRShape,
    value_nodes: &ValueNodes<S>,
    strategy: I,
    evaluator: impl Fn(&I::Item) -> bool,
    msg: &str,
    maybe_path: Option<&SHACLPath>,
) -> Result<ValidationOutcome, ValidationError> {
    apply(
        component,
        shape,
        value_nodes,
        strategy,
        |item| Ok(evaluator(item)),
        |_| msg.to_owned(),
        maybe_path,
    )
}

/// Like [`validate_with`], with a message that depends on the item.
fn validate_with_message<S: Rdf, I: IterationStrategy<S>>(
    component: &IRComponent,
    shape: &IRShape,
    value_nodes: &ValueNodes<S>,
    strategy: I,
    evaluator: impl Fn(&I::Item) -> bool,
    msg: impl Fn(&I::Item) -> String,
    maybe_path: Option<&SHACLPath>,
) -> Result<ValidationOutcome, ValidationError> {
    apply(
        component,
        shape,
        value_nodes,
        strategy,
        |item| Ok(evaluator(item)),
        msg,
        maybe_path,
    )
}

/// Validate with a boolean evaluator. If the evaluator returns true, it means that there is a violation
fn validate_with_focus<S: Rdf, I: IterationStrategy<S>>(
    component: &IRComponent,
    shape: &IRShape,
    value_nodes: &ValueNodes<S>,
    strategy: I,
    evaluator: impl Fn(&S::Term, &I::Item) -> bool,
    msg: &str,
    maybe_path: Option<&SHACLPath>,
) -> Result<ValidationOutcome, ValidationError> {
    apply_with_focus(
        component,
        shape,
        value_nodes,
        strategy,
        |f, i| Ok(evaluator(f, i)),
        msg,
        maybe_path,
    )
}

/// Runs an ASK query per value node and emits a violation when the query
/// returns `false`. If the closure returns `None` for a value node, that node
/// is treated as conforming (use this for cases where the value node can't be
/// rendered into a SPARQL query — e.g. blank nodes that the SPARQL engine
/// would otherwise alias-match).
#[cfg(feature = "sparql")]
fn validate_ask_with_opt<S: QueryRDF>(
    component: &IRComponent,
    shape: &IRShape,
    store: &S,
    value_nodes: &ValueNodes<S>,
    eval_query: impl Fn(&S::Term) -> Option<String>,
    msg: &str,
    maybe_path: Option<&SHACLPath>,
) -> Result<ValidationOutcome, ValidationError> {
    apply(
        component,
        shape,
        value_nodes,
        ValueNodeIteration,
        |vn| match eval_query(vn) {
            None => Ok(false),
            Some(query) => match store.query_ask(&query) {
                Ok(ask) => Ok(!ask),
                Err(err) => Err(ValidationError::ask_query_error::<S>(err)),
            },
        },
        |_| msg.to_owned(),
        maybe_path,
    )
}

/// Format an [`Object`] as SPARQL term syntax.
/// Returns `None` for blank nodes, which can't be
/// referenced by label in a SPARQL query — bare `_:foo`
/// text is treated by the SPARQL engine as a fresh
/// existential variable, not a reference to the concrete
/// blank node in the data graph.
#[cfg(feature = "sparql")]
pub(crate) fn object_as_sparql(object: &Object) -> Option<String> {
    match object {
        Object::Iri(iri) => Some(format!("<{}>", iri.as_str())),
        Object::BlankNode(_) | Object::Triple { .. } => None,
        Object::Literal(lit) => {
            let lex = escape_sparql_string(lit.lexical_form());
            if let Some(lang) = lit.lang() {
                Some(format!("\"{lex}\"@{lang}"))
            } else {
                let dt = lit.datatype();
                let dt_iri = dt.get_iri().ok()?;
                Some(format!("\"{lex}\"^^<{}>", dt_iri.as_str()))
            }
        },
    }
}

/// Formats a Term as SPARQL term syntax.
#[cfg(feature = "sparql")]
pub(crate) fn term_as_sparql<S: Rdf>(term: &S::Term) -> Option<String> {
    let obj = S::term_as_object(term).ok()?;
    object_as_sparql(&obj)
}

/// Escape a string for inclusion in a SPARQL double-quoted literal.
#[cfg(feature = "sparql")]
fn escape_sparql_string(s: impl AsRef<str>) -> String {
    let mut out = String::with_capacity(s.as_ref().len());
    for ch in s.as_ref().chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}
