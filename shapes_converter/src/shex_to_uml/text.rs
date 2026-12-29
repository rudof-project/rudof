//! The texts of a diagram. [`Uml2CoShaMo`](super::uml2coshamo::Uml2CoShaMo) reads them.

use super::coshamo2uml::{CLOSED, EXTENDS, EXTRA, NON_ASSERTED, is_language_with_direction, operands};
use coshamo::{
    Bound, Cardinality, Facet, Literal, NodeKind, NonAsserted, Path, Property, ReifierBlock, SetConstraint, Shape,
    ShapeLabel, Stem, TripleExpr, TripleTerm, Value, ValueConstraint,
};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_viz::{Color, colored, escape_markup};

/// The word before the constraint on a triple term, if the graph must have the triple.
pub(crate) const ASSERTED: &str = "ASSERTED";
/// The word before the constraint on the triple terms of a property.
pub(crate) const WITH: &str = "WITH";

/// Writes constraints in a syntax similar to the one of ShEx.
pub(crate) struct Texts<'a> {
    prefixmap: &'a PrefixMap,
    /// The color of the keywords. Without it, the texts have no markup.
    keyword_color: Option<Color>,
}

impl<'a> Texts<'a> {
    /// Texts without colors and without links.
    pub fn plain(prefixmap: &'a PrefixMap) -> Self {
        Texts {
            prefixmap,
            keyword_color: None,
        }
    }

    pub fn with_markup(prefixmap: &'a PrefixMap, keyword_color: Color) -> Self {
        Texts {
            prefixmap,
            keyword_color: Some(keyword_color),
        }
    }

    pub fn keyword(&self, keyword: &str) -> String {
        match self.keyword_color {
            Some(color) => colored(keyword, color),
            None => keyword.to_owned(),
        }
    }

    fn raw(&self, text: &str) -> String {
        match self.keyword_color {
            Some(_) => escape_markup(text),
            None => text.to_owned(),
        }
    }

    /// `label` instead of the name of an IRI, as a link to it.
    pub fn link(&self, iri: &IriS, label: Option<&str>) -> String {
        let name = self.prefixmap.qualify(iri);
        let text = self.raw(label.unwrap_or(&name));
        match self.keyword_color {
            Some(_) => format!("[[{iri} {text}]]"),
            None => text,
        }
    }

    pub fn iri(&self, iri: &IriS) -> String {
        self.link(iri, None)
    }

    pub fn path(&self, path: &Path, label: Option<&str>) -> String {
        match path.predicate() {
            Some(predicate) if path.is_predicate() => self.link(predicate, label),
            _ if let Path::NonAsserted(NonAsserted::Predicate(predicate)) = path => {
                format!("{} {}", self.keyword(NON_ASSERTED), self.link(predicate, label))
            },
            _ if let Path::NonAsserted(NonAsserted::Inverse(predicate)) = path => {
                format!("{} ^{}", self.keyword(NON_ASSERTED), self.iri(predicate))
            },
            _ if let Path::NonAsserted(NonAsserted::Except(others)) = path => {
                let others: Vec<_> = others.iter().map(|other| self.iri(other)).collect();
                format!("{} !({})", self.keyword(NON_ASSERTED), others.join("|"))
            },
            _ => self.raw(&path.to_sparql(&|iri| self.prefixmap.qualify(iri))),
        }
    }

    /// `CLOSED`, `CLOSED NONASSERTED` or `CLOSED ALL`.
    pub fn closed(&self, closed: bool, closed_non_asserted: bool) -> Option<String> {
        let words = match (closed, closed_non_asserted) {
            (false, false) => return None,
            (true, false) => CLOSED.to_owned(),
            (false, true) => format!("{CLOSED} {NON_ASSERTED}"),
            (true, true) => format!("{CLOSED} ALL"),
        };
        Some(self.keyword(&words))
    }

