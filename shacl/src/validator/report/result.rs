use crate::error::ValidationError;
use crate::types::{MessageMap, Severity};
use crate::validator::report::error_mapper;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::Object;
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
use rudof_rdf::rdf_core::{BuildRDF, FocusRDF, SHACLPath};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ValidationResult {
    // Required
    focus_node: Object,
    constraint_component: Object,
    severity: Severity,

    // Optional
    path: Option<SHACLPath>,
    value: Option<Object>,
    source: Option<Object>,
    /// The constraint the result comes from, serialized as `sh:sourceConstraint`: the node a
    /// `sh:expression` is written on, or the shape a `sh:nodeByExpression` produced.
    source_constraint: Option<Object>,
    /// Nested results that caused this one, serialized as `sh:detail`
    /// (e.g. the violations that made a value node fail its `sh:node` shape).
    details: Vec<ValidationResult>,
    message: MessageMap,
}

impl ValidationResult {
    /// Creates a new validation result
    pub fn new(focus_node: Object, constraint_component: Object, severity: Severity) -> Self {
        Self {
            focus_node,
            constraint_component,
            severity,
            path: None,
            value: None,
            source: None,
            source_constraint: None,
            details: Vec::new(),
            message: Default::default(),
        }
    }

    #[must_use]
    pub fn with_path(mut self, path: Option<SHACLPath>) -> Self {
        self.path = path;
        self
    }

    #[must_use]
    pub fn with_value(mut self, value: Option<Object>) -> Self {
        self.value = value;
        self
    }
    #[must_use]
    pub fn with_source(mut self, source: Option<Object>) -> Self {
        self.source = source;
        self
    }
    #[must_use]
    pub fn with_source_constraint(mut self, source_constraint: Option<Object>) -> Self {
        self.source_constraint = source_constraint;
        self
    }
    #[must_use]
    pub fn with_details(mut self, details: Vec<ValidationResult>) -> Self {
        self.details = details;
        self
    }

    /// The same result without its nested `sh:detail` results, at any depth.
    #[must_use]
    pub fn without_details(mut self) -> Self {
        self.details.clear();
        self
    }
    #[must_use]
    pub fn with_message(mut self, message: MessageMap) -> Self {
        self.message = message;
        self
    }

    /// Replaces the severity and the message with the ones of the constraint, if it has them.
    pub(crate) fn annotate(&mut self, severity: Option<&Severity>, message: Option<&MessageMap>) {
        if let Some(severity) = severity {
            self.severity = severity.clone();
        }
        if let Some(message) = message {
            self.message = message.clone();
        }
    }

    pub fn details(&self) -> &[ValidationResult] {
        &self.details
    }

    pub fn constraint_component(&self) -> &Object {
        &self.constraint_component
    }

    pub fn message(&self) -> &MessageMap {
        &self.message
    }

    pub fn source(&self) -> Option<&Object> {
        self.source.as_ref()
    }

    pub fn source_constraint(&self) -> Option<&Object> {
        self.source_constraint.as_ref()
    }

    pub fn value(&self) -> Option<&Object> {
        self.value.as_ref()
    }

    pub fn path(&self) -> Option<&SHACLPath> {
        self.path.as_ref()
    }

    pub fn focus_node(&self) -> &Object {
        &self.focus_node
    }

    pub fn severity(&self) -> &Severity {
        &self.severity
    }
}

impl ValidationResult {
    pub(crate) fn parse<S: FocusRDF>(store: &mut S, validation_result: &S::Term) -> Result<Self, ValidationError> {
        // One level, as the validator writes: a cyclic or deep sh:detail would overflow the stack
        let mut details = Vec::new();
        for detail in store.objects_for(validation_result, &ShaclVocab::sh_detail().into())? {
            details.push(Self::parse_fields(store, &detail)?);
        }

        Ok(Self::parse_fields(store, validation_result)?.with_details(details))
    }

    /// Parses a result without its `sh:detail` results.
    fn parse_fields<S: FocusRDF>(store: &mut S, validation_result: &S::Term) -> Result<Self, ValidationError> {
        // Start processing the required fields
        let focus_node = store
            .object_for(validation_result, &ShaclVocab::sh_focus_node().into())?
            .ok_or(ValidationError::MissingRequiredField(
                ShaclVocab::SH_FOCUS_NODE.to_owned(),
            ))?;

        let severity = match store.object_for(validation_result, &ShaclVocab::sh_result_severity().into())? {
            Some(Object::Iri(severity)) => (&severity).into(),
            Some(other) => {
                return Err(ValidationError::InvalidIriValue {
                    field: ShaclVocab::SH_SEVERITY.to_owned(),
                    value: other.to_string(),
                });
            },
            None => {
                return Err(ValidationError::MissingRequiredField(
                    ShaclVocab::SH_SEVERITY.to_owned(),
                ));
            },
        };

        let constraint_component = store
            .object_for(validation_result, &ShaclVocab::sh_source_constraint_component().into())?
            .ok_or(ValidationError::MissingRequiredField(
                ShaclVocab::SH_SOURCE_CONSTRAINT_COMPONENT.to_owned(),
            ))?;

        // Process the optional fields
        // rudof_rdf parses a SHACL path without a check, in about 300 KiB at the depth limit in a debug build
        let path = crate::with_stack(|| store.get_path_for(validation_result, &ShaclVocab::sh_result_path().into()))?;

        let source = store.object_for(validation_result, &ShaclVocab::sh_source_shape().into())?;

        let value = store.object_for(validation_result, &ShaclVocab::sh_value().into())?;

        Ok(ValidationResult::new(focus_node, constraint_component, severity)
            .with_path(path)
            .with_source(source)
            .with_value(value))
    }

