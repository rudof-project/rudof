use crate::ast::{
    Aggregate, AggregateAssignment, DataBlock, Expression, Function, Rule, RuleElement, RuleSet, TermPattern,
    TriplePattern, Var,
};
use crate::compact::grammar_structs::*;
use crate::compact::rl_grammar::{end_of_input, nom_error, statement};
use crate::compact::{ParseError, Span};
use crate::term::{Literal, Term};
use crate::vocab::{RDF_FIRST, RDF_NIL, RDF_REIFIES, RDF_REST, RDF_TYPE};
use rudof_iri::IriS;
use std::collections::HashMap;
use std::path::Path as FsPath;

type Result<A> = std::result::Result<A, ParseError>;

/// Parser for SPARQL-RL rule sets.
///
/// It reads the statements of a rule set one by one. `PREFIX` and `BASE`
/// declarations apply to the statements after them.
pub struct RuleSetParser {
    base: Option<String>,
    prefixes: HashMap<String, String>,
    /// A counter for the blank nodes of the shorthand forms.
    fresh: usize,
}

impl RuleSetParser {
    /// Parses a rule set. `base` resolves relative IRIs until a `BASE`
    /// declaration replaces it.
    pub fn parse(src: &str, base: Option<&str>) -> Result<RuleSet> {
        let mut parser = RuleSetParser {
            base: base.map(str::to_owned),
            prefixes: HashMap::new(),
            fresh: 0,
        };
        let mut rule_set = RuleSet::new();
        rule_set.base = parser.base.clone();
        let mut input = Span::new(src);
        loop {
            let (rest, at_end) = end_of_input(input).map_err(nom_error)?;
            if at_end {
                break;
            }
            let (next, stmt) = statement(rest).map_err(nom_error)?;
            parser
                .add_statement(stmt, &mut rule_set)
                .map_err(|e| ParseError::from(e.at(rest)))?;
            input = next;
        }
        Ok(rule_set)
    }

    /// Parses a rule set from a file.
    pub fn parse_path(path: &FsPath, base: Option<&str>) -> Result<RuleSet> {
        let src = std::fs::read_to_string(path).map_err(|err| ParseError::Io {
            path: path.display().to_string(),
            err,
        })?;
        Self::parse(&src, base)
    }

    fn add_statement(&mut self, stmt: RlStatement, rule_set: &mut RuleSet) -> Result<()> {
        match stmt {
            RlStatement::Base(iri) => {
                let iri = self.resolve_relative(&iri)?;
                rule_set.base = Some(iri.clone());
                self.base = Some(iri);
            },
            RlStatement::Prefix { alias, iri } => {
                let iri = self.resolve_relative(&iri)?;
                rule_set.prefixmap.add_prefix(&alias, IriS::new_unchecked(&iri));
                self.prefixes.insert(alias, iri);
            },
            RlStatement::Version(v) => rule_set.versions.push(v),
            RlStatement::Imports(iri) => {
                let iri = self.resolve(&iri)?;
                rule_set.imports.push(iri);
            },
            RlStatement::Rule(r) => {
                let rule = self.rule(r)?;
                rule_set.rules.push(rule);
            },
            RlStatement::Data(triples) => {
                let mut expander = Expander::new(self);
                for t in &triples {
                    expander.triples_same_subject(t)?;
                }
                let triples = expander.out;
                rule_set.data.push(DataBlock { triples });
            },
        }
        Ok(())
    }

    fn rule(&mut self, r: RuleSyntax) -> Result<Rule> {
        let id = r.id.as_ref().map(|i| self.resolve(i)).transpose()?;
        let mut expander = Expander::new(self);
        for t in &r.head {
            expander.triples_same_subject(t)?;
        }
        let head = expander.out;
        let body = self.body(&r.body)?;
        Ok(Rule {
            id,
            head,
            body,
            ground: r.ground,
        })
    }