    /// `EXTRA ex:p` and `EXTRA NONASSERTED ex:q`
    pub fn extra<'p>(&self, paths: impl IntoIterator<Item = &'p Path>) -> Vec<String> {
        let (mut asserted, mut non_asserted) = (Vec::new(), Vec::new());
        for path in paths {
            match path {
                Path::NonAsserted(NonAsserted::Predicate(predicate)) => non_asserted.push(self.iri(predicate)),
                path => asserted.push(self.path(path, None)),
            }
        }
        let words = [
            (EXTRA.to_owned(), asserted),
            (format!("{EXTRA} {NON_ASSERTED}"), non_asserted),
        ];
        let words = words.into_iter().filter(|(_, predicates)| !predicates.is_empty());
        words
            .map(|(words, predicates)| format!("{} {}", self.keyword(&words), predicates.join(" ")))
            .collect()
    }

    fn label(&self, label: &ShapeLabel) -> String {
        match label {
            ShapeLabel::Iri(iri) => format!("@{}", self.iri(iri)),
            ShapeLabel::BNode(_) => self.raw(&format!("@{label}")),
        }
    }

    /// The constraint, its operands in parentheses if they need them.
    pub fn constraint(&self, constraint: &ValueConstraint) -> String {
        use ValueConstraint as C;
        match constraint {
            C::Any => ".".to_owned(),
            C::Datatype(iri) => self.iri(iri),
            C::NodeKind(kind) => kind_name(*kind).to_owned(),
            C::Class(iri) => format!("{} {}", self.keyword("a"), self.iri(iri)),
            C::Ref(label) => self.label(label),
            C::Values(values) if values.is_empty() => "[ ]".to_owned(),
            C::Values(values) => {
                let values: Vec<_> = values.iter().map(|value| self.value(value)).collect();
                format!("[ {} ]", values.join(" "))
            },
            C::Stem(stem) => {
                let stem = match stem {
                    Stem::Iri(iri) => self.raw(&self.prefixmap.qualify(iri)),
                    Stem::Literal(text) => self.literal(&Literal::string(text)),
                    Stem::Language(lang) => format!("@{lang}"),
                };
                format!("[ {stem}{} ]", self.raw("~"))
            },
            C::Language(lang) => format!("[ @{lang} ]"),
            C::Direction(direction) => format!("[ @--{direction} ]"),
            C::TripleTerm(triple_term) => self.triple_term(triple_term),
            C::Facet(facet) => self.raw(&self.facet(facet)),
            C::And(constraints) if is_language_with_direction(constraints) => {
                let find = |is: fn(&C) -> Option<String>| constraints.iter().find_map(is).unwrap_or_default();
                let lang = find(|c| match c {
                    C::Language(lang) => Some(lang.to_string()),
                    _ => None,
                });
                let direction = find(|c| match c {
                    C::Direction(direction) => Some(direction.to_string()),
                    _ => None,
                });
                format!("[ @{lang}--{direction} ]")
            },
            C::And(constraints) => {
                // The kind of the values, the facets, and the others
                let is_type = |c: &C| matches!(c, C::Datatype(_) | C::NodeKind(_) | C::Class(_));
                let types = constraints.iter().filter(|c| is_type(c));
                let mut operands: Vec<_> = types.map(|c| self.constraint(c)).collect();
                operands.extend(self.facets(constraints.iter()));
                let others = constraints.iter().filter(|c| !is_type(c) && !matches!(c, C::Facet(_)));
                operands.extend(others.map(|c| self.operand(c)));
                operands.join(&format!(" {} ", self.keyword("AND")))
            },
            C::Or(constraints) if constraints.is_empty() => "[ ]".to_owned(),
            C::Or(constraints) => {
                let operands: Vec<_> = constraints.iter().map(|c| self.constraint(c)).collect();
                operands.join(&format!(" {} ", self.keyword("OR")))
            },
            C::Not(negated) => format!("{} {}", self.keyword("NOT"), self.operand(negated)),
            C::Shape(shape) => self.shape(shape),
        }
    }

    fn operand(&self, constraint: &ValueConstraint) -> String {
        let text = self.constraint(constraint);
        match constraint {
            ValueConstraint::And(constraints) if !is_language_with_direction(constraints) => format!("({text})"),
            ValueConstraint::Shape(shape) if !self.is_one_shape(shape) => format!("({text})"),
            ValueConstraint::Or(constraints) if !constraints.is_empty() => format!("({text})"),
            _ => text,
        }
    }

    /// True if the shape has no operators.
    fn is_one_shape(&self, shape: &Shape) -> bool {
        let (constraints, bodies) = operands(shape);
        constraints.is_empty() && bodies.len() <= 1
    }

    /// A shape without a label inside a text, as `CLOSED EXTRA ex:p { ex:p IRI ; ex:q . }`. It is a
    /// conjunction if one pair of braces is not enough.
    fn shape(&self, shape: &Shape) -> String {
        let (constraints, bodies) = operands(shape);
        let bodies = bodies.iter().map(|body| {
            let extends = body.extends.iter();
            let extends = extends.map(|label| format!("{} {}", self.keyword(EXTENDS), self.label(label)));
            let members = body
                .expressions
                .iter()
                .map(|member| self.triple_expr(member, &|_| None));
            let members = members.collect::<Vec<_>>().join(" ; ");
            let triples = if members.is_empty() {
                "{ }".to_owned()
            } else {
                format!("{{ {members} }}")
            };
            let words = extends.chain(self.closed(body.closed, body.closed_non_asserted));
            words
                .chain(self.extra(&body.extra))
                .chain([triples])
                .collect::<Vec<_>>()
                .join(" ")
        });
        let operands: Vec<_> = constraints.iter().map(|c| self.operand(c)).chain(bodies).collect();
        if operands.is_empty() {
            return "{ }".to_owned();
        }
        operands.join(&format!(" {} ", self.keyword("AND")))
    }

    fn value(&self, value: &Value) -> String {
        match value {
            Value::Iri(iri) => self.iri(iri),
            Value::Literal(literal) => self.literal(literal),
            Value::TripleTerm(triple) => {
                format!(
                    "{} {} {} {}",
                    self.raw("<<("),
                    self.iri(&triple.subject),
                    self.iri(&triple.predicate),
                    self.value(&triple.object)
                ) + " )>>"
            },
        }
    }

    fn literal(&self, literal: &Literal) -> String {
        self.raw(&literal.to_turtle(|iri| self.prefixmap.qualify(iri)))
    }

    /// The facets of a conjunction, without an operator between them.
    fn facets<'c>(&self, constraints: impl Iterator<Item = &'c ValueConstraint>) -> Option<String> {
        let facets = constraints.filter_map(|c| match c {
            ValueConstraint::Facet(facet) => Some(facet),
            _ => None,
        });
        let facets: Vec<_> = facets.collect();
        let length = facets.iter().find_map(|facet| match facet {
            Facet::MinLength(n) if facets.contains(&&Facet::MaxLength(*n)) => Some(*n),
            _ => None,
        });
        let others = facets
            .iter()
            .filter(|f| length.is_none() || !matches!(f, Facet::MinLength(_) | Facet::MaxLength(_)));
        let texts = length.map(|n| format!("length={n}")).into_iter();
        let texts: Vec<_> = texts.chain(others.map(|facet| self.raw(&self.facet(facet)))).collect();
        (!texts.is_empty()).then(|| texts.join(" "))
    }

    fn facet(&self, facet: &Facet) -> String {
        let bound = |bound: &Bound| bound.literal().to_turtle(|iri| self.prefixmap.qualify(iri));
        match facet {
            Facet::MinLength(n) => format!("minLength={n}"),
            Facet::MaxLength(n) => format!("maxLength={n}"),
            Facet::Pattern(pattern) => {
                let flags = pattern.flags().unwrap_or_default();
                format!("pattern=/{}/{flags}", escape_slashes(pattern.regex()))
            },
            Facet::MinInclusive(b) => format!("minInclusive={}", bound(b)),
            Facet::MinExclusive(b) => format!("minExclusive={}", bound(b)),
            Facet::MaxInclusive(b) => format!("maxInclusive={}", bound(b)),
            Facet::MaxExclusive(b) => format!("maxExclusive={}", bound(b)),
            Facet::TotalDigits(n) => format!("totalDigits={n}"),
            Facet::FractionDigits(n) => format!("fractionDigits={n}"),
        }
    }

    pub fn set_constraint(&self, constraint: &SetConstraint) -> String {
        match constraint.path() {
            Some(path) => format!("{}={}", constraint.name(), self.path(&path, None)),
            None => constraint.name().to_owned(),
        }
    }

    /// The constraint on the values, the cardinality, and the constraints on all the values.
    pub fn property_value(&self, property: &Property) -> String {
        let cardinality = cardinality(property.cardinality());
        let others = property.set_constraints().iter().map(|c| self.set_constraint(c));
        let texts = std::iter::once(self.constraint(property.value())).chain(cardinality);
        let texts = texts.chain(self.reifiers(property));
        texts.chain(others).collect::<Vec<_>>().join(" ")
    }

    /// `{| ex:source IRI |} +` for each block. If the constraint on the triples is not a list of
    /// blocks, `WITH` and the constraint on their triple terms.
    pub fn reifiers(&self, property: &Property) -> Option<String> {
        if property.triple().is_any() {
            return None;
        }
        Some(match property.reifiers() {
            Some(blocks) => {
                let blocks: Vec<_> = blocks.iter().map(|block| self.block(block)).collect();
                blocks.join(" ")
            },
            None => format!("{} {}", self.keyword(WITH), self.operand(property.triple())),
        })
    }

    fn block(&self, block: &ReifierBlock) -> String {
        let count = cardinality(block.cardinality)
            .map(|count| format!(" {count}"))
            .unwrap_or_default();
        // An open shape does not need its braces
        let text = match &block.reifier {
            ValueConstraint::Shape(shape) if self.is_one_shape(shape) => {
                let text = self.shape(shape);
                let members = text.strip_prefix("{ ").and_then(|text| text.strip_suffix(" }"));
                members.map(str::to_owned).unwrap_or(text)
            },
            reifier => self.constraint(reifier),
        };
        format!("{{| {text} |}}{count}")
    }

    /// `<<( S P O )>>`. The predicate is an IRI, a value set, or a constraint in parentheses.
    pub fn triple_term(&self, triple_term: &TripleTerm) -> String {
        let predicate = match &triple_term.predicate {
            ValueConstraint::Any => ".".to_owned(),
            ValueConstraint::Values(values) => match (values.first(), values.len()) {
                (Some(Value::Iri(iri)), 1) => self.iri(iri),
                _ => self.constraint(&triple_term.predicate),
            },
            predicate => format!("({})", self.constraint(predicate)),
        };
        let asserted = match triple_term.asserted {
            Some(true) => format!("{} ", self.keyword(ASSERTED)),
            Some(false) => format!("{} ", self.keyword(NON_ASSERTED)),
            None => String::new(),
        };
        let (subject, object) = (self.operand(&triple_term.subject), self.operand(&triple_term.object));
        format!("{asserted}{} {subject} {predicate} {object} )>>", self.raw("<<("))
    }

    pub fn property(&self, path: &Path, property: &Property, label: Option<&str>) -> String {
        format!("{} {}", self.path(path, label), self.property_value(property))
    }

    /// `label` gives the label of a property that the text has instead of its name.
    pub fn triple_expr<'p>(
        &self,
        expression: &'p TripleExpr,
        label: &dyn Fn(&'p Property) -> Option<&'p str>,
    ) -> String {
        let (members, separator, count) = match expression {
            TripleExpr::Property(path, property) => return self.property(path, property, label(property)),
            TripleExpr::EachOf(members, count) => (members, " ; ", *count),
            TripleExpr::OneOf(members, count) => (members, " | ", *count),
        };
        let members: Vec<_> = members.iter().map(|member| self.triple_expr(member, label)).collect();
        let count = cardinality(count).map(|count| format!(" {count}")).unwrap_or_default();
        format!("( {} ){count}", members.join(separator))
    }
}

