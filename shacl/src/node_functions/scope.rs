use crate::ir::IRNodeExpr;
use crate::node_functions::Arguments;
use std::collections::HashMap;
use std::sync::Arc;

/// What a node expression can read, apart from the focus node: the variables of `shnex:var`, and in
/// the body of a custom function, the arguments of `shnex:arg`.
#[derive(Debug, Clone)]
pub struct Scope<T> {
    variables: HashMap<String, T>,
    arguments: ScopeArguments<T>,
}

#[derive(Debug, Clone)]
enum ScopeArguments<T> {
    None,
    /// The arguments of a list parameter function have their value before the call. Only a call from
    /// a query can have unbound arguments.
    Values(Vec<Option<T>>),
    /// The arguments of a named parameter function are evaluated where the body reads them.
    Exprs(Arc<Arguments<IRNodeExpr>>),
}

impl<T> Scope<T> {
    pub fn new() -> Self {
        Self::from(HashMap::new())
    }

    pub(crate) fn with_values(values: Vec<Option<T>>) -> Self {
        Self {
            variables: HashMap::new(),
            arguments: ScopeArguments::Values(values),
        }
    }

    pub(crate) fn with_exprs(exprs: Arc<Arguments<IRNodeExpr>>) -> Self {
        Self {
            variables: HashMap::new(),
            arguments: ScopeArguments::Exprs(exprs),
        }
    }

    pub fn variables(&self) -> &HashMap<String, T> {
        &self.variables
    }

    /// The argument of a list parameter function at a position.
    pub(crate) fn value(&self, index: usize) -> Option<&T> {
        match &self.arguments {
            ScopeArguments::Values(values) => values.get(index)?.as_ref(),
            _ => None,
        }
    }

    /// The bound arguments of a list parameter function, with their position.
    pub(crate) fn values(&self) -> impl Iterator<Item = (usize, &T)> {
        let values = match &self.arguments {
            ScopeArguments::Values(values) => values.as_slice(),
            _ => &[],
        };
        values
            .iter()
            .enumerate()
            .filter_map(|(i, value)| Some((i, value.as_ref()?)))
    }

    /// The arguments of a named parameter function.
    pub(crate) fn exprs(&self) -> Option<&Arguments<IRNodeExpr>> {
        match &self.arguments {
            ScopeArguments::Exprs(exprs) => Some(exprs),
            _ => None,
        }
    }
}

impl<T> Default for Scope<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> From<HashMap<String, T>> for Scope<T> {
    fn from(variables: HashMap<String, T>) -> Self {
        Self {
            variables,
            arguments: ScopeArguments::None,
        }
    }
}
