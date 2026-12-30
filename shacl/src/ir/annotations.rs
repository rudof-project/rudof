use crate::ast::{ASTNodeExpr, ASTSchema};
use crate::ir::component::IRComponent;
use crate::ir::error::IRError;
use crate::ir::{IRNodeExpr, IRSchema, IRShape, ShapeLabelIdx};
use crate::types::{Annotation, Annotations};
use rudof_iri::IriS;
use rudof_rdf::rdf_core::BuildRDF;
use rudof_rdf::rdf_core::term::{Object, Triple};
use rudof_rdf::rdf_core::vocabs::{RdfVocab, ShaclVocab};
use std::collections::{HashMap, HashSet};
use std::fmt::{Display, Formatter};

type Shapes = HashMap<ShapeLabelIdx, IRShape>;

impl Annotations<ASTNodeExpr> {
    pub(crate) fn compile(&self, ast: &ASTSchema, ir: &mut IRSchema) -> Result<Annotations<IRNodeExpr>, IRError> {
        let mut compiled = Annotations::default();
        for (position, annotations) in &self.components {
            let annotations = annotations.iter().map(|annotation| {
                let deactivated = annotation.deactivated.as_ref();
                Ok(Annotation {
                    parameter: annotation.parameter.clone(),
                    severity: annotation.severity.clone(),
                    message: annotation.message.clone(),
                    deactivated: deactivated.map(|e| IRNodeExpr::compile(e, ast, ir)).transpose()?,
                })
            });
            let annotations = annotations.collect::<Result<_, IRError>>()?;
            compiled.components.insert(*position, annotations);
        }
        for (position, expr) in &self.property_shapes {
            let expr = IRNodeExpr::compile(expr, ast, ir)?;
            compiled.property_shapes.insert(*position, expr);
        }
        Ok(compiled)
    }
}

impl Annotations<IRNodeExpr> {
    /// Writes the component at `position` of the shape `id`, with its annotations.
    pub(crate) fn register_component<RDF: BuildRDF>(
        &self,
        position: usize,
        component: &IRComponent,
        id: &Object,
        graph: &mut RDF,
        shapes: &Shapes,
    ) -> Result<(), IRError> {
        let annotations = self.of_component(position);
        let before: Vec<HashSet<RDF::Term>> = annotations
            .iter()
            .map(|a| values(graph, id, &a.parameter))
            .collect::<Result<_, _>>()?;
        component.register(id, graph, shapes)?;
        for (annotation, before) in annotations.iter().zip(before) {
            let after = values(graph, id, &annotation.parameter)?;
            // Two constraints can share the value of a parameter, such as sh:qualifiedMinCount
            let new: Vec<_> = after.difference(&before).cloned().collect();
            let annotated = if new.is_empty() {
                after.into_iter().collect()
            } else {
                new
            };
            for value in annotated {
                let reifier = add_reifier(graph, id, &annotation.parameter, value)?;
                if let Some(severity) = &annotation.severity {
                    let severity: IriS = severity.clone().into();
                    add(graph, &reifier, ShaclVocab::sh_severity(), severity.into())?;
                }
                for message in annotation.message.iter().flat_map(|m| m.iter_literals()) {
                    let message: RDF::Literal = message.into();
                    add(graph, &reifier, ShaclVocab::sh_message(), message.into())?;
                }
                if let Some(deactivated) = &annotation.deactivated {
                    let deactivated = deactivated.register(graph, shapes)?;
                    add(graph, &reifier, ShaclVocab::sh_deactivated(), deactivated)?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn register_property_shapes<RDF: BuildRDF>(
        &self,
        property_shapes: &[ShapeLabelIdx],
        id: &Object,
        graph: &mut RDF,
        shapes: &Shapes,
    ) -> Result<(), IRError> {
        for (position, deactivated) in &self.property_shapes {
            let idx = property_shapes[*position];
            let shape = shapes.get(&idx).ok_or(IRError::ShapeNotFound(idx))?;
            let reifier = add_reifier(graph, id, &ShaclVocab::sh_property(), shape.id().clone().into())?;
            let deactivated = deactivated.register(graph, shapes)?;
            add(graph, &reifier, ShaclVocab::sh_deactivated(), deactivated)?;
        }
        Ok(())
    }
}

fn subject<RDF: BuildRDF>(id: &Object) -> RDF::Subject {
    // A shape is an IRI or a blank node
    id.clone().try_into().unwrap_or_else(|_| unreachable!())
}

fn values<RDF: BuildRDF>(graph: &RDF, id: &Object, parameter: &IriS) -> Result<HashSet<RDF::Term>, IRError> {
    let triples = graph
        .triples_with_subject_predicate(&subject::<RDF>(id), &parameter.clone().into())
        .map_err(|e| IRError::from_rdf_err::<RDF>("read the values of a parameter", e))?;
    Ok(triples.map(Triple::into_object).collect())
}

/// Adds a reifier of the triple `id parameter value`.
fn add_reifier<RDF: BuildRDF>(
    graph: &mut RDF,
    id: &Object,
    parameter: &IriS,
    value: RDF::Term,
) -> Result<RDF::Subject, IRError> {
    let triple = RDF::Triple::new(subject::<RDF>(id), parameter.clone(), value);
    let bnode = graph
        .add_bnode()
        .map_err(|e| IRError::from_rdf_err::<RDF>("add the reifier of a constraint", e))?;
    let reifier: RDF::Subject = bnode.into();
    add(graph, &reifier, RdfVocab::rdf_reifies(), RDF::triple_as_term(&triple))?;
    Ok(reifier)
}

fn add<RDF: BuildRDF>(
    graph: &mut RDF,
    subject: &RDF::Subject,
    predicate: IriS,
    object: RDF::Term,
) -> Result<(), IRError> {
    graph
        .add_triple(subject.clone(), predicate, object)
        .map_err(IRError::add_triple::<RDF>)
}

impl Display for Annotations<IRNodeExpr> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        for annotation in self.components.values().flatten() {
            write!(f, " Annotation of {}:", annotation.parameter)?;
            if let Some(severity) = &annotation.severity {
                write!(f, " severity {severity}")?;
            }
            if let Some(message) = &annotation.message {
                write!(f, " message {message}")?;
            }
            if let Some(deactivated) = &annotation.deactivated {
                write!(f, " deactivated {deactivated}")?;
            }
            writeln!(f)?;
        }
        for (position, deactivated) in &self.property_shapes {
            writeln!(f, " Annotation of property shape {position}: deactivated {deactivated}")?;
        }
        Ok(())
    }
}
