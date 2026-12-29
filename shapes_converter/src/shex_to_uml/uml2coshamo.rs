use super::coshamo2uml::{
    AND, CLOSED, EACH_OF, EXTENDS, EXTRA, NON_ASSERTED, NOT, ONE_OF, OR, PARTS, REIFIERS, START, TARGET_CLASS,
    UNDEFINED,
};
use super::text::{ASSERTED, NODE_KINDS, WITH, kind_name};
use coshamo::{
    Bound, Cardinality, CoShaMo, CoShaMoError, Facet, NodeKind, NonAsserted, Path, Pattern, Property, ReifierBlock,
    SetConstraint, Shape, ShapeLabel, Stem, TripleExpr, TripleTerm, TripleValue, Value, ValueConstraint,
};
use prefixmap::PrefixMap;
use rudof_iri::IriS;
use rudof_rdf::rdf_core::term::literal::Lang;
use rudof_viz::{BoxId, Connector, ConnectorKind, Diagram, DiagramBox, plain_text, text_with_urls};
use std::collections::HashSet;
use thiserror::Error;

/// Why a diagram is not a model.
#[derive(Debug, Error)]
pub enum Uml2CoShaMoError {
    #[error("Cannot read '{text}' in the box '{title}': {error}")]
    Text { text: String, title: String, error: String },

    #[error("The box '{title}' {error}")]
    Box { title: String, error: String },

    #[error(transparent)]
    CoShaMo(#[from] CoShaMoError),
}

/// Converts the diagrams of [`CoShaMo2Uml`](crate::CoShaMo2Uml) to CoShaMo models. It is the
/// opposite conversion.
///
/// It finds the meaning of a box in its texts and its connectors. The colors, the positions and the
/// shapes of the operators do not matter. The diagrams do not have the annotations of a model.
#[derive(Clone, Debug, Default)]
pub struct Uml2CoShaMo;

type Result<T, E = Uml2CoShaMoError> = std::result::Result<T, E>;

impl Uml2CoShaMo {
    pub fn new() -> Self {
        Self
    }

    /// `diagram` has its prefixes in comments, for example `prefix ex: <http://example.org/>`.
    pub fn convert(&self, diagram: &Diagram) -> Result<CoShaMo> {
        let mut prefixmap = PrefixMap::new();
        for comment in diagram.comments() {
            if let Some((alias, namespace)) = comment.strip_prefix("prefix ").and_then(|c| c.split_once(':'))
                && let Some(iri) = namespace.trim().strip_prefix('<').and_then(|iri| iri.strip_suffix('>'))
            {
                prefixmap.add_prefix(alias.trim(), IriS::new_unchecked(iri));
            }
        }
        let reader = Reader {
            diagram,
            prefixmap: &prefixmap,
        };
        let mut coshamo = CoShaMo::new().with_prefixmap(prefixmap.clone());
        let mut start = None;
        for b in diagram.boxes() {
            let is_class = b.shape() == rudof_viz::Shape::Class;
            if is_class && b.stereotype() != Some(UNDEFINED) {
                coshamo.add_shape(reader.label(b)?, reader.labelled_shape(b)?)?;
            } else if !is_class && plain_text(b.title()).trim() == START {
                let targets: Vec<_> = diagram.connectors().filter(|c| c.source() == b.id()).collect();
                let targets = targets.into_iter().map(|c| reader.target(c, &mut HashSet::new()));
                start = Some(ValueConstraint::and_as_written(targets.collect::<Result<Vec<_>>>()?));
            }
        }
        Ok(coshamo.with_start(start))
    }
}

struct Reader<'a> {
    diagram: &'a Diagram,
    prefixmap: &'a PrefixMap,
}

/// The boxes from the current one to the one of a class, to find cycles.
type Visited = HashSet<BoxId>;

/// What a box and its connectors say.
#[derive(Default)]
struct Content {
    closed: bool,
    closed_non_asserted: bool,
    extra: Vec<Path>,
    target_classes: Vec<IriS>,
    extends: Vec<ShapeLabel>,
    constraints: Vec<ValueConstraint>,
    expressions: Vec<TripleExpr>,
}

impl Content {
    fn into_constraint(self) -> ValueConstraint {
        let mut paths: Vec<Path> = Vec::new();
        for expression in &self.expressions {
            paths.extend(expression.properties().into_iter().map(|(path, _)| path.clone()));
        }
        let mut expression = TripleExpr::each_of(self.expressions, Cardinality::ONE);
        for predicate in self.extra {
            if paths.contains(&predicate) {
                expression = expression.with_extra(predicate);
            }
        }
        let mut shape = Shape::new()
            .with_closed(self.closed)
            .with_closed_non_asserted(self.closed_non_asserted)
            .with_extends(self.extends);
        shape.add_triple_expr(expression);
        shape.sort_properties(&paths);
        let constraints = std::iter::once(ValueConstraint::from(shape)).chain(self.constraints);
        ValueConstraint::and_as_written(constraints)
    }
}