/// `None` for the default cardinality.
pub(crate) fn cardinality(cardinality: Cardinality) -> Option<String> {
    match (cardinality.min(), cardinality.max()) {
        (1, Some(1)) => None,
        (0, None) => Some("*".to_owned()),
        (1, None) => Some("+".to_owned()),
        (0, Some(1)) => Some("?".to_owned()),
        (min, None) => Some(format!("{min}-*")),
        (min, Some(max)) if min == max => Some(format!("{{{max}}}")),
        (min, Some(max)) => Some(format!("{min}-{max}")),
    }
}

pub(crate) const NODE_KINDS: [NodeKind; 7] = [
    NodeKind::Iri,
    NodeKind::BNode,
    NodeKind::Literal,
    NodeKind::NonLiteral,
    NodeKind::BNodeOrLiteral,
    NodeKind::IriOrLiteral,
    NodeKind::TripleTerm,
];

pub(crate) fn kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Iri => "IRI",
        NodeKind::BNode => "BNODE",
        NodeKind::Literal => "LITERAL",
        NodeKind::NonLiteral => "NONLITERAL",
        NodeKind::BNodeOrLiteral => "BNodeOrLiteral",
        NodeKind::IriOrLiteral => "IRIOrLiteral",
        NodeKind::TripleTerm => "TRIPLE",
    }
}

/// Escapes each `/` that the regular expression does not escape yet.
fn escape_slashes(regex: &str) -> String {
    let mut escaped = String::new();
    let mut chars = regex.chars();
    while let Some(c) = chars.next() {
        match c {
            '/' => escaped.push_str("\\/"),
            '\\' => {
                escaped.push(c);
                escaped.extend(chars.next());
            },
            _ => escaped.push(c),
        }
    }
    escaped
}
