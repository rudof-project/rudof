use super::{node_constraint::NodeConstraint, sem_act::SemAct};
use crate::{Cond, ShapeLabelIdx};
use rudof_iri::IriS;
use serde::{Deserialize, Serialize};
use std::fmt::Display;

/// A compiled constraint on a triple term: `ASSERTED <<( subject predicate object )>>`. A part
/// that is absent accepts any term.
#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub struct TripleTermExpr {
    /// `Some(true)`: the triple is in the graph. `Some(false)`: it is not.
    pub asserted: Option<bool>,
    pub subject: Option<ShapeLabelIdx>,
    pub predicate: Option<TripleTermPredicate>,
    pub object: Option<ShapeLabelIdx>,
    pub sem_acts: Vec<SemAct>,
    /// The conditions that run `sem_acts`
    pub actions: Vec<Cond>,
}

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub enum TripleTermPredicate {
    Iri(IriS),
    Values(Box<NodeConstraint>),
}

impl TripleTermExpr {
    /// The shapes of the subject and of the object
    pub fn references(&self) -> impl Iterator<Item = ShapeLabelIdx> {
        self.subject.into_iter().chain(self.object)
    }

    /// Writes the constraint, with `show_shape` for the subject and the object, and `show_iri` for
    /// the predicate.
    pub fn show(&self, show_shape: impl Fn(&ShapeLabelIdx) -> String, show_iri: impl Fn(&IriS) -> String) -> String {
        let show_part = |part: &Option<ShapeLabelIdx>| part.as_ref().map_or_else(|| ".".to_owned(), &show_shape);
        let mark = match self.asserted {
            None => "",
            Some(true) => "ASSERTED ",
            Some(false) => "NONASSERTED ",
        };
        let predicate = match &self.predicate {
            None => ".".to_owned(),
            Some(TripleTermPredicate::Iri(iri)) => show_iri(iri),
            Some(TripleTermPredicate::Values(nc)) => nc.to_string(),
        };
        format!(
            "{mark}<<( {} {predicate} {} )>>",
            show_part(&self.subject),
            show_part(&self.object)
        )
    }
}

impl Display for TripleTermExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.show(|idx| format!("@{idx}"), ToString::to_string))
    }
}