    fn body(&mut self, elements: &[BodyElement]) -> Result<Vec<RuleElement>> {
        let mut out = Vec::new();
        for element in elements {
            match element {
                BodyElement::Triples(triples) => {
                    let mut expander = Expander::new(self);
                    for t in triples {
                        expander.triples_same_subject(t)?;
                    }
                    out.extend(expander.out.into_iter().map(RuleElement::Triple));
                },
                BodyElement::Filter(e) => out.push(RuleElement::Filter(self.expression(e)?)),
                BodyElement::Not { ground, inner } => out.push(RuleElement::Negation {
                    ground: *ground,
                    inner: self.body(inner)?,
                }),
                BodyElement::Set { var, expr } => out.push(RuleElement::Assignment {
                    var: Var::new(var),
                    expr: self.expression(expr)?,
                }),
                BodyElement::Group {
                    keys,
                    pattern,
                    aggregations,
                } => out.push(RuleElement::Group {
                    keys: keys.iter().map(Var::new).collect(),
                    pattern: self.body(pattern)?,
                    aggregations: aggregations
                        .iter()
                        .map(|a| AggregateAssignment {
                            var: Var::new(&a.var),
                            aggregate: Aggregate {
                                function: a.function,
                                distinct: a.distinct,
                                argument: a.argument.as_ref().map(Var::new),
                            },
                        })
                        .collect(),
                }),
            }
        }
        Ok(out)
    }

    fn expression(&self, e: &ExprSyntax) -> Result<Expression<Var>> {
        let boxed = |e: &ExprSyntax| self.expression(e).map(Box::new);
        Ok(match e {
            ExprSyntax::Var(v) => Expression::Var(Var::new(v)),
            ExprSyntax::Iri(i) => Expression::Constant(Term::Iri(self.resolve(i)?)),
            ExprSyntax::Literal(l) => Expression::Constant(Term::Literal(self.literal(l)?)),
            ExprSyntax::Binary(op, x, y) => {
                let (x, y) = (boxed(x)?, boxed(y)?);
                match op {
                    BinaryOp::Or => Expression::Or(x, y),
                    BinaryOp::And => Expression::And(x, y),
                    BinaryOp::Equal => Expression::Equal(x, y),
                    BinaryOp::NotEqual => Expression::NotEqual(x, y),
                    BinaryOp::Less => Expression::Less(x, y),
                    BinaryOp::Greater => Expression::Greater(x, y),
                    BinaryOp::LessOrEqual => Expression::LessOrEqual(x, y),
                    BinaryOp::GreaterOrEqual => Expression::GreaterOrEqual(x, y),
                    BinaryOp::Add => Expression::Add(x, y),
                    BinaryOp::Subtract => Expression::Subtract(x, y),
                    BinaryOp::Multiply => Expression::Multiply(x, y),
                    BinaryOp::Divide => Expression::Divide(x, y),
                }
            },
            ExprSyntax::Unary(op, x) => {
                let x = boxed(x)?;
                match op {
                    UnaryOp::Not => Expression::Not(x),
                    UnaryOp::Plus => Expression::UnaryPlus(x),
                    UnaryOp::Minus => Expression::UnaryMinus(x),
                }
            },
            ExprSyntax::In { expr, list, negated } => {
                let list = list.iter().map(|e| self.expression(e)).collect::<Result<_>>()?;
                if *negated {
                    Expression::NotIn(boxed(expr)?, list)
                } else {
                    Expression::In(boxed(expr)?, list)
                }
            },
            ExprSyntax::Call(f, args) => {
                let args = args.iter().map(|e| self.expression(e)).collect::<Result<_>>()?;
                let f = match f {
                    FunctionSyntax::Builtin(f) => Function::Builtin(*f),
                    FunctionSyntax::Iri(i) => Function::Iri(self.resolve(i)?),
                };
                Expression::Call(f, args)
            },
            ExprSyntax::TripleTerm(s, p, o) => Expression::Triple(boxed(s)?, boxed(p)?, boxed(o)?),
        })
    }

    fn literal(&self, l: &LiteralSyntax) -> Result<Literal> {
        Ok(match l {
            LiteralSyntax::Simple(s) => Literal::string(s.clone()),
            LiteralSyntax::Lang {
                lexical,
                lang,
                direction,
            } => Literal::lang_string(lexical.clone(), lang, *direction),
            LiteralSyntax::Typed { lexical, datatype } => Literal::typed(lexical.clone(), self.resolve(datatype)?),
            LiteralSyntax::Builtin { lexical, datatype } => Literal::typed(lexical.clone(), *datatype),
        })
    }

