use rudof_iri::IriS;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionKind {
    /// `sh:ListParameterExpressionFunction`: the function is the property of a call, as `ex:f` in
    /// `[ ex:f ( 1 2 ) ]`. Each argument is a node.
    List,
    /// `sh:NamedParameterExpressionFunction`: a key parameter identifies the function. Each argument
    /// is an expression.
    Named,
}

/// A `sh:parameter` of a function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub path: IriS,
    /// Whether the parameter identifies the function.
    pub key: bool,
    pub optional: bool,
}

/// A custom function. `E` is the type of the node expressions, of the AST or of the IR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeFunction<E> {
    pub kind: FunctionKind,
    pub parameters: Vec<Parameter>,
    pub body: E,
}

/// The arguments of a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arguments<E> {
    List(Vec<E>),
    Named(Vec<(IriS, E)>),
}

impl<E> Arguments<E> {
    pub fn exprs(&self) -> Vec<&E> {
        match self {
            Arguments::List(exprs) => exprs.iter().collect(),
            Arguments::Named(exprs) => exprs.iter().map(|(_, expr)| expr).collect(),
        }
    }

    pub fn named(&self, parameter: &IriS) -> Option<&E> {
        match self {
            Arguments::List(_) => None,
            Arguments::Named(exprs) => exprs.iter().find(|(name, _)| name == parameter).map(|(_, e)| e),
        }
    }

    pub(crate) fn try_map<F, Err>(&self, mut f: impl FnMut(&E) -> Result<F, Err>) -> Result<Arguments<F>, Err> {
        Ok(match self {
            Arguments::List(exprs) => Arguments::List(exprs.iter().map(f).collect::<Result<_, _>>()?),
            Arguments::Named(exprs) => Arguments::Named(
                exprs
                    .iter()
                    .map(|(name, expr)| Ok((name.clone(), f(expr)?)))
                    .collect::<Result<_, Err>>()?,
            ),
        })
    }
}

impl<E: Display> Display for Arguments<E> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let arguments: Vec<_> = match self {
            Arguments::List(exprs) => exprs.iter().map(ToString::to_string).collect(),
            Arguments::Named(exprs) => exprs.iter().map(|(name, expr)| format!("{name}: {expr}")).collect(),
        };
        write!(f, "{}", arguments.join(", "))
    }
}

/// The value of `shnex:arg`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgKey {
    /// The position of an argument, from 0. A negative one has no argument.
    Index(isize),
    Parameter(IriS),
}

impl Display for ArgKey {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ArgKey::Index(index) => write!(f, "{index}"),
            ArgKey::Parameter(iri) => write!(f, "{iri}"),
        }
    }
}
