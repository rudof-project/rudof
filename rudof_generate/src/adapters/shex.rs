use crate::ir::{NodeKind, UnifiedConstraint, UnifiedConstraintModel, UnifiedPropertyConstraint, UnifiedShape};
use crate::metrics::conformance::TranslationMetrics;
use crate::{DataGeneratorError, Result};
use rudof_iri::IriS;
use shex_ast::ast::{NodeConstraint, ObjectValue, ShapeDecl, ShapeExpr, TripleExpr, ValueSetValue, XsFacet};
use shex_ast::compact::ShExParser;
use std::path::Path;

const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";

pub struct ShExToUnified;

impl Default for ShExToUnified {
    fn default() -> Self {
        Self
    }
}

impl ShExToUnified {
    pub async fn convert_file<P: AsRef<Path>>(
        &self,
        shex_path: P,
    ) -> Result<(UnifiedConstraintModel, TranslationMetrics)> {
        let path = shex_path.as_ref().to_path_buf();

        let schema = ShExParser::parse_buf(&path, None)
            .map_err(|e| DataGeneratorError::ShexParsing(format!("Failed to parse ShEx: {e}")))?;
        let shapes = schema
            .shapes()
            .ok_or_else(|| DataGeneratorError::ShexParsing("No shapes found in schema".to_owned()))?;

        self.convert_shapes(&shapes).await
    }

    pub async fn convert_schema(&self, schema_data: String) -> Result<(UnifiedConstraintModel, TranslationMetrics)> {
        // Create a default base IRI for parsing
        let default_base = IriS::new_unchecked("http://example.org/");
        let schema = ShExParser::parse(&schema_data, None, &default_base)
            .map_err(|e| DataGeneratorError::ShexParsing(format!("Failed to parse ShEx: {e}")))?;
        let shapes = schema
            .shapes()
            .ok_or_else(|| DataGeneratorError::ShexParsing("No shapes found in schema".to_owned()))?;

        self.convert_shapes(&shapes).await
    }

    async fn convert_shapes(&self, shapes: &[ShapeDecl]) -> Result<(UnifiedConstraintModel, TranslationMetrics)> {
        let mut model = UnifiedConstraintModel::new();
        let mut metrics = TranslationMetrics::default();

        for shape_decl in shapes {
            let unified_shape = self.convert_shape_decl(shape_decl, &mut metrics);
            model.add_shape(unified_shape);
        }

        Ok((model, metrics))
    }

    fn convert_shape_decl(&self, shape_decl: &ShapeDecl, metrics: &mut TranslationMetrics) -> UnifiedShape {
        let shape_id = shape_decl.id.to_string();
        let mut properties = Vec::new();
        let mut target_class = None;
        let mut closed = false;

        if let ShapeExpr::Shape(s) = &shape_decl.shape_expr {
            closed = s.is_closed();
        }
        if let ShapeExpr::Shape(s) = &shape_decl.shape_expr
            && let Some(expr) = &s.expression
        {
            target_class = Self::derive_target_class(&expr.te, &shape_id);
            self.extract_properties(&expr.te, &mut properties, metrics);
            let extra: Vec<String> = s.extra.iter().flatten().map(ToString::to_string).collect();
            for p in &mut properties {
                p.all_values_match = !extra.contains(&p.property_iri);
            }
        }

        UnifiedShape {
            id: shape_id,
            target_class,
            properties,
            closed,
            ignored_properties: Vec::new(),
            labels: Vec::new(),
        }
    }