    pub fn to_rdf<RDF: BuildRDF + Sized>(
        &self,
        writer: &mut RDF,
        report_node: RDF::Subject,
    ) -> Result<(), ValidationError> {
        writer
            .add_type(report_node.clone(), ShaclVocab::sh_validation_result())
            .map_err(error_mapper::<RDF>(""))?;
        writer
            .add_triple(
                report_node.clone(),
                ShaclVocab::sh_focus_node(),
                self.focus_node.clone(),
            )
            .map_err(error_mapper::<RDF>("Error adding focus node to validation result"))?;
        writer
            .add_triple(
                report_node.clone(),
                ShaclVocab::sh_source_constraint_component(),
                self.constraint_component.clone(),
            )
            .map_err(error_mapper::<RDF>(
                "Error adding source constraint component to validation result",
            ))?;

        let severity: RDF::Term = <&Severity as Into<IriS>>::into(&self.severity).into();
        writer
            .add_triple(report_node.clone(), ShaclVocab::sh_result_severity(), severity)
            .map_err(error_mapper::<RDF>("Error adding severity to validation result"))?;

        for lit in self.message.iter_literals() {
            writer
                .add_triple::<_, _, RDF::Literal>(report_node.clone(), ShaclVocab::sh_result_message(), lit.into())
                .map_err(error_mapper::<RDF>("Error result message to validation result"))?;
        }

        if let Some(source) = &self.source {
            let term: RDF::Term = source.clone().into();
            writer
                .add_triple(report_node.clone(), ShaclVocab::sh_source_shape(), term)
                .map_err(error_mapper::<RDF>("Error adding source to validation result"))?;
        }

        if let Some(source_constraint) = &self.source_constraint {
            let term: RDF::Term = source_constraint.clone().into();
            writer
                .add_triple(report_node.clone(), ShaclVocab::sh_source_constraint(), term)
                .map_err(error_mapper::<RDF>(
                    "Error adding source constraint to validation result",
                ))?;
        }

        if let Some(path) = &self.path {
            // rudof_rdf writes a SHACL path without a check, in about 410 KiB at the depth limit in a debug build
            let result_path = crate::with_stack(|| writer.add_shacl_path(path))
                .map_err(error_mapper::<RDF>("Error serializing result path"))?;
            writer
                .add_triple(report_node.clone(), ShaclVocab::sh_result_path(), result_path)
                .map_err(error_mapper::<RDF>("Error adding result path to validation result"))?;
        }

        if let Some(value) = &self.value {
            let term: RDF::Term = value.clone().into();
            writer
                .add_triple(report_node.clone(), ShaclVocab::sh_value(), term)
                .map_err(error_mapper::<RDF>("Error adding value to validation result"))?;
        }

        for detail in &self.details {
            let detail_node: RDF::Term = writer
                .add_bnode()
                .map_err(error_mapper::<RDF>("Error creating bnode"))?
                .into();
            writer
                .add_triple(report_node.clone(), ShaclVocab::sh_detail(), detail_node.clone())
                .map_err(error_mapper::<RDF>("Error adding detail to validation result"))?;
            let detail_subject = RDF::Subject::try_from(detail_node)
                .map_err(|_| ValidationError::CastError("term".to_owned(), "subject".to_owned()))?;
            detail.to_rdf(writer, detail_subject)?;
        }

        Ok(())
    }
}

impl Display for ValidationResult {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ValidationResult(focus_node: {}, constraint_component: {}, severity: {}, message: {:?}, path: {:?}, value: {:?}, source: {:?}, source_constraint: {:?}, details: {:?})",
            self.focus_node,
            self.constraint_component,
            self.severity,
            self.message,
            self.path,
            self.value,
            self.source,
            self.source_constraint,
            self.details
        )
    }
}

impl PartialEq for ValidationResult {
    fn eq(&self, other: &Self) -> bool {
        self.focus_node == other.focus_node
            && self.constraint_component == other.constraint_component
            && self.severity == other.severity
            && self.path == other.path
            && self.value == other.value
            && self.source == other.source
            && self.details == other.details
    }
}

impl Hash for ValidationResult {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.focus_node.hash(state);
        self.constraint_component.hash(state);
        self.severity.hash(state);
        self.path.hash(state);
        self.value.hash(state);
        self.source.hash(state);
        self.details.hash(state);
    }
}