impl Reader<'_> {
    fn error(&self, b: &DiagramBox, error: impl Into<String>) -> Uml2CoShaMoError {
        Uml2CoShaMoError::Box {
            title: plain_text(b.title()),
            error: error.into(),
        }
    }

    fn get_box(&self, id: BoxId) -> Result<&DiagramBox> {
        self.diagram.get_box(id).ok_or_else(|| Uml2CoShaMoError::Box {
            title: id.to_string(),
            error: "does not exist".to_owned(),
        })
    }

    fn label(&self, b: &DiagramBox) -> Result<ShapeLabel> {
        let title = plain_text(b.title());
        let title = title.trim();
        if let Some(id) = title.strip_prefix("_:") {
            return Ok(ShapeLabel::BNode(id.to_owned()));
        }
        let iri = match b.href() {
            Some(href) => Ok(IriS::new_unchecked(href)),
            None => self.iri(title),
        };
        let iri = iri.map_err(|error| self.error(b, format!("needs the name of a shape as its title: {error}")));
        iri.map(ShapeLabel::Iri)
    }

    fn labelled_shape(&self, b: &DiagramBox) -> Result<Shape> {
        let mut content = self.content(b, &mut HashSet::new())?;
        let target_classes = std::mem::take(&mut content.target_classes);
        Ok(Shape::from(content.into_constraint()).with_target_classes(target_classes))
    }

    /// Reads the texts of a class or of a box without a title, and its connectors.
    fn content(&self, b: &DiagramBox, visited: &mut Visited) -> Result<Content> {
        let mut content = Content::default();
        let mut parts = Vec::new();
        for line in b.compartments().iter().flat_map(|section| section.lines()) {
            let text = text_with_urls(line);
            self.read_line(text.trim(), &mut content)
                .map_err(|error| Uml2CoShaMoError::Text {
                    text: plain_text(line),
                    title: plain_text(b.title()),
                    error,
                })?;
        }
        for c in self.diagram.connectors().filter(|c| c.source() == b.id()) {
            match c.kind() {
                ConnectorKind::Generalization => {
                    let parent = self.get_box(c.target())?;
                    if parent.shape() != rudof_viz::Shape::Class {
                        return Err(self.error(b, "can only extend a shape with a name"));
                    }
                    content.extends.push(self.label(parent)?);
                },
                ConnectorKind::Association => {
                    let expression = self.arrow(b, c, visited)?;
                    content.expressions.push(expression);
                },
                ConnectorKind::Line if let Some(part) = triple_part(c) => parts.push((part, self.target(c, visited)?)),
                ConnectorKind::Line => {
                    let target = self.get_box(c.target())?;
                    match plain_text(target.title()).trim() {
                        EACH_OF | ONE_OF if is_operator(target) => {
                            content.expressions.push(self.group(target, Some(c), visited)?);
                        },
                        REIFIERS if is_operator(target) => {
                            let expression = self.arrow(b, c, visited)?;
                            content.expressions.push(expression);
                        },
                        _ => content.constraints.push(self.target(c, visited)?),
                    }
                },
            }
        }
        if !parts.is_empty() {
            self.add_parts(b, parts, &mut content)?;
        }
        Ok(content)
    }

    /// Adds the constraints of the lines `subject`, `predicate` and `object` to the triple term of
    /// the box.
    fn add_parts(&self, b: &DiagramBox, parts: Vec<(usize, ValueConstraint)>, content: &mut Content) -> Result<()> {
        let mut triple_terms = content.constraints.iter_mut().filter_map(|constraint| {
            let triple_term = match constraint {
                ValueConstraint::NodeKind(NodeKind::TripleTerm) => TripleTerm::default(),
                ValueConstraint::TripleTerm(triple_term) => (**triple_term).clone(),
                _ => return None,
            };
            Some((constraint, triple_term))
        });
        let (Some((constraint, mut triple_term)), None) = (triple_terms.next(), triple_terms.next()) else {
            return Err(self.error(
                b,
                "needs one triple term for the lines 'subject', 'predicate' and 'object'",
            ));
        };
        for (i, part) in parts {
            let old = [
                &mut triple_term.subject,
                &mut triple_term.predicate,
                &mut triple_term.object,
            ];
            for old in old.into_iter().skip(i).take(1) {
                *old = ValueConstraint::and([std::mem::take(old), part.clone()]);
            }
        }
        *constraint = triple_term.into();
        Ok(())
    }

    /// An arrow from a box is a property. If it has reifiers, it goes through the node `{| |}`.
    fn arrow(&self, b: &DiagramBox, c: &Connector, visited: &mut Visited) -> Result<TripleExpr> {
        let label = c.label().unwrap_or_default();
        let text = text_with_urls(label);
        let error = |error| Uml2CoShaMoError::Text {
            text: plain_text(label),
            title: plain_text(b.title()),
            error,
        };
        let mut parser = self.parser(&text);
        let path = parser.path().map_err(error)?;
        let triple = parser.reifiers(Property::default()).map_err(error)?;
        let constraints = parser.set_constraints().map_err(error)?;
        parser.end().map_err(error)?;
        let node = self.get_box(c.target())?;
        let property = if is_operator(node) && plain_text(node.title()).trim() == REIFIERS {
            if c.target_decoration().is_some() {
                return Err(self.error(node, "needs the cardinality on its arrow to the values"));
            }
            self.reified(node, visited)?
        } else {
            Property::new(self.target(c, visited)?, self.decoration(c)?)
        };
        let triple = ValueConstraint::and([property.triple().clone(), triple.triple().clone()]);
        let property = property.with_triple(triple).with_set_constraints(constraints);
        Ok(TripleExpr::Property(path, property))
    }

    /// The arrow from the node `{| |}` goes to the value, and each line goes to a reifier.
    fn reified(&self, b: &DiagramBox, visited: &mut Visited) -> Result<Property> {
        if !visited.insert(b.id()) {
            return Err(self.error(b, "is inside itself"));
        }
        let mut values = Vec::new();
        let mut blocks = Vec::new();
        for c in self.diagram.connectors().filter(|c| c.source() == b.id()) {
            let (constraint, cardinality) = (self.target(c, visited)?, self.decoration(c)?);
            if c.kind() == ConnectorKind::Association {
                values.push(Property::new(constraint, cardinality));
            } else {
                blocks.push(ReifierBlock {
                    reifier: constraint,
                    cardinality,
                });
            }
        }
        visited.remove(&b.id());
        match <[Property; 1]>::try_from(values) {
            Ok([property]) => Ok(property.with_reifiers(blocks)),
            Err(_) => Err(self.error(b, "needs one arrow to the values of the property")),
        }
    }

    fn decoration(&self, c: &Connector) -> Result<Cardinality> {
        let text = plain_text(c.target_decoration().unwrap_or_default());
        let mut parser = self.parser(&text);
        let cardinality = parser.cardinality();
        match parser.end() {
            Ok(()) => Ok(cardinality),
            Err(error) => Err(Uml2CoShaMoError::Text {
                title: plain_text(self.get_box(c.source())?.title()),
                text,
                error,
            }),
        }
    }

    /// The constraint of the box at the end of a connector.
    fn target(&self, c: &Connector, visited: &mut Visited) -> Result<ValueConstraint> {
        let b = self.get_box(c.target())?;
        if b.shape() == rudof_viz::Shape::Class {
            return Ok(ValueConstraint::Ref(self.label(b)?));
        }
        if !visited.insert(b.id()) {
            return Err(self.error(b, "is inside itself"));
        }
        let constraint = if is_operator(b) {
            let operands = self.diagram.connectors().filter(|c| c.source() == b.id());
            let operands = operands.map(|c| self.target(c, visited)).collect::<Result<Vec<_>>>()?;
            match plain_text(b.title()).trim() {
                AND => ValueConstraint::and_as_written(operands),
                OR => ValueConstraint::or(operands),
                NOT => match <[ValueConstraint; 1]>::try_from(operands) {
                    Ok([operand]) => operand.negate(),
                    Err(_) => return Err(self.error(b, "needs one connector to another box")),
                },
                _ => return Err(self.error(b, "is not a shape or an operator")),
            }
        } else {
            self.content(b, visited)?.into_constraint()
        };
        visited.remove(&b.id());
        Ok(constraint)
    }

    /// The members of `EACH OF` and `ONE OF`. `c` has the cardinality.
    fn group(&self, b: &DiagramBox, c: Option<&Connector>, visited: &mut Visited) -> Result<TripleExpr> {
        if !visited.insert(b.id()) {
            return Err(self.error(b, "is inside itself"));
        }
        let cardinality = c.map_or(Ok(Cardinality::ONE), |c| self.decoration(c))?;
        let mut members = Vec::new();
        for c in self.diagram.connectors().filter(|c| c.source() == b.id()) {
            let member = self.get_box(c.target())?;
            if is_operator(member) {
                members.push(self.group(member, Some(c), visited)?);
                continue;
            }
            let content = self.content(member, visited)?;
            let is_group = content.constraints.is_empty()
                && content.extends.is_empty()
                && !content.closed
                && !content.closed_non_asserted;
            if member.shape() == rudof_viz::Shape::Class || !is_group || !content.extra.is_empty() {
                return Err(self.error(b, "can only have boxes with properties"));
            }
            members.push(TripleExpr::each_of(content.expressions, Cardinality::ONE));
        }
        visited.remove(&b.id());
        match plain_text(b.title()).trim() {
            EACH_OF => Ok(TripleExpr::each_of(members, cardinality)),
            ONE_OF => Ok(TripleExpr::one_of(members, cardinality)),
            _ => Err(self.error(b, "cannot be in a group of properties")),
        }
    }

    fn read_line(&self, line: &str, content: &mut Content) -> Result<(), String> {
        let after = |keyword: &str| {
            let rest = line.strip_prefix(keyword)?;
            (rest.is_empty() || rest.starts_with(' ')).then_some(rest)
        };
        if line.is_empty() {
            return Ok(());
        }
        if after(CLOSED).is_some() || after(EXTRA).is_some() {
            let mut parser = self.parser(line);
            parser.flags(content)?;
            return parser.end();
        }
        if let Some(names) = after(TARGET_CLASS) {
            for name in names.split_whitespace() {
                content.target_classes.push(self.iri(name)?);
            }
            return Ok(());
        }
        let mut parser = self.parser(line);
        if let Ok(constraint) = parser.constraint()
            && parser.end().is_ok()
        {
            content.constraints.push(constraint);
            return Ok(());
        }
        let mut parser = self.parser(line);
        let expression = parser.triple_expr()?;
        parser.end()?;
        content.expressions.push(expression);
        Ok(())
    }

    fn iri(&self, name: &str) -> Result<IriS, String> {
        match Value::parse(name, self.prefixmap) {
            Ok(Value::Iri(iri)) => Ok(iri),
            Ok(_) => Err(format!("{name} is not an IRI")),
            Err(error) => Err(error.to_string()),
        }
    }

    fn parser<'t>(&'t self, text: &'t str) -> Parser<'t> {
        Parser {
            prefixmap: self.prefixmap,
            rest: text.trim_start(),
        }
    }
}