    /// Find the class this shape expects its instances to carry.
    ///
    /// ShEx has no `sh:targetClass`, but the same intent is expressed as a
    /// constraint on `rdf:type` whose value set names one IRI, which is how
    /// shape extractors emit it:
    ///
    /// ```text
    /// :Publication { rdf:type [ub:Publication] ; ... }
    /// ```
    ///
    /// Only a single-valued set yields a target: a set naming several classes
    /// does not say which one an instance should receive, so those are left for
    /// value-set handling rather than guessed at here.
    ///
    /// A shape may state more than one such constraint, because instances of it
    /// carry more than one type. Extracted schemas do this for shapes that
    /// specialise another --- `:ResearchAssistant` requires both
    /// `ub:GraduateStudent` and `ub:ResearchAssistant`. Taking whichever came
    /// first would give three such shapes the same type and erase the
    /// distinction between them, so the class whose name matches the shape's is
    /// preferred, which is the one a `sh:targetClass` names for the same shape.
    fn derive_target_class(expr: &TripleExpr, shape_id: &str) -> Option<String> {
        let candidates = Self::rdf_type_values(expr);
        if candidates.is_empty() {
            return None;
        }
        let shape_local = Self::local_name(shape_id);
        candidates
            .iter()
            .find(|candidate| Self::local_name(candidate) == shape_local)
            .or_else(|| candidates.first())
            .cloned()
    }

    /// Every class named by a single-valued `rdf:type` constraint of this shape,
    /// in the order the schema states them.
    fn rdf_type_values(expr: &TripleExpr) -> Vec<String> {
        match expr {
            TripleExpr::EachOf { expressions, .. } | TripleExpr::OneOf { expressions, .. } => {
                expressions.iter().flat_map(|e| Self::rdf_type_values(&e.te)).collect()
            },
            TripleExpr::TripleConstraint {
                predicate: Some(predicate),
                value_expr,
                non_asserted: None | Some(false),
                ..
            } => {
                let extract = || -> Option<String> {
                    if !Self::is_rdf_type(&predicate.to_string()) {
                        return None;
                    }
                    let ShapeExpr::NodeConstraint(node_constraint) = &**value_expr.as_ref()? else {
                        return None;
                    };
                    let values = node_constraint.values()?;
                    let [ValueSetValue::ObjectValue(ObjectValue::IriRef(iri))] = values.as_slice() else {
                        return None;
                    };
                    Some(Self::strip_angle_brackets(&iri.to_string()))
                };
                extract().into_iter().collect()
            },
            TripleExpr::TripleConstraint { .. } | TripleExpr::Ref(_) => Vec::new(),
        }
    }

    /// The last path segment of an IRI, which is how a shape and the class it
    /// describes are named alike.
    fn local_name(iri: &str) -> &str {
        Self::strip_angle_brackets_str(iri)
            .rsplit(['#', '/', ':'])
            .next()
            .unwrap_or(iri)
    }

    /// Borrowing form of [`Self::strip_angle_brackets`].
    fn strip_angle_brackets_str(iri: &str) -> &str {
        iri.strip_prefix('<').and_then(|r| r.strip_suffix('>')).unwrap_or(iri)
    }

    /// Whether a predicate names `rdf:type`, written out in full or prefixed.
    fn is_rdf_type(predicate: &str) -> bool {
        matches!(
            Self::strip_angle_brackets(predicate).as_str(),
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type" | "rdf:type" | "a"
        )
    }

    /// IRIs reach us either bare or in the `<...>` form, depending on how the
    /// schema was written; the generator needs them bare.
    fn strip_angle_brackets(iri: &str) -> String {
        iri.strip_prefix('<')
            .and_then(|rest| rest.strip_suffix('>'))
            .unwrap_or(iri)
            .to_owned()
    }

