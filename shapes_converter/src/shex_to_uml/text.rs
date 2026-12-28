//! The texts of a diagram. [`Uml2CoShaMo`](super::uml2coshamo::Uml2CoShaMo) reads them.

use coshamo::{
    Bound, Cardinality, Facet, Literal, NodeKind, Path, Property, SetConstraint, Shape, Stem, TripleExpr, Value,
    ValueConstraint,
};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_viz::{Color, colored, escape_markup};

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
            _ => self.raw(&path.to_sparql(&|iri| self.prefixmap.qualify(iri))),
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
            C::Ref(label) => match label {
                coshamo::ShapeLabel::Iri(iri) => format!("@{}", self.iri(iri)),
                coshamo::ShapeLabel::BNode(_) => self.raw(&format!("@{label}")),
            },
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
            C::Facet(facet) => self.raw(&self.facet(facet)),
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
            ValueConstraint::And(_) => format!("({text})"),
            ValueConstraint::Or(constraints) if !constraints.is_empty() => format!("({text})"),
            _ => text,
        }
    }

    /// A shape without a label inside a text.
    fn shape(&self, shape: &Shape) -> String {
        let properties = shape.properties().iter();
        let properties = properties.map(|(path, property)| self.property(path, property, None));
        let expressions = shape
            .expressions()
            .iter()
            .map(|e| self.triple_expr(&e.split_extra().0, &|_| None));
        let expressions: Vec<_> = properties.chain(expressions).collect();
        let closed = if shape.closed() {
            format!("{} ", self.keyword("CLOSED"))
        } else {
            String::new()
        };
        format!("{closed}{{ {} }}", expressions.join(" ; "))
    }

    fn value(&self, value: &Value) -> String {
        match value {
            Value::Iri(iri) => self.iri(iri),
            Value::Literal(literal) => self.literal(literal),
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
        texts.chain(others).collect::<Vec<_>>().join(" ")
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

pub(crate) const NODE_KINDS: [NodeKind; 6] = [
    NodeKind::Iri,
    NodeKind::BNode,
    NodeKind::Literal,
    NodeKind::NonLiteral,
    NodeKind::BNodeOrLiteral,
    NodeKind::IriOrLiteral,
];

pub(crate) fn kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Iri => "IRI",
        NodeKind::BNode => "BNODE",
        NodeKind::Literal => "LITERAL",
        NodeKind::NonLiteral => "NONLITERAL",
        NodeKind::BNodeOrLiteral => "BNodeOrLiteral",
        NodeKind::IriOrLiteral => "IRIOrLiteral",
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