    /// Resolves an IRI reference against the base IRI.
    fn resolve_relative(&self, iri: &str) -> Result<String> {
        if let Ok(absolute) = IriS::new(iri) {
            return Ok(absolute.as_str().to_owned());
        }
        match &self.base {
            Some(base) => IriS::new_unchecked(base)
                .resolve_str(iri)
                .map(|i| i.as_str().to_owned())
                .map_err(|e| ParseError::InvalidIri {
                    iri: iri.to_owned(),
                    msg: e.to_string(),
                }),
            None => Ok(iri.to_owned()),
        }
    }

    fn resolve(&self, iri: &IriRef) -> Result<String> {
        match iri {
            IriRef::Iri(i) => self.resolve_relative(i),
            IriRef::Prefixed { prefix, local } => match self.prefixes.get(prefix) {
                Some(ns) => Ok(format!("{ns}{local}")),
                None => Err(ParseError::UndeclaredPrefix { prefix: prefix.clone() }),
            },
        }
    }

    fn fresh_blank_node(&mut self) -> TermPattern {
        self.fresh += 1;
        // `%` is not allowed in blank node labels, so these never clash with the written ones.
        TermPattern::BlankNode(format!("%{}", self.fresh))
    }
}

/// Expands the triples syntax into triple patterns.
struct Expander<'p> {
    parser: &'p mut RuleSetParser,
    out: Vec<TriplePattern>,
}

impl<'p> Expander<'p> {
    fn new(parser: &'p mut RuleSetParser) -> Self {
        Expander {
            parser,
            out: Vec::new(),
        }
    }

    fn emit(&mut self, s: TermPattern, p: TermPattern, o: TermPattern) {
        self.out.push(TriplePattern::new(s, p, o));
    }

    fn triples_same_subject(&mut self, t: &TriplesSameSubject) -> Result<()> {
        let subject = self.node(&t.subject)?;
        self.properties(&subject, &t.properties)
    }

    fn properties(&mut self, subject: &TermPattern, properties: &[Property]) -> Result<()> {
        for property in properties {
            for object in &property.objects {
                let o = self.node(&object.node)?;
                self.verb_triple(subject.clone(), &property.verb, o.clone())?;
                self.annotations(subject, &property.verb, &o, &object.annotations)?;
            }
        }
        Ok(())
    }

    fn annotations(
        &mut self,
        subject: &TermPattern,
        verb: &Verb,
        object: &TermPattern,
        annotations: &[Annotation],
    ) -> Result<()> {
        if annotations.is_empty() {
            return Ok(());
        }
        let predicate = self.simple_verb(verb)?;
        let reified = TermPattern::Triple(Box::new(TriplePattern::new(subject.clone(), predicate, object.clone())));
        let mut last_reifier = None;
        for annotation in annotations {
            match annotation {
                Annotation::Reifier(id) => {
                    let r = match id {
                        Some(id) => self.node(id)?,
                        None => self.parser.fresh_blank_node(),
                    };
                    self.emit(r.clone(), TermPattern::iri(RDF_REIFIES), reified.clone());
                    last_reifier = Some(r);
                },
                Annotation::Block(properties) => {
                    let r = if let Some(r) = last_reifier.take() {
                        r
                    } else {
                        let r = self.parser.fresh_blank_node();
                        self.emit(r.clone(), TermPattern::iri(RDF_REIFIES), reified.clone());
                        r
                    };
                    self.properties(&r, properties)?;
                },
            }
        }
        Ok(())
    }

    /// The predicate of a verb that is not a path.
    fn simple_verb(&mut self, verb: &Verb) -> Result<TermPattern> {
        match verb {
            Verb::Var(v) => Ok(TermPattern::var(v)),
            Verb::Path(Path::Type) => Ok(TermPattern::iri(RDF_TYPE)),
            Verb::Path(Path::Iri(i)) => Ok(TermPattern::Iri(self.parser.resolve(i)?)),
            Verb::Path(_) => Err(ParseError::NotAllowed(
                "A property path with a reifier or an annotation".to_owned(),
            )),
        }
    }

    fn verb_triple(&mut self, s: TermPattern, verb: &Verb, o: TermPattern) -> Result<()> {
        match verb {
            Verb::Var(v) => {
                self.emit(s, TermPattern::var(v), o);
                Ok(())
            },
            Verb::Path(path) => self.path_triples(s, path, o),
        }
    }