    fn extract_properties(
        &self,
        expr: &TripleExpr,
        properties: &mut Vec<UnifiedPropertyConstraint>,
        metrics: &mut TranslationMetrics,
    ) {
        match expr {
            TripleExpr::EachOf { expressions, .. } | TripleExpr::OneOf { expressions, .. } => {
                for e in expressions {
                    self.extract_properties(&e.te, properties, metrics);
                }
            },
            // The generator does not write triple terms
            TripleExpr::TripleConstraint { predicate: None, .. }
            | TripleExpr::TripleConstraint {
                non_asserted: Some(true),
                ..
            } => {
                metrics.original_schema_constraints += 1;
            },
            TripleExpr::TripleConstraint {
                predicate: Some(predicate),
                value_expr,
                min,
                max,
                reifiers,
                ..
            } => {
                metrics.original_schema_constraints += reifiers.iter().flatten().count();
                let property_iri = predicate.to_string();
                let (min_card, max_card) = self.convert_cardinality(*min, *max);
                let mut constraints = Vec::new();

                if min.is_some() {
                    metrics.original_schema_constraints += 1;
                    metrics.represented_constraints_in_unified += 1;
                }
                if max.is_some() {
                    metrics.original_schema_constraints += 1;
                    metrics.represented_constraints_in_unified += 1;
                }

                if let Some(val_expr) = value_expr {
                    match &**val_expr {
                        ShapeExpr::Ref(ref_to) => {
                            metrics.original_schema_constraints += 1;
                            metrics.represented_constraints_in_unified += 1;
                            constraints.push(UnifiedConstraint::ShapeReference(ref_to.to_string()));
                        },
                        ShapeExpr::NodeConstraint(node_constraint) => {
                            self.convert_node_constraint(node_constraint, &mut constraints, metrics);
                        },
                        _ => {
                            // Unsupported complex value expression contributes to original constraints.
                            metrics.original_schema_constraints += 1;
                        },
                    }
                }

                properties.push(UnifiedPropertyConstraint {
                    property_iri,
                    constraints,
                    min_cardinality: min_card,
                    max_cardinality: max_card,
                    counts_matching_values: true,
                    all_values_match: true,
                });
            },
            TripleExpr::Ref(_) => {
                // Handle triple expression references if needed
            },
        }
    }

    fn convert_node_constraint(
        &self,
        node_constraint: &NodeConstraint,
        constraints: &mut Vec<UnifiedConstraint>,
        metrics: &mut TranslationMetrics,
    ) {
        // Convert datatype
        if let Some(dt) = node_constraint.datatype() {
            metrics.original_schema_constraints += 1;
            metrics.represented_constraints_in_unified += 1;
            constraints.push(UnifiedConstraint::Datatype(dt.to_string()));
        }

        // Convert node kind
        if let Some(nk) = node_constraint.node_kind() {
            metrics.original_schema_constraints += 1;
            metrics.represented_constraints_in_unified += 1;
            let unified_nk = match nk {
                shex_ast::ast::NodeKind::Iri => NodeKind::Iri,
                shex_ast::ast::NodeKind::BNode => NodeKind::BlankNode,
                shex_ast::ast::NodeKind::Literal => NodeKind::Literal,
                shex_ast::ast::NodeKind::NonLiteral => NodeKind::BlankNodeOrIri,
            };
            constraints.push(UnifiedConstraint::NodeKind(unified_nk));
        }

        if let Some(values) = node_constraint.values() {
            // A value set is one constraint: the IR either represents it or not.
            // Only explicit IRIs and literals are enumerable; stems, ranges and
            // language tags describe infinite sets and stay untranslated.
            metrics.original_schema_constraints += 1;
            let members: Option<Vec<crate::ir::Value>> = values
                .iter()
                .map(|v| match v {
                    ValueSetValue::ObjectValue(ObjectValue::IriRef(iri)) => {
                        Some(crate::ir::Value::Iri(Self::strip_angle_brackets(&iri.to_string())))
                    },
                    ValueSetValue::ObjectValue(ObjectValue::Literal(lit)) => {
                        let datatype = Self::strip_angle_brackets(&lit.datatype().to_string());
                        let datatype = (datatype != XSD_STRING).then_some(datatype);
                        Some(crate::ir::Value::Literal(lit.lexical_form(), datatype))
                    },
                    _ => None,
                })
                .collect();
            if let Some(members) = members.filter(|m| !m.is_empty()) {
                metrics.represented_constraints_in_unified += 1;
                constraints.push(UnifiedConstraint::In(members));
            } else if let Some(language) = Self::language_value_set(&values) {
                metrics.represented_constraints_in_unified += 1;
                constraints.push(language);
            }
        }

        if let Some(facets) = node_constraint.facets() {
            for facet in facets {
                metrics.original_schema_constraints += 1;
                if self.try_convert_xs_facet(&facet, constraints) {
                    metrics.represented_constraints_in_unified += 1;
                }
            }
        }

        // Basic constraint extraction - simplified for now
        // TODO: Add proper facet and value extraction when needed
    }