/// The position of the part of a triple term that a line is about.
fn triple_part(c: &Connector) -> Option<usize> {
    let label = plain_text(c.label()?);
    PARTS.iter().position(|part| *part == label.trim())
}

/// Whether a box is a title, without compartments of its own.
fn is_operator(b: &DiagramBox) -> bool {
    !b.shape().is_class()
}

/// Reads the texts of [`Texts`](super::text::Texts), with `<iri>` for each link.
struct Parser<'a> {
    prefixmap: &'a PrefixMap,
    /// It does not start with a space.
    rest: &'a str,
}

type Parsed<T> = Result<T, String>;

impl<'a> Parser<'a> {
    fn end(&self) -> Parsed<()> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(format!("unexpected '{}'", self.rest))
        }
    }

    fn skip(&mut self, bytes: usize) -> &'a str {
        let (skipped, rest) = self.rest.split_at(bytes);
        self.rest = rest.trim_start();
        skipped
    }

    /// Skips a symbol.
    fn accept(&mut self, symbol: &str) -> bool {
        let found = self.rest.starts_with(symbol);
        if found {
            self.skip(symbol.len());
        }
        found
    }

    /// Skips a word that ends with a space, a parenthesis or the end of the text.
    fn accept_word(&mut self, word: &str) -> bool {
        let rest = self.rest.strip_prefix(word);
        let found = rest.is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '(', ')']));
        found && self.accept(word)
    }

    /// `<iri>` or `prefix:local`. A closing parenthesis can be after it.
    fn name(&mut self) -> Parsed<&'a str> {
        let end = if self.rest.starts_with('<') {
            self.rest.find('>').map(|end| end + 1)
        } else {
            let mut depth = 0;
            let end = self.rest.find(|c: char| {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {},
                }
                c.is_whitespace() || c == '~' || depth < 0
            });
            Some(end.unwrap_or(self.rest.len()))
        };
        match end {
            Some(end) if end > 0 => Ok(self.skip(end)),
            _ => Err(format!("expected a name instead of '{}'", self.rest)),
        }
    }

    fn iri(&mut self) -> Parsed<IriS> {
        let name = self.name()?;
        match Value::parse(name, self.prefixmap) {
            Ok(Value::Iri(iri)) => Ok(iri),
            Ok(_) => Err(format!("{name} is not an IRI")),
            Err(error) => Err(error.to_string()),
        }
    }

    /// The words before the braces of a shape: `CLOSED ALL`, `EXTRA NONASSERTED ex:p` and
    /// `EXTENDS @ex:S`.
    fn flags(&mut self, content: &mut Content) -> Parsed<()> {
        loop {
            if self.accept_word(CLOSED) {
                let all = self.accept_word("ALL");
                let non_asserted = all || self.accept_word(NON_ASSERTED);
                content.closed |= all || !non_asserted;
                content.closed_non_asserted |= non_asserted;
            } else if self.accept_word(EXTRA) {
                let non_asserted = self.accept_word(NON_ASSERTED);
                let is_end = |rest: &str| {
                    let next = rest.split_whitespace().next();
                    next.is_none_or(|word| [CLOSED, EXTRA, EXTENDS].contains(&word) || word.starts_with('{'))
                };
                while !is_end(self.rest) {
                    let predicate = self.iri()?;
                    content.extra.push(if non_asserted {
                        Path::NonAsserted(NonAsserted::Predicate(predicate))
                    } else {
                        predicate.into()
                    });
                }
            } else if self.accept_word(EXTENDS) {
                if !self.accept("@") {
                    return Err(format!("expected '@' instead of '{}'", self.rest));
                }
                content.extends.push(self.label()?);
            } else {
                return Ok(());
            }
        }
    }

    /// The name of a shape, after `@`.
    fn label(&mut self) -> Parsed<ShapeLabel> {
        let name = self.name()?;
        match name.strip_prefix("_:") {
            Some(id) => Ok(ShapeLabel::BNode(id.to_owned())),
            None => match Value::parse(name, self.prefixmap) {
                Ok(Value::Iri(iri)) => Ok(ShapeLabel::Iri(iri)),
                _ => Err(format!("{name} is not the name of a shape")),
            },
        }
    }

    fn path(&mut self) -> Parsed<Path> {
        if self.accept_word(NON_ASSERTED) {
            let path = if self.accept("!(") {
                let end = self.rest.find(')').ok_or("a list of predicates without its last ')'")?;
                let predicates = self.skip(end).split('|').map(str::trim).filter(|name| !name.is_empty());
                let predicates = predicates.map(|name| match Value::parse(name, self.prefixmap) {
                    Ok(Value::Iri(iri)) => Ok(iri),
                    _ => Err(format!("{name} is not an IRI")),
                });
                let predicates = predicates.collect::<Parsed<_>>()?;
                self.accept(")");
                NonAsserted::Except(predicates)
            } else if self.accept("^") {
                NonAsserted::Inverse(self.iri()?)
            } else {
                NonAsserted::Predicate(self.iri()?)
            };
            return Ok(Path::NonAsserted(path));
        }
        let end = self.rest.find(char::is_whitespace).unwrap_or(self.rest.len());
        let path = self.skip(end);
        Path::parse(path, self.prefixmap).map_err(|error| error.to_string())
    }

    fn number(&mut self) -> Option<u32> {
        let end = self.rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(self.rest.len());
        let number = self.rest[..end].parse().ok()?;
        self.rest = &self.rest[end..];
        Some(number)
    }

    /// `?`, `*`, `+`, `{2}`, `2-5` or `2-*`. The default is one.
    fn cardinality(&mut self) -> Cardinality {
        let start = self.rest;
        let braces = self.accept("{");
        if !braces {
            for (symbol, cardinality) in [
                ("*", Cardinality::ANY),
                ("+", Cardinality::new(1, None)),
                ("?", Cardinality::new(0, Some(1))),
            ] {
                if self.accept(symbol) {
                    return cardinality;
                }
            }
        }
        let mut read = || {
            let min = self.number()?;
            let max = if ["-", "..", ","].iter().any(|separator| self.accept(separator)) {
                if self.accept("*") { None } else { Some(self.number()?) }
            } else {
                Some(min)
            };
            let is_valid = !braces || self.accept("}");
            self.rest = self.rest.trim_start();
            is_valid.then(|| Cardinality::new(min, max))
        };
        read().unwrap_or_else(|| {
            self.rest = start;
            Cardinality::ONE
        })
    }

    fn set_constraints(&mut self) -> Parsed<Vec<SetConstraint>> {
        let mut constraints = Vec::new();
        loop {
            if self.accept_word("uniqueLang") {
                constraints.push(SetConstraint::UniqueLang);
                continue;
            }
            if self.accept("subsetOf=") {
                constraints.push(SetConstraint::SubsetOf(self.path()?));
                continue;
            }
            let predicates: [(&str, fn(IriS) -> SetConstraint); 4] = [
                ("equals=", SetConstraint::Equals),
                ("disjoint=", SetConstraint::Disjoint),
                ("lessThan=", SetConstraint::LessThan),
                ("lessThanOrEquals=", SetConstraint::LessThanOrEquals),
            ];
            let found = predicates.into_iter().find(|(name, _)| self.accept(name));
            let Some((_, constraint)) = found else {
                return Ok(constraints);
            };
            constraints.push(constraint(self.iri()?));
        }
    }

    /// A property, or a group such as `( ex:p . | ex:q IRI ) *`.
    fn triple_expr(&mut self) -> Parsed<TripleExpr> {
        if !self.rest.starts_with("( ") {
            let path = self.path()?;
            // Without a constraint, it can have any value
            let is_end = self.rest.is_empty() || [";", "|", ")"].iter().any(|end| self.rest.starts_with(end));
            let value = if is_end {
                ValueConstraint::Any
            } else {
                self.constraint()?
            };
            let cardinality = self.cardinality();
            let property = self.reifiers(Property::new(value, cardinality))?;
            let property = property.with_set_constraints(self.set_constraints()?);
            return Ok(TripleExpr::Property(path, property));
        }
        self.accept("(");
        let mut members = Vec::new();
        let mut separator = None;
        while !self.accept(")") {
            if !members.is_empty() {
                let found = [";", "|"].into_iter().find(|symbol| self.accept(symbol));
                if found.is_none() || separator.is_some_and(|separator| Some(separator) != found) {
                    return Err(format!("expected ')' instead of '{}'", self.rest));
                }
                separator = found;
            }
            members.push(self.triple_expr()?);
        }
        let cardinality = self.cardinality();
        Ok(match separator {
            Some("|") => TripleExpr::one_of(members, cardinality),
            _ => TripleExpr::each_of(members, cardinality),
        })
    }

    /// The blocks `{| ex:source IRI |} +`, or `WITH` and a constraint on the triple terms.
    fn reifiers(&mut self, property: Property) -> Parsed<Property> {
        if self.accept_word(WITH) {
            return Ok(property.with_triple(self.operand()?));
        }
        let mut blocks = Vec::new();
        while self.accept("{|") {
            let start = self.rest;
            // It can be a constraint, or the members of a shape
            let reifier = match self.constraint() {
                Ok(constraint) if self.accept("|}") => constraint,
                _ => {
                    self.rest = start;
                    let mut content = Content::default();
                    self.members("|}", &mut content)?;
                    content.into_constraint()
                },
            };
            blocks.push(ReifierBlock {
                reifier,
                cardinality: self.cardinality(),
            });
        }
        Ok(property.with_reifiers(blocks))
    }

    /// The triple expressions of a shape, until `end`.
    fn members(&mut self, end: &str, content: &mut Content) -> Parsed<()> {
        while !self.accept(end) {
            if !content.expressions.is_empty() && !self.accept(";") {
                return Err(format!("expected '{end}' instead of '{}'", self.rest));
            }
            content.expressions.push(self.triple_expr()?);
        }
        Ok(())
    }

    /// `S P O )>>`
    fn triple_term(&mut self, asserted: Option<bool>) -> Parsed<ValueConstraint> {
        let subject = self.operand()?;
        let predicate = if self.accept_word(".") {
            ValueConstraint::Any
        } else if self.rest.starts_with(['[', '(']) {
            self.operand()?
        } else {
            ValueConstraint::Values([Value::Iri(self.iri()?)].into_iter().collect())
        };
        let object = self.operand()?;
        if !self.accept(")>>") {
            return Err(format!("expected ')>>' instead of '{}'", self.rest));
        }
        Ok(ValueConstraint::from(TripleTerm {
            subject,
            predicate,
            object,
            asserted,
        }))
    }

    /// `ex:s ex:p ex:o )>>`
    fn triple_value(&mut self) -> Parsed<Value> {
        let (subject, predicate, object) = (self.iri()?, self.iri()?, self.value()?);
        if !self.accept(")>>") {
            return Err(format!("expected ')>>' instead of '{}'", self.rest));
        }
        Ok(Value::from(TripleValue {
            subject,
            predicate,
            object,
        }))
    }

    fn value(&mut self) -> Parsed<Value> {
        if self.accept("<<(") {
            return self.triple_value();
        }
        if self.rest.starts_with('"') {
            return self.literal();
        }
        let name = self.name()?;
        Value::parse(name, self.prefixmap).map_err(|error| error.to_string())
    }

    fn constraint(&mut self) -> Parsed<ValueConstraint> {
        let mut alternatives = Vec::new();
        loop {
            let mut conjuncts = vec![self.operand()?];
            while self.accept_word(AND) {
                conjuncts.push(self.operand()?);
            }
            alternatives.push(ValueConstraint::and(conjuncts));
            if !self.accept_word(OR) {
                break;
            }
        }
        Ok(match <[ValueConstraint; 1]>::try_from(alternatives) {
            Ok([constraint]) => constraint,
            Err(alternatives) => ValueConstraint::or(alternatives),
        })
    }

    fn operand(&mut self) -> Parsed<ValueConstraint> {
        if self.accept_word(NOT) {
            return Ok(self.operand()?.negate());
        }
        let is_shape = self.rest.starts_with("{ ")
            || [CLOSED, EXTRA, EXTENDS]
                .into_iter()
                .any(|word| self.rest.strip_prefix(word).is_some_and(|rest| rest.starts_with(' ')));
        if is_shape {
            let mut content = Content::default();
            self.flags(&mut content)?;
            if !self.accept("{") {
                return Err(format!("expected '{{' instead of '{}'", self.rest));
            }
            self.members("}", &mut content)?;
            return Ok(content.into_constraint());
        }
        for (word, asserted) in [("", None), (ASSERTED, Some(true)), (NON_ASSERTED, Some(false))] {
            let rest = self.rest.strip_prefix(word).unwrap_or_default().trim_start();
            if rest.starts_with("<<(") {
                self.rest = rest;
                self.accept("<<(");
                return self.triple_term(asserted);
            }
        }
        if self.accept("(") {
            let constraint = self.constraint()?;
            return if self.accept(")") {
                Ok(constraint)
            } else {
                Err(format!("expected ')' instead of '{}'", self.rest))
            };
        }
        if self.accept_word(".") {
            return Ok(ValueConstraint::Any);
        }
        if self.accept("[") {
            return self.values();
        }
        if self.accept("@") {
            return Ok(ValueConstraint::Ref(self.label()?));
        }
        if self.accept_word("a") {
            return Ok(ValueConstraint::Class(self.iri()?));
        }
        if let Some(kind) = NODE_KINDS.into_iter().find(|kind| self.accept_word(kind_name(*kind))) {
            return Ok(ValueConstraint::NodeKind(kind));
        }
        let mut facets = Vec::new();
        while self.facet(&mut facets)? {}
        if !facets.is_empty() {
            return Ok(ValueConstraint::and(facets.into_iter().map(ValueConstraint::Facet)));
        }
        Ok(ValueConstraint::Datatype(self.iri()?))
    }

    /// The values of a set, after its `[`.
    fn values(&mut self) -> Parsed<ValueConstraint> {
        let mut values = Vec::new();
        let mut alternatives = Vec::new();
        while !self.accept("]") {
            if self.accept("@") {
                let name = self.name()?;
                if let Some(direction) = name.strip_prefix("--") {
                    let direction = direction.parse().map_err(|error| format!("{error}"))?;
                    alternatives.push(ValueConstraint::Direction(direction));
                    continue;
                }
                let (name, direction) = match name.split_once("--") {
                    Some((name, direction)) => (name, Some(direction)),
                    None => (name, None),
                };
                let lang = Lang::new(name).map_err(|error| error.to_string())?;
                if let Some(direction) = direction {
                    let direction = direction.parse().map_err(|error| format!("{error}"))?;
                    let both = [ValueConstraint::Language(lang), ValueConstraint::Direction(direction)];
                    alternatives.push(ValueConstraint::and(both));
                    continue;
                }
                alternatives.push(if self.accept("~") {
                    ValueConstraint::Stem(Stem::Language(lang))
                } else {
                    ValueConstraint::Language(lang)
                });
                continue;
            }
            let value = self.value()?;
            if !self.accept("~") {
                values.push(value);
                continue;
            }
            alternatives.push(ValueConstraint::Stem(match value {
                Value::Iri(iri) => Stem::Iri(iri),
                Value::Literal(literal) => Stem::Literal(literal.lexical_form().to_owned()),
                Value::TripleTerm(_) => return Err("a triple term cannot be a stem".to_owned()),
            }));
        }
        if alternatives.is_empty() {
            return Ok(ValueConstraint::and([ValueConstraint::Values(
                values.into_iter().collect(),
            )]));
        }
        if !values.is_empty() {
            alternatives.push(ValueConstraint::Values(values.into_iter().collect()));
        }
        Ok(ValueConstraint::or(alternatives))
    }

    /// A literal between quotes, with its language or its datatype.
    fn literal(&mut self) -> Parsed<Value> {
        let mut escaped = false;
        let end = self.rest.char_indices().skip(1).find(|(_, c)| {
            let is_end = *c == '"' && !escaped;
            escaped = *c == '\\' && !escaped;
            is_end
        });
        let (end, _) = end.ok_or("a literal without its last quote")?;
        let after = &self.rest[end + 1..];
        let suffix = if let Some(datatype) = after.strip_prefix("^^<") {
            datatype.find('>').map_or(after.len(), |end| end + 4)
        } else {
            let stop = |c: char| c.is_whitespace() || matches!(c, '~' | ')');
            after.find(stop).unwrap_or(after.len())
        };
        let literal = self.skip(end + 1 + suffix);
        Value::parse(literal, self.prefixmap).map_err(|error| error.to_string())
    }

    /// Reads a facet if there is one.
    fn facet(&mut self, facets: &mut Vec<Facet>) -> Parsed<bool> {
        // The spaces after the first slash are a part of the pattern
        if let Some(rest) = self.rest.strip_prefix("pattern=/") {
            self.rest = rest;
            facets.push(self.pattern()?);
            return Ok(true);
        }
        if self.accept("length=") {
            let n = self.number().ok_or("expected a number")?;
            self.rest = self.rest.trim_start();
            facets.extend([Facet::MinLength(n), Facet::MaxLength(n)]);
            return Ok(true);
        }
        let lengths: [(&str, fn(u32) -> Facet); 4] = [
            ("minLength=", Facet::MinLength),
            ("maxLength=", Facet::MaxLength),
            ("totalDigits=", Facet::TotalDigits),
            ("fractionDigits=", Facet::FractionDigits),
        ];
        if let Some((_, facet)) = lengths.into_iter().find(|(name, _)| self.accept(name)) {
            facets.push(facet(self.number().ok_or("expected a number")?));
            self.rest = self.rest.trim_start();
            return Ok(true);
        }
        let bounds: [(&str, fn(Bound) -> Facet); 4] = [
            ("minInclusive=", Facet::MinInclusive),
            ("minExclusive=", Facet::MinExclusive),
            ("maxInclusive=", Facet::MaxInclusive),
            ("maxExclusive=", Facet::MaxExclusive),
        ];
        let Some((_, facet)) = bounds.into_iter().find(|(name, _)| self.accept(name)) else {
            return Ok(false);
        };
        let value = if self.rest.starts_with('"') {
            self.literal()?
        } else {
            let name = self.name()?;
            Value::parse(name, self.prefixmap).map_err(|error| error.to_string())?
        };
        match value {
            Value::Literal(literal) => facets.push(facet(Bound::new(literal))),
            other => return Err(format!("{other} is not a literal")),
        }
        Ok(true)
    }

    /// `regex/flags`, with `\/` for each `/` of the regular expression.
    fn pattern(&mut self) -> Parsed<Facet> {
        let mut regex = String::new();
        let mut chars = self.rest.char_indices();
        let end = loop {
            match chars.next().ok_or("a pattern without its last /")? {
                (i, '/') => break i,
                (_, '\\') => match chars.next() {
                    Some((_, '/')) => regex.push('/'),
                    other => {
                        regex.push('\\');
                        regex.extend(other.map(|(_, c)| c));
                    },
                },
                (_, c) => regex.push(c),
            }
        };
        self.rest = &self.rest[end + 1..];
        let end = self.rest.find(|c: char| !c.is_ascii_alphabetic());
        let flags = self.skip(end.unwrap_or(self.rest.len()));
        let pattern = Pattern::new(&regex, flags).map_err(|error| error.to_string())?;
        Ok(Facet::Pattern(pattern))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(body: &str) -> Result<CoShaMo, Box<dyn std::error::Error>> {
        let source = format!("' prefix ex: <http://e.org/>\n{body}");
        Ok(Uml2CoShaMo::new().convert(&rudof_viz::read_plantuml(&source)?)?)
    }

    #[test]
    fn a_diagram_can_be_written_by_hand() {
        let coshamo = read("class ex:S {\nex:p .\nex:q [ 1 2 ] 0..3\n( ex:a ; ex:b IRI ) 2..*\n}");
        let expected = "
prefixes: { ex: http://e.org/ }
shapes:
  ex:S:
    properties: { ex:p: {}, ex:q: { values: [1, 2], card: 0..3 } }
    expressions: [{ ex:a: {}, ex:b: { nodeKind: IRI }, card: 2..* }]
";
        assert_eq!(
            coshamo.unwrap().shapes(),
            CoShaMo::from_yaml(expected).unwrap().shapes()
        );
    }

    #[test]
    fn the_features_of_rdf_1_2_can_be_written_by_hand() {
        let body = "class ex:S {\nCLOSED ALL\nEXTRA ex:p NONASSERTED\n}";
        assert!(read(body).is_err());
        let coshamo = read(
            "class ex:S {
CLOSED ALL
ex:knows IRI * {| ex:source IRI ; ex:date . ? |} + {| IRI |} ?
NONASSERTED ex:says <<( IRI ex:p . )>>
NONASSERTED ^ex:q ASSERTED <<( @ex:S [ ex:a ex:b ] TRIPLE )>>
ex:v [ <<( ex:a ex:p \"b\" )>> ] WITH ( IRI OR { ex:r CLOSED NONASSERTED { ex:s . } } )
}",
        );
        let expected = "
prefixes: { ex: http://e.org/ }
shapes:
  ex:S:
    closed: all
    properties:
      ex:knows:
        nodeKind: IRI
        card: 0..*
        reifiers:
          - { shape: { properties: { ex:source: { nodeKind: IRI }, ex:date: { card: 0..1 } } }, card: 1..* }
          - { nodeKind: IRI, card: 0..1 }
      nonAsserted ex:says: { tripleTerm: { subject: { nodeKind: IRI }, predicate: ex:p } }
      nonAsserted ^ex:q:
        tripleTerm:
          asserted: true
          subject: { shape: ex:S }
          predicate: [ex:a, ex:b]
          object: { nodeKind: TripleTerm }
      ex:v:
        values: ['<<( ex:a ex:p \"b\" )>>']
        triple:
          or:
            - { nodeKind: IRI }
            - { shape: { properties: { ex:r: { shape: { closed: nonAsserted, properties: { ex:s: {} } } } } } }
";
        assert_eq!(
            coshamo.unwrap().to_yaml(),
            CoShaMo::from_yaml(expected).unwrap().to_yaml()
        );
    }

    #[test]
    fn errors_have_the_box_and_the_text() {
        for (diagram, expected) in [
            (
                "class \"ex:S\" {\nex:p [ 1\n}",
                "Cannot read 'ex:p [ 1' in the box 'ex:S'",
            ),
            ("class \"ex:S\" {\nex:p IRI OR\n}", "expected a name"),
            ("class \"ex:S\" {\nno:p IRI\n}", "unknown prefix no"),
            ("class \"ex:S\" {\nex:p pattern=/a\n}", "without its last /"),
            ("class \"ex:S\" {\nex:p \"a\n}", "ex:p"),
            ("class S", "needs the name of a shape as its title"),
            (
                "class \"ex:S\" as s\ncloud \"XOR\" as x\ns -- x",
                "'XOR' is not a shape or an operator",
            ),
            (
                "class \"ex:S\" as s\nhexagon \"NOT\" as x\ns -- x",
                "'NOT' needs one connector",
            ),
            (
                "class \"ex:S\" as s\nhexagon \"AND\" as x\ns -- x\nx -- x",
                "'AND' is inside itself",
            ),
            (
                "class \"ex:S\" as s\nclass \"ex:T\" as t\ns --> \"many\" t : ex:p",
                "unexpected 'many'",
            ),
            ("class \"ex:S\" as s\nclass \"ex:T\" as t\ns --> t", "Cannot read ''"),
            (
                "class \"ex:S\" as s\nusecase \"{| |}\" as r\ns -- r : ex:p\nr -- s",
                "'{| |}' needs one arrow to the values",
            ),
            (
                "class \"ex:S\" as s\nusecase \"{| |}\" as r\ns -- \"*\" r : ex:p\nr --> s",
                "'{| |}' needs the cardinality on its arrow",
            ),
            (
                "class \"ex:S\" as s\ns -- s : subject",
                "'ex:S' needs one triple term for the lines",
            ),
            ("class \"ex:S\" as s\nclass \"ex:S\" as t", "defined twice"),
        ] {
            let error = read(diagram).unwrap_err().to_string();
            assert!(error.contains(expected), "{diagram}\n{error}");
        }
    }
}
