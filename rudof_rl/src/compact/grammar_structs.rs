//! The concrete syntax that the grammar recognises, before IRIs are resolved
//! and before the shorthands are expanded into triple patterns.

use crate::ast::{AggregateFunction, BuiltinFunction};
use crate::term::Direction;

/// An IRI as written: `<...>` or a prefixed name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum IriRef {
    Iri(String),
    Prefixed { prefix: String, local: String },
}

/// A top level statement of a rule set.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RlStatement {
    Base(String),
    Prefix { alias: String, iri: String },
    Version(String),
    Imports(IriRef),
    Rule(RuleSyntax),
    Data(Vec<TriplesSameSubject>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RuleSyntax {
    pub id: Option<IriRef>,
    pub head: Vec<TriplesSameSubject>,
    pub ground: bool,
    pub body: Vec<BodyElement>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BodyElement {
    Triples(Vec<TriplesSameSubject>),
    Filter(ExprSyntax),
    Not {
        ground: bool,
        inner: Vec<BodyElement>,
    },
    Set {
        var: String,
        expr: ExprSyntax,
    },
    Group {
        keys: Vec<String>,
        pattern: Vec<BodyElement>,
        aggregations: Vec<AggregationSyntax>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AggregationSyntax {
    pub var: String,
    pub function: AggregateFunction,
    pub distinct: bool,
    /// `None` is `*`.
    pub argument: Option<String>,
}

/// A literal as written.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LiteralSyntax {
    Simple(String),
    Lang {
        lexical: String,
        lang: String,
        direction: Option<Direction>,
    },
    Typed {
        lexical: String,
        datatype: IriRef,
    },
    /// A numeric or boolean literal, with the datatype IRI it has.
    Builtin {
        lexical: String,
        datatype: &'static str,
    },
}

/// A node of the triples syntax.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Var(String),
    Iri(IriRef),
    /// `_:label`
    Label(String),
    /// `[]`
    Anon,
    Literal(LiteralSyntax),
    /// `()`
    Nil,
    /// `<<( s p o )>>`
    TripleTerm(Box<Node>, Box<Verb>, Box<Node>),
    /// `<< s p o ~r >>`. The reifier is `None` when there is no `~`, and
    /// `Some(None)` for a `~` without an identifier.
    ReifiedTriple {
        subject: Box<Node>,
        verb: Box<Verb>,
        object: Box<Node>,
        reifier: Option<Option<Box<Node>>>,
    },
    /// `( ... )`
    Collection(Vec<Node>),
    /// `[ p o ; ... ]`
    BlankNodePropertyList(Vec<Property>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Verb {
    Var(String),
    Path(Path),
}

/// A property path. Only sequence, inverse and grouping are allowed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Path {
    Iri(IriRef),
    /// `a`
    Type,
    Inverse(Box<Path>),
    Sequence(Vec<Path>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TriplesSameSubject {
    pub subject: Node,
    pub properties: Vec<Property>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Property {
    pub verb: Verb,
    pub objects: Vec<ObjectSyntax>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ObjectSyntax {
    pub node: Node,
    pub annotations: Vec<Annotation>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Annotation {
    /// `~ id?`
    Reifier(Option<Node>),
    /// `{| ... |}`
    Block(Vec<Property>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinaryOp {
    Or,
    And,
    Equal,
    NotEqual,
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnaryOp {
    Not,
    Plus,
    Minus,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FunctionSyntax {
    Builtin(BuiltinFunction),
    Iri(IriRef),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ExprSyntax {
    Var(String),
    Iri(IriRef),
    Literal(LiteralSyntax),
    Binary(BinaryOp, Box<ExprSyntax>, Box<ExprSyntax>),
    Unary(UnaryOp, Box<ExprSyntax>),
    In {
        expr: Box<ExprSyntax>,
        list: Vec<ExprSyntax>,
        negated: bool,
    },
    Call(FunctionSyntax, Vec<ExprSyntax>),
    TripleTerm(Box<ExprSyntax>, Box<ExprSyntax>, Box<ExprSyntax>),
}