    fn path_triples(&mut self, s: TermPattern, path: &Path, o: TermPattern) -> Result<()> {
        match path {
            Path::Type => self.emit(s, TermPattern::iri(RDF_TYPE), o),
            Path::Iri(i) => {
                let p = TermPattern::Iri(self.parser.resolve(i)?);
                self.emit(s, p, o)
            },
            Path::Inverse(p) => self.path_triples(o, p, s)?,
            Path::Sequence(steps) => {
                let mut current = s;
                for (n, step) in steps.iter().enumerate() {
                    let next = if n + 1 == steps.len() {
                        o.clone()
                    } else {
                        self.parser.fresh_blank_node()
                    };
                    self.path_triples(current, step, next.clone())?;
                    current = next;
                }
            },
        }
        Ok(())
    }

    fn node(&mut self, node: &Node) -> Result<TermPattern> {
        Ok(match node {
            Node::Var(v) => TermPattern::var(v),
            Node::Iri(i) => TermPattern::Iri(self.parser.resolve(i)?),
            Node::Label(label) => TermPattern::BlankNode(label.clone()),
            Node::Anon => self.parser.fresh_blank_node(),
            Node::Literal(l) => TermPattern::Literal(self.parser.literal(l)?),
            Node::Nil => TermPattern::iri(RDF_NIL),
            Node::TripleTerm(s, v, o) => {
                let s = self.node(s)?;
                let p = self.simple_verb(v)?;
                let o = self.node(o)?;
                TermPattern::Triple(Box::new(TriplePattern::new(s, p, o)))
            },
            Node::ReifiedTriple {
                subject,
                verb,
                object,
                reifier,
            } => {
                let s = self.node(subject)?;
                let p = self.simple_verb(verb)?;
                let o = self.node(object)?;
                let r = match reifier {
                    Some(Some(id)) => self.node(id)?,
                    _ => self.parser.fresh_blank_node(),
                };
                let reified = TermPattern::Triple(Box::new(TriplePattern::new(s, p, o)));
                self.emit(r.clone(), TermPattern::iri(RDF_REIFIES), reified);
                r
            },
            Node::Collection(items) => {
                let nodes: Vec<TermPattern> = (0..items.len()).map(|_| self.parser.fresh_blank_node()).collect();
                for (n, item) in items.iter().enumerate() {
                    let value = self.node(item)?;
                    self.emit(nodes[n].clone(), TermPattern::iri(RDF_FIRST), value);
                    let rest = nodes.get(n + 1).cloned().unwrap_or(TermPattern::iri(RDF_NIL));
                    self.emit(nodes[n].clone(), TermPattern::iri(RDF_REST), rest);
                }
                nodes[0].clone()
            },
            Node::BlankNodePropertyList(properties) => {
                let b = self.parser.fresh_blank_node();
                self.properties(&b, properties)?;
                b
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> RuleSet {
        RuleSetParser::parse(src, Some("http://base/")).unwrap()
    }

    #[test]
    fn prefixes_apply_to_later_statements() {
        let rs =
            parse("PREFIX : <http://a/> RULE {} WHERE { :s :p ?o } PREFIX : <http://b/> RULE {} WHERE { :s :p ?o }");
        let subject = |n: usize| match &rs.rules[n].body[0] {
            RuleElement::Triple(t) => t.subject.clone(),
            _ => panic!("expected a triple pattern"),
        };
        assert_eq!(subject(0), TermPattern::iri("http://a/s"));
        assert_eq!(subject(1), TermPattern::iri("http://b/s"));
    }

    #[test]
    fn undeclared_prefixes_are_errors() {
        assert!(RuleSetParser::parse("RULE {} WHERE { :s :p :o }", None).is_err());
    }

    #[test]
    fn paths_expand_to_triple_patterns() {
        let rs = parse("PREFIX : <http://a/> RULE {} WHERE { ?x :p/^:q ?y }");
        assert_eq!(rs.rules[0].body.len(), 2);
    }

    #[test]
    fn relative_iris_use_the_base() {
        let rs = parse("RULE { <s> <p> <o> } WHERE { }");
        assert_eq!(rs.rules[0].head[0].subject, TermPattern::iri("http://base/s"));
    }
}