    /// A value set made only of language tags (`[@en @es]`) or only of
    /// language stems (`[@en~]`); mixtures and exclusions stay untranslated.
    fn language_value_set(values: &[ValueSetValue]) -> Option<UnifiedConstraint> {
        use shex_ast::ast::LangOrWildcard;
        let exact: Option<Vec<String>> = values
            .iter()
            .map(|v| match v {
                ValueSetValue::Language {
                    language_tag,
                    base_direction: None,
                } => Some(language_tag.as_str().to_owned()),
                _ => None,
            })
            .collect();
        if let Some(tags) = exact.filter(|t| !t.is_empty()) {
            return Some(UnifiedConstraint::Language { tags, ranges: false });
        }
        let stems: Option<Vec<String>> = values
            .iter()
            .map(|v| match v {
                ValueSetValue::LanguageStem {
                    stem: LangOrWildcard::Lang(lang),
                    base_direction: None,
                } => Some(lang.as_str().to_owned()),
                _ => None,
            })
            .collect();
        stems
            .filter(|t| !t.is_empty())
            .map(|tags| UnifiedConstraint::Language { tags, ranges: true })
    }

    fn try_convert_xs_facet(&self, facet: &XsFacet, constraints: &mut Vec<UnifiedConstraint>) -> bool {
        match facet {
            XsFacet::StringFacet(sf) => match sf {
                shex_ast::ast::StringFacet::Pattern(pattern) => {
                    constraints.push(UnifiedConstraint::Pattern(pattern.regex().to_owned()));
                    true
                },
                shex_ast::ast::StringFacet::MinLength(min) => {
                    constraints.push(UnifiedConstraint::MinLength(*min as u32));
                    true
                },
                shex_ast::ast::StringFacet::MaxLength(max) => {
                    constraints.push(UnifiedConstraint::MaxLength(*max as u32));
                    true
                },
                shex_ast::ast::StringFacet::Length(_) => false,
            },
            XsFacet::NumericFacet(nf) => match nf {
                shex_ast::ast::NumericFacet::MinInclusive(val) => {
                    constraints.push(UnifiedConstraint::MinInclusive(crate::ir::Value::Literal(
                        val.to_string(),
                        None,
                    )));
                    true
                },
                shex_ast::ast::NumericFacet::MaxInclusive(val) => {
                    constraints.push(UnifiedConstraint::MaxInclusive(crate::ir::Value::Literal(
                        val.to_string(),
                        None,
                    )));
                    true
                },
                shex_ast::ast::NumericFacet::MinExclusive(val) => {
                    constraints.push(UnifiedConstraint::MinExclusive(crate::ir::Value::Literal(
                        val.to_string(),
                        None,
                    )));
                    true
                },
                shex_ast::ast::NumericFacet::MaxExclusive(val) => {
                    constraints.push(UnifiedConstraint::MaxExclusive(crate::ir::Value::Literal(
                        val.to_string(),
                        None,
                    )));
                    true
                },
                shex_ast::ast::NumericFacet::TotalDigits(_) | shex_ast::ast::NumericFacet::FractionDigits(_) => false,
            },
        }
    }

    /// Translate a ShEx cardinality into the unified interval.
    ///
    /// `None` on the way out means unbounded, so an omitted upper bound must
    /// not be passed through as `None`: ShEx defines an omitted cardinality as
    /// exactly `{1,1}`, and reading it as unbounded would let the generator
    /// emit any number of values for a property the schema pins to one.
    /// A negative upper bound is ShEx's own spelling of unbounded and does
    /// become `None`.
    fn convert_cardinality(&self, min: Option<i32>, max: Option<i32>) -> (Option<u32>, Option<u32>) {
        let min_card = match min {
            None => Some(1), // Default min cardinality is 1
            Some(m) if m >= 0 => Some(m as u32),
            Some(_) => Some(0), // Negative values become 0
        };

        let max_card = match max {
            Some(m) if m >= 0 => Some(m as u32),
            Some(_) => None,  // `*` or `+`: genuinely unbounded
            None => min_card, // omitted: exactly as many as the minimum
        };

        (min_card, max_card)
    }
}
