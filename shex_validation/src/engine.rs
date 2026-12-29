use crate::Matched;
use crate::PartitionDisplay;
use crate::PartitionsDisplay;
use crate::Reason;
use crate::Reasons;
use crate::ValidatorConfig;
use crate::ValidatorErrors;
use crate::atom;
use crate::no_match_reason::{ConstraintRef, NoMatchReason};
use crate::ref_typing::RefTyping;
use crate::reified::{self, ReifiedTriples};
use crate::typing::{ObservableTyping, Typing, ValidationResult};
use crate::validator_error::*;
use either::Either;
use indexmap::IndexSet;
use itertools::Itertools;
// use prefixmap::PrefixMap;
use rbe::{Component, MatchCond, RbeError};
use rudof_iri::iri;
use rudof_rdf::rdf_core::{
    NeighsRDF,
    query::QueryRDF,
    term::{BlankNode, Iri as _, IriOrBlankNode, Object},
};
use shex_ast::Expr;
use shex_ast::Node;
use shex_ast::Pred;
use shex_ast::ShapeLabelIdx;
use shex_ast::ast::cond_kind::CondKind;
use shex_ast::ir::extend_alternative::ExtendAlternative;
use shex_ast::ir::external_resolver::{DispatchOutcome, ExternalResolveCtx};
use shex_ast::ir::preds::Preds;
use shex_ast::ir::reifier_block;
use shex_ast::ir::schema_ir::SchemaIR;
use shex_ast::ir::sem_act::SemAct;
use shex_ast::ir::semantic_action_context::SemanticActionContext;
use shex_ast::ir::shape::{Shape, cond_reifier_blocks};
use shex_ast::ir::shape_expr::ShapeExpr;
use shex_ast::ir::shape_expr_info::ShapeExprInfo;
use shex_ast::ir::triple_term::{TripleTermExpr, TripleTermPredicate};
use std::borrow::Borrow;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, OnceLock};
use tracing::debug;
use tracing::trace;

type Result<T> = std::result::Result<T, ValidatorError>;
type Atom = atom::Atom<(Node, ShapeLabelIdx)>;
type NegAtom = (Node, ShapeLabelIdx);
type PosAtom = (Node, ShapeLabelIdx);
type Neighs = (Vec<(Pred, Node)>, Vec<Pred>);

/// The errors of a referenced pair as they are embedded in the referrer's errors
/// (see [`ValidatorError::without_nested_references`]).
fn without_nested_references(errors: Vec<ValidatorError>) -> Vec<ValidatorError> {
    errors.iter().map(ValidatorError::without_nested_references).collect()
}

#[derive(Debug, Clone)]
pub struct Engine {
    checked: IndexSet<Atom>,
    pending: IndexSet<Atom>,
    config: ValidatorConfig,
    step_counter: usize,
    reasons: HashMap<PosAtom, Vec<Reason>>,
    errors: HashMap<NegAtom, Vec<ValidatorError>>,
    typing: ObservableTyping,
    /// Hypotheses (pairs assumed to hold because they are being proved up the
    /// stack) that the result being proved has used so far.
    hyp_deps: HashSet<PosAtom>,
    /// Positive results that used hypotheses, with the hypotheses they used. They
    /// are reused while those hypotheses are still assumed, and committed to
    /// `typing` when the outermost proof ends (see `commit_provisional`).
    provisional: HashMap<PosAtom, (ValidationResult, HashSet<PosAtom>)>,
    /// The distinct triples read, kept only when an invalid sink is installed
    /// (see `record_read`). Behind a mutex because reads happen through `&self`.
    read_log: Arc<Mutex<IndexSet<oxrdf::Triple>>>,
    /// The reifiers and the non-asserted triples of the graph, read the first time that the
    /// schema needs them.
    reified: OnceLock<Arc<ReifiedTriples>>,
}

impl Engine {
    pub fn new(config: &ValidatorConfig) -> Engine {
        Engine {
            checked: IndexSet::new(),
            pending: IndexSet::new(),
            config: config.clone(),
            step_counter: 0,
            reasons: HashMap::new(),
            errors: HashMap::new(),
            typing: ObservableTyping::new(config.typing_observer()),
            hyp_deps: HashSet::new(),
            provisional: HashMap::new(),
            read_log: Arc::default(),
            reified: OnceLock::new(),
        }
    }

    pub fn reset(&mut self) {
        let config = self.config.clone();
        *self = Engine::new(&config);
    }

    pub(crate) fn validate_pending<R>(&mut self, rdf: &R, schema: &SchemaIR) -> Result<()>
    where
        R: NeighsRDF + QueryRDF,
    {
        self.prefetch_pending(rdf, schema);
        while let Some(atom) = self.pop_pending() {
            match atom.clone() {
                Atom::Pos((node, idx)) => {
                    if !check_start_acts(schema.start_acts(), &node, &idx, schema)? {
                        self.add_checked_neg(
                            atom.clone(),
                            vec![ValidatorError::StartActFailed {
                                node: Box::new(node.clone()),
                                idx,
                            }],
                        );
                        // We can abort validation if start actions failed
                        continue;
                    }
                    let mut hyp = Vec::new();
                    match self.prove(&node, &idx, &mut hyp, schema, rdf) {
                        Ok(Either::Right(reasons)) => {
                            self.add_checked_pos(atom, reasons);
                        },
                        Ok(Either::Left(errors)) => {
                            self.add_checked_neg(atom, errors);
                        },
                        Err(ValidatorError::Cancelled { .. }) => {
                            // Validation was interrupted: stop here and let the
                            // caller see whatever was already proved. The
                            // in-flight pair goes back to `pending` so it's
                            // reported as `Pending` rather than lost.
                            debug!(
                                pending = self.pending.len() + 1,
                                "ShEx validation cancelled; returning partial results"
                            );
                            self.pending.insert(atom);
                            break;
                        },
                        Err(e) => return Err(e),
                    }
                },
                Atom::Neg((node, idx)) => {
                    todo!("Handle the case where we have a pending negative atom. Node: {node}, shape idx: {idx}")
                },
            }
        }
        self.record_valid()
    }

    /// Lets `rdf` fetch ahead of time the outgoing arcs the pending atoms are
    /// about to be checked for (see [`NeighsRDF::prefetch_outgoing_arcs`]):
    /// against a SPARQL endpoint, this turns one request per node of a
    /// shapemap into one per batch of nodes. Grouped by shape, since the
    /// predicates to fetch depend on it. Best effort: a failure is only
    /// logged, as each node's own lookup will ask again.
    fn prefetch_pending<R>(&self, rdf: &R, schema: &SchemaIR)
    where
        R: NeighsRDF,
    {
        let mut subjects_by_shape: HashMap<ShapeLabelIdx, Vec<R::Subject>> = HashMap::new();
        for atom in &self.pending {
            if let Atom::Pos((node, idx)) = atom
                && let Ok(subject) = R::term_as_subject(&self.get_rdf_node(node, rdf))
            {
                subjects_by_shape.entry(*idx).or_default().push(subject);
            }
        }
        for (idx, subjects) in subjects_by_shape {
            if subjects.len() < 2 {
                continue;
            }
            let preds: Vec<R::IRI> = schema
                .get_preds_extends(&idx)
                .into_iter()
                .filter(Pred::is_direct)
                .map(|pred| pred.iri().clone().into())
                .collect();
            if let Err(error) = rdf.prefetch_outgoing_arcs(&subjects, &preds) {
                debug!(%error, "prefetching the arcs of pending nodes failed");
            }
        }
    }

    pub(crate) fn add_checked_pos(&mut self, atom: Atom, reasons: Vec<Reason>) {
        let new_atom = atom.clone();
        match atom {
            Atom::Pos(positive_atom) => {
                self.checked.insert(new_atom);
                self.add_reasons(positive_atom, reasons)
            },
            Atom::Neg(negative_atom) => {
                todo!("Handle the case where we have a checked negative atom {negative_atom:?}")
            },
        }
    }

    pub(crate) fn add_checked_neg(&mut self, atom: Atom, errors: Vec<ValidatorError>) {
        match atom.clone() {
            Atom::Neg(na) => {
                self.checked.insert(atom);
                self.add_errors(na, errors)
            },
            Atom::Pos(na) => {
                self.checked.insert(atom.negated());
                self.add_errors(na, errors)
            },
        }
    }

    pub(crate) fn checked(&self) -> IndexSet<Atom> {
        self.checked.clone()
    }

    fn add_reasons(&mut self, pa: PosAtom, rs: Vec<Reason>) {
        match self.reasons.entry(pa) {
            Entry::Occupied(mut vs) => vs.get_mut().extend(rs),
            Entry::Vacant(vac) => {
                vac.insert(rs);
            },
        }
    }

    fn add_errors(&mut self, na: NegAtom, es: Vec<ValidatorError>) {
        match self.errors.entry(na) {
            Entry::Occupied(mut vs) => vs.get_mut().extend(es),
            Entry::Vacant(vac) => {
                vac.insert(es);
            },
        }
    }

    pub(crate) fn pending(&self) -> IndexSet<Atom> {
        self.pending.clone()
    }

    pub fn set_max_steps(&mut self, max_steps: usize) {
        self.config = std::mem::take(&mut self.config).with_max_steps(max_steps.into());
    }

    pub fn new_step(&mut self) {
        self.step_counter += 1;
    }

    pub fn add_ok(&mut self, n: Node, s: ShapeLabelIdx) {
        let pa = (n, s);
        self.checked.insert(Atom::pos(&pa));
    }

    // TODO: We may remove this method
    fn _add_failed(&mut self, n: Node, s: ShapeLabelIdx, err: ValidatorError) {
        let atom = (n, s);
        self.checked.insert(Atom::neg(&atom));
        match self.errors.entry(atom) {
            Entry::Occupied(mut es) => es.get_mut().push(err),
            Entry::Vacant(vacant) => {
                vacant.insert(vec![err]);
            },
        }
    }

    pub fn more_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn add_pending(&mut self, n: Node, s: ShapeLabelIdx) {
        let pos_atom = (n, s);
        self.pending.insert(Atom::pos(&pos_atom));
    }

    pub fn pop_pending(&mut self) -> Option<Atom> {
        self.pending.pop()
    }

    pub fn steps(&self) -> usize {
        self.step_counter
    }

    pub fn max_steps(&self) -> Option<usize> {
        self.config.max_steps()
    }

    pub(crate) fn find_errors(&self, na: &NegAtom) -> Vec<ValidatorError> {
        match self.errors.get(na) {
            Some(vs) => vs.to_vec(),
            None => Vec::new(),
        }
    }

    pub(crate) fn find_reasons(&self, pa: &PosAtom) -> Vec<Reason> {
        match self.reasons.get(pa) {
            Some(vs) => vs.to_vec(),
            None => Vec::new(),
        }
    }

    /// Returns the set of pairs `(node, shape_idx)` that are dependencies of `node@idx`,
    /// i.e. all pairs `(node1, idx1)` such that:
    /// - `node1@idx1` is a direct reference in the shape expression of `idx`, or
    /// - there is a triple constraint `(pred, ref)` in the shape expression of `idx` and
    ///   the neighbours of `node` are `(pred, node1)`
    pub(crate) fn dep<R>(
        &self,
        node: &Node,
        idx: &ShapeLabelIdx,
        schema: &SchemaIR,
        rdf: &R,
    ) -> Result<HashSet<(Node, ShapeLabelIdx)>>
    where
        R: QueryRDF + NeighsRDF,
    {
        if let Some(info) = schema.find_shape_idx(idx) {
            let se = info.expr();
            let mut dep = HashSet::new();

            // Search all direct references of the shape expression
            for idx in se.direct_references().iter() {
                dep.insert((node.clone(), *idx));
            }

            // Search all pairs `(node1, idx1)` in the shape expr referenced by `idx` such that there is a triple constraint `(pred, ref)`
            // and the neighbours of `node` are `(pred, node1)`
            let references = se.references(schema);
            // trace!("References in shape expr: {:?}", references);
            let reifier_references = match schema.reifier_shapes() {
                Some(_) => se.reifier_references(schema),
                None => HashMap::new(),
            };
            let preds: HashSet<Pred> = references.keys().chain(reifier_references.keys()).cloned().collect();
            let (neighs, _) = self.neighs(node, preds.into_iter().collect(), rdf)?;
            for (pred, neigh_node) in neighs {
                dep.extend(refs_of(&references, &pred).map(|idx| (neigh_node.clone(), idx)));
                let mut reifier_shapes = refs_of(&reifier_references, &pred).peekable();
                if reifier_shapes.peek().is_some()
                    && let Some(term) = reified::triple_term(node, &pred, &neigh_node)
                {
                    let reified = self.reified(rdf)?;
                    for idx in reifier_shapes {
                        dep.extend(reified.reifiers(&term).iter().map(|r| (r.clone(), idx)));
                    }
                }
            }
            // The parts of a triple term, for the constraints on the triple terms of a base
            if let Object::Triple { subject, object, .. } = node.as_object() {
                for tt in se.triple_terms(schema) {
                    dep.extend(triple_term_parts(tt, subject, object).map(|(_, part, idx)| (part, idx)));
                }
            }
            /*trace!(
                "Dependencies of {node}@{idx} are: [{}]",
                dep.iter().map(|(n, i)| format!("{n}@{i}")).join(", ")
            );*/
            Ok(dep)
        } else {
            Err(ValidatorError::ShapeExprNotFound { idx: *idx })
        }
    }

    // Implements algorithm presented in page 14 of this paper:
    // https://labra.weso.es/publication/2017_semantics-validation-shapes-schemas/
    //
    // Memoized: results are cached in `self.typing` and reused across recursive
    // calls, so a `(node, shape)` pair reachable from several sibling branches is
    // proved once instead of once per path.
    pub(crate) fn prove<R>(
        &mut self,
        node: &Node,
        label: &ShapeLabelIdx,
        hyp: &mut Vec<(Node, ShapeLabelIdx)>,
        schema: &SchemaIR,
        rdf: &R,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        let key = (node.clone(), *label);
        if let Some(cached) = self.typing.get(&key) {
            return Ok(cached.clone());
        }
        if let Some((result, deps)) = self.provisional.get(&key)
            && deps.iter().all(|d| hyp.contains(d))
        {
            let result = result.clone();
            self.hyp_deps.extend(deps.iter().cloned());
            return Ok(result);
        }

        self.new_step();
        if rudof_rdf::cancellation::is_cancelled() {
            return Err(ValidatorError::Cancelled {
                node: Box::new(node.clone()),
                idx: *label,
            });
        }
        if let Some(max_steps) = self.max_steps() {
            // Validating a heavily-connected node (e.g. a real-world entity on
            // a live SPARQL endpoint) can take many steps with nothing printed
            // in the meantime. Surface periodic progress at `debug` level —
            // quiet by default, opt in with `RUST_LOG=debug` or (inside the
            // shell, without restarting) `config set logging.level debug`.
            const PROGRESS_EVERY: usize = 20;
            if self.steps().is_multiple_of(PROGRESS_EVERY) {
                debug!(steps = self.steps(), max_steps, "ShEx validation in progress...");
            }
            if self.steps() > max_steps {
                return Err(ValidatorError::MaxStepsExceeded {
                    node: Box::new(node.clone()),
                    idx: *label,
                    max_steps,
                });
            }
        }

        let saved_hyp_deps = std::mem::take(&mut self.hyp_deps);

        hyp.push(key.clone());
        let mut typing = RefTyping::new();
        // AND/OR/NOT and references are checked lazily by `check_node_connective`,
        // proving each component only when it's needed: proving every dependency
        // up front would also follow (and, on an endpoint, query) the branches of an
        // OR that already passed.
        let lazy = schema
            .find_shape_idx(label)
            .is_some_and(|info| is_connective(info.expr()));
        if !lazy {
            let hyp_as_set: HashSet<(Node, ShapeLabelIdx)> =
                hyp.iter().map(|(n, l)| (n.clone(), *l)).collect::<HashSet<_>>();
            let candidates = self.dep(node, label, schema, rdf)?;

            self.hyp_deps
                .extend(candidates.iter().filter(|c| hyp_as_set.contains(*c)).cloned());

            // In a fixed order: the order decides how deep the proof goes before it
            // meets a hypothesis, so iterating the set would make the recursion depth
            // (and whether `max_steps` is hit) change from one run to the next.
            let mut cleaned_candidates: Vec<_> = candidates.difference(&hyp_as_set).cloned().collect();
            cleaned_candidates.sort();
            for (n1, l1) in cleaned_candidates {
                match prove_deeper(|| self.prove(&n1, &l1, hyp, schema, rdf))? {
                    Either::Right(_reasons) => {
                        typing.insert_passed(n1.clone(), l1);
                    },
                    Either::Left(errors) => {
                        typing.insert_failed(n1.clone(), l1, errors);
                    },
                }
            }
            for (n, l) in hyp_as_set.iter() {
                typing.insert_passed(n.clone(), *l);
            }
        }
        let result = self.check_node_idx(node, label, schema, rdf, &mut typing, hyp)?;
        hyp.pop();

        let mut used = std::mem::replace(&mut self.hyp_deps, saved_hyp_deps);
        used.remove(&key);
        // A failure found while assuming the hypotheses also holds without them
        // (validation is monotone; negation is stratified), so it is final. A
        // success that used hypotheses is provisional until they are settled.
        if used.is_empty() || result.is_left() {
            self.typing.insert(key, result.clone());
        } else {
            self.provisional.insert(key, (result.clone(), used.clone()));
            self.hyp_deps.extend(used);
        }
        if hyp.is_empty() {
            self.commit_provisional();
        }

        Ok(result)
    }

    /// Settles the provisional successes once the outermost proof is done: the
    /// largest set of them whose hypotheses are all successes (in the set or
    /// already in the typing) is consistent, so it belongs to the greatest
    /// fixpoint and is kept. The rest depended on a pair that failed and will be
    /// proved again if asked for.
    fn commit_provisional(&mut self) {
        let mut kept: HashSet<PosAtom> = self.provisional.keys().cloned().collect();
        loop {
            let dropped: Vec<PosAtom> = kept
                .iter()
                .filter(|k| {
                    !self.provisional[*k]
                        .1
                        .iter()
                        .all(|d| kept.contains(d) || self.typing.get(d).is_some_and(Either::is_right))
                })
                .cloned()
                .collect();
            if dropped.is_empty() {
                break;
            }
            for k in dropped {
                kept.remove(&k);
            }
        }
        for (key, (result, _)) in std::mem::take(&mut self.provisional) {
            if kept.contains(&key) {
                self.typing.insert(key, result);
            }
        }
    }

    pub(crate) fn check_node_idx<R>(
        &mut self,
        node: &Node,
        idx: &ShapeLabelIdx,
        schema: &SchemaIR,
        rdf: &R,
        typing: &mut RefTyping,
        hyp: &mut Vec<(Node, ShapeLabelIdx)>,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        /*trace!(
            "Checking {node}@{idx}, typing: [{}]",
            typing.iter().map(|(n, l)| format!("{n}@{l}")).join(", ")
        );*/
        if let Some(info) = schema.find_shape_idx(idx) {
            if schema.is_abstract(idx) {
                let descendants = schema.descendants(idx);
                if descendants.is_empty() {
                    // A node only conforms to an abstract shape through one of its
                    // descendants, so with none it simply doesn't conform: report a
                    // nonconformant result rather than aborting validation.
                    return fail(ValidatorError::AbstractShapeNoDescendants { idx: *idx });
                }
                // Each descendant gets its own prove call so it builds a fresh typing
                // with all the dependencies it actually needs (RESTRICTS semantics).
                let descendants_result = self.check_descendants(node, idx, descendants, schema, rdf, hyp)?;
                if descendants_result.is_right() {
                    Ok(descendants_result)
                } else {
                    // Indicate that the main shape and its descendants failed
                    Ok(Either::Left(vec![ValidatorError::AbstractShapeError {
                        idx: *idx,
                        node: Box::new(node.clone()),
                        errors: ValidatorErrors::new(descendants_result.left().unwrap().to_vec()),
                    }]))
                }
            } else {
                let se = info.expr();
                let result = if is_connective(se) {
                    self.check_node_connective(node, se, schema, rdf, hyp)?
                } else {
                    self.check_node_shape_expr(idx, node, se, schema, rdf, typing)?
                };
                /*tracing::debug!(
                    "Result of {node}@{idx} is: {}",
                    show_result(
                        &result,
                        &rdf.prefixmap().unwrap_or_default(),
                        schema,
                        self.config.width()
                    )?,
                );*/
                if result.is_right() {
                    Ok(result)
                } else {
                    let descendants = schema.descendants(idx);
                    if descendants.is_empty() {
                        return Ok(result);
                    }
                    // Each descendant gets its own prove call so it builds a fresh typing
                    // with all the dependencies it actually needs (RESTRICTS semantics).
                    let descendants_result = self.check_descendants(node, idx, descendants, schema, rdf, hyp)?;
                    if descendants_result.is_right() {
                        Ok(descendants_result)
                    } else {
                        // Indicate that the main shape and its descendants failed
                        let errors_descendants = descendants_result.left().unwrap();
                        let errors_result = result.left().unwrap();
                        let all_errors = errors_result
                            .iter()
                            .cloned()
                            .chain(errors_descendants.iter().cloned())
                            .collect::<Vec<_>>();
                        Ok(Either::Left(all_errors))
                    }
                }
            }
        } else {
            Err(ValidatorError::ShapeExprNotFound { idx: *idx })
        }
    }

    fn check_descendants<R>(
        &mut self,
        node: &Node,
        idx: &ShapeLabelIdx,
        descendants: Vec<ShapeLabelIdx>,
        schema: &SchemaIR,
        rdf: &R,
        hyp: &mut Vec<(Node, ShapeLabelIdx)>,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        let mut errors_collection = Vec::new();
        for desc in descendants {
            // Use prove (not check_node_idx) so each descendant builds its own complete
            // typing from its own dependency set.  This implements the ShEx RESTRICTS
            // property: if the node conforms to a descendant, it conforms to the ancestor.
            match prove_deeper(|| self.prove(node, &desc, hyp, schema, rdf))? {
                Either::Left(errors) => {
                    trace!(
                        "Descendant {desc} failed for node {node}\nErrors: {}",
                        errors.iter().map(|err| format!("{err}")).join(", "),
                    );
                    errors_collection.push(ValidatorError::DescendantShapeError {
                        current: *idx,
                        desc,
                        node: Box::new(node.clone()),
                        errors: ValidatorErrors::new(errors),
                    });
                },
                Either::Right(reasons) => {
                    return Ok(Either::Right(vec![Reason::DescendantShape {
                        node: node.clone(),
                        shape: *idx,
                        reasons: Reasons::new(reasons.clone()),
                    }]));
                },
            }
        }
        Ok(Either::Left(vec![ValidatorError::DescendantsShapeError {
            idx: *idx,
            node: Box::new(node.clone()),
            errors: ValidatorErrors::new(errors_collection),
        }]))
    }

    /// Checks `node` against an AND/OR/NOT or a reference (see [`is_connective`]),
    /// proving each component on demand: an OR stops at the first branch that
    /// passes and an AND at the first that fails, so the neighbourhood the other
    /// components would need is never fetched. Components that need no data
    /// (node constraints) or are already proved are tried first.
    fn check_node_connective<R>(
        &mut self,
        node: &Node,
        se: &ShapeExpr,
        schema: &SchemaIR,
        rdf: &R,
        hyp: &mut Vec<(Node, ShapeLabelIdx)>,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        match se {
            ShapeExpr::ShapeAnd { exprs } => {
                let mut reasons_collection = Vec::new();
                for (_, e) in self.cheapest_first(node, exprs, schema) {
                    match self.prove_component(node, &e, hyp, schema, rdf)? {
                        Either::Left(errors) => {
                            return Ok(Either::Left(vec![ValidatorError::ShapeAndError {
                                shape_expr: e,
                                node: Box::new(node.clone()),
                                errors: ValidatorErrors::new(errors),
                            }]));
                        },
                        Either::Right(reasons) => reasons_collection.push(reasons),
                    }
                }
                Ok(Either::Right(vec![Reason::ShapeAnd {
                    node: node.clone(),
                    se: Box::new(se.clone()),
                    reasons: reasons_collection,
                }]))
            },
            ShapeExpr::ShapeOr { exprs } => {
                let mut errors_collection = Vec::new();
                for (pos, e) in self.cheapest_first(node, exprs, schema) {
                    match self.prove_component(node, &e, hyp, schema, rdf)? {
                        Either::Left(errors) => errors_collection.push((pos, e, ValidatorErrors::new(errors))),
                        Either::Right(reasons) => {
                            return Ok(Either::Right(vec![Reason::ShapeOr {
                                shape_expr: e,
                                node: node.clone(),
                                reasons: Reasons::new(reasons),
                            }]));
                        },
                    }
                }
                // All branches failed: report them in the order of the schema
                errors_collection.sort_by_key(|(pos, _, _)| *pos);
                Ok(Either::Left(vec![ValidatorError::ShapeOrError {
                    shape_expr: Box::new(se.clone()),
                    node: Box::new(node.clone()),
                    errors: errors_collection.into_iter().map(|(_, e, errs)| (e, errs)).collect(),
                }]))
            },
            ShapeExpr::ShapeNot { expr } => match self.prove_component(node, expr, hyp, schema, rdf)? {
                Either::Left(errors) => Ok(Either::Right(vec![Reason::ShapeNot {
                    node: node.clone(),
                    shape_expr: se.clone(),
                    errors_evidences: ValidatorErrors::new(errors),
                }])),
                Either::Right(reasons) => Ok(Either::Left(vec![ValidatorError::ShapeNotError {
                    node: Box::new(node.clone()),
                    shape_expr: Box::new(se.clone()),
                    reasons: Reasons::new(reasons),
                }])),
            },
            ShapeExpr::Ref { idx } => self.prove_component(node, idx, hyp, schema, rdf),
            ShapeExpr::TripleTerm(tt) => {
                Self::check_node_triple_term(self, node, se, tt, schema, rdf, |engine, part, idx| {
                    engine.prove_component(part, idx, hyp, schema, rdf)
                })
            },
            _ => unreachable!("check_node_connective called on a non-connective shape expression"),
        }
    }

    /// Proves `node@idx` as a component of a connective, with the same result
    /// [`Self::check_node_ref`] gives for a component found in the typing. A pair
    /// that is already being proved up the stack is assumed to hold, as `prove`
    /// does for its dependencies.
    fn prove_component<R>(
        &mut self,
        node: &Node,
        idx: &ShapeLabelIdx,
        hyp: &mut Vec<(Node, ShapeLabelIdx)>,
        schema: &SchemaIR,
        rdf: &R,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        let key = (node.clone(), *idx);
        let result = if hyp.contains(&key) {
            self.hyp_deps.insert(key);
            Either::Right(Vec::new())
        } else {
            prove_deeper(|| self.prove(node, idx, hyp, schema, rdf))?
        };
        match result {
            Either::Right(_) => pass(Reason::ShapeRef {
                node: node.clone(),
                idx: *idx,
            }),
            Either::Left(errors) => fail(ValidatorError::ShapeRefFailed {
                node: Box::new(node.clone()),
                idx: *idx,
                errors: ValidatorErrors::new(without_nested_references(errors)),
            }),
        }
    }

    /// Checks `node` against a constraint on a triple term. `check_part` checks its subject and its
    /// object against their shapes. It can need a mutable engine, to prove them, or not, to look
    /// for them in a typing.
    fn check_node_triple_term<E, R>(
        engine: &mut E,
        node: &Node,
        se: &ShapeExpr,
        tt: &TripleTermExpr,
        schema: &SchemaIR,
        rdf: &R,
        mut check_part: impl FnMut(&mut E, &Node, &ShapeLabelIdx) -> Result<ValidationResult>,
    ) -> Result<ValidationResult>
    where
        E: Borrow<Self>,
        R: NeighsRDF + QueryRDF,
    {
        let mismatch = |cause: String| {
            fail(ValidatorError::TripleTermError {
                shape_expr: Box::new(se.clone()),
                node: Box::new(node.clone()),
                cause,
            })
        };
        let Object::Triple {
            subject,
            predicate,
            object,
        } = node.as_object()
        else {
            return mismatch("it is not a triple term".to_owned());
        };
        let predicate_node = Node::iri(predicate.clone());
        let registry = schema.semantic_actions_registry_arc();
        match &tt.predicate {
            None => {},
            Some(TripleTermPredicate::Iri(expected)) if expected == predicate => {},
            Some(TripleTermPredicate::Iri(_)) => {
                return mismatch(format!("its predicate is {}", schema.prefixmap().qualify(predicate)));
            },
            Some(TripleTermPredicate::Values(nc)) => {
                let ctx = SemanticActionContext::subject(&predicate_node).with_registry(registry.clone());
                if let Err(error) = nc.cond().matches(&predicate_node, &ctx) {
                    return mismatch(format!("its predicate does not match: {error}"));
                }
            },
        }
        let arc = (Pred::new(predicate.clone(), true), Node::from((**object).clone()));
        let subject_node = reified::subject_node(subject);
        let mut asserted = None;
        if let Some(expected) = tt.asserted {
            let is_asserted = reified::is_asserted(node, rdf).map_err(|error| ValidatorError::SRDFError { error })?;
            if is_asserted {
                (*engine)
                    .borrow()
                    .record_read(&subject_node, std::slice::from_ref(&arc))?;
            }
            match (expected, is_asserted) {
                (true, true) => asserted = Some((subject_node.clone(), arc.clone())),
                (false, false) => {},
                (true, false) => return mismatch("its triple is not in the graph".to_owned()),
                (false, true) => return mismatch("its triple is in the graph".to_owned()),
            }
        }
        let mut refs = Vec::new();
        for (part, value, idx) in triple_term_parts(tt, subject, object) {
            match check_part(engine, &value, &idx)? {
                Either::Right(_) => refs.push((value, idx)),
                Either::Left(errors) => {
                    return fail(ValidatorError::TripleTermPartError {
                        shape_expr: Box::new(se.clone()),
                        node: Box::new(node.clone()),
                        part,
                        errors: ValidatorErrors::new(errors),
                    });
                },
            }
        }
        let ctx = SemanticActionContext::triple(&subject_node, &arc.0, &arc.1).with_registry(registry);
        for action in &tt.actions {
            if let Err(error) = action.matches(node, &ctx) {
                return mismatch(error.to_string());
            }
        }
        pass(Reason::TripleTerm {
            node: node.clone(),
            shape_expr: se.clone(),
            refs,
            asserted,
        })
    }

    /// The components of a connective with their position, those that need no
    /// data from the graph first: node constraints and pairs already proved.
    fn cheapest_first(&self, node: &Node, exprs: &[ShapeLabelIdx], schema: &SchemaIR) -> Vec<(usize, ShapeLabelIdx)> {
        let mut ordered: Vec<_> = exprs.iter().copied().enumerate().collect();
        ordered.sort_by_key(|(_, e)| {
            let known = self.typing.get(&(node.clone(), *e)).is_some();
            let no_data = schema
                .find_shape_idx(e)
                .is_some_and(|info| matches!(info.expr(), ShapeExpr::NodeConstraint(_) | ShapeExpr::Empty));
            !(known || no_data)
        });
        ordered
    }

    pub(crate) fn check_node_shape_expr<R>(
        &self,
        idx: &ShapeLabelIdx,
        node: &Node,
        se: &ShapeExpr,
        schema: &SchemaIR,
        rdf: &R,
        typing: &mut RefTyping,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        match se {
            ShapeExpr::ShapeAnd { exprs, .. } => {
                /*tracing::debug!(
                    "Checking node {node} with AND, typing: [{}]",
                    typing.iter().map(|(n, l)| format!("{n}@{l}")).join(", ")
                );*/
                let mut reasons_collection = Vec::new();
                for e in exprs {
                    match self.check_node_ref(node, e, typing)? {
                        Either::Left(errors) => {
                            /*trace!(
                                "AND failed at component {e} for node {node}\nErrors: {}\nTyping: {}",
                                errors.iter().map(|err| format!("{err}")).join(", "),
                                typing.iter().map(|(n, l)| format!("{n}@{l}")).join(", ")
                            );*/
                            return Ok(Either::Left(vec![ValidatorError::ShapeAndError {
                                shape_expr: *e,
                                node: Box::new(node.clone()),
                                errors: ValidatorErrors::new(errors),
                            }]));
                        },
                        Either::Right(reasons) => {
                            reasons_collection.push(reasons);
                        },
                    }
                }
                Ok(Either::Right(vec![Reason::ShapeAnd {
                    node: node.clone(),
                    se: Box::new(se.clone()),
                    reasons: reasons_collection,
                }]))
            },
            ShapeExpr::ShapeOr { exprs, .. } => {
                let mut errors_collection = Vec::new();
                for e in exprs {
                    match self.check_node_ref(node, e, typing)? {
                        Either::Left(errors) => {
                            /*trace!(
                                "OR branch {e} failed for node {node}\nErrors: {}\nTyping: {}",
                                errors.iter().map(|err| format!("{err}")).join(", "),
                                typing.iter().map(|(n, l)| format!("{n}@{l}")).join(", ")
                            );*/
                            errors_collection.push((*e, ValidatorErrors::new(errors)));
                        },
                        Either::Right(reasons) => {
                            return Ok(Either::Right(vec![Reason::ShapeOr {
                                shape_expr: *e,
                                node: node.clone(),
                                reasons: Reasons::new(reasons),
                            }]));
                        },
                    }
                }
                // If we didn't return inside the loop, all branches failed
                Ok(Either::Left(vec![ValidatorError::ShapeOrError {
                    shape_expr: Box::new(se.clone()),
                    node: Box::new(node.clone()),
                    errors: errors_collection.clone(),
                }]))
            },
            ShapeExpr::ShapeNot { expr, .. } => {
                let result = self.check_node_ref(node, expr, typing)?;
                match result {
                    Either::Left(errors) => Ok(Either::Right(vec![Reason::ShapeNot {
                        node: node.clone(),
                        shape_expr: se.clone(),
                        errors_evidences: ValidatorErrors::new(errors),
                    }])),
                    Either::Right(reasons) => Ok(Either::Left(vec![ValidatorError::ShapeNotError {
                        node: Box::new(node.clone()),
                        shape_expr: Box::new(se.clone()),
                        reasons: Reasons::new(reasons),
                    }])),
                }
            },
            ShapeExpr::NodeConstraint(nc) => {
                // TODO: In the case of a node constraint...is the context only the subject?
                let ctx = SemanticActionContext::subject(node).with_registry(schema.semantic_actions_registry_arc());
                match nc.cond().matches(node, &ctx) {
                    Ok(_pending) => {
                        // We ignore pending nodes here, as node constraints are not expected to generate pending nodes
                        pass(Reason::NodeConstraint {
                            node: node.clone(),
                            nc: (**nc).clone(),
                        })
                    },
                    Err(err) => fail(ValidatorError::RbeError(err)),
                }
            },
            ShapeExpr::Shape(shape) => {
                if shape.extends().is_empty() {
                    self.check_node_shape(idx, node, shape, schema, rdf, typing)
                } else {
                    self.check_node_shape_extends(idx, node, shape, schema, rdf, typing)
                }
            },
            ShapeExpr::External {} => {
                let label = schema.shape_label_from_idx(idx);
                let ctx = ExternalResolveCtx {
                    node,
                    shape_idx: *idx,
                    shape_label: label,
                    schema,
                };
                match self.config.external_resolvers().dispatch(&ctx) {
                    DispatchOutcome::Conformant { resolver, rationale } => {
                        debug!("EXTERNAL conformant for {node}@{idx} via '{resolver}': {rationale}");
                        pass(Reason::External {
                            node: node.clone(),
                            resolver,
                            rationale,
                        })
                    },
                    DispatchOutcome::NonConformant { resolver, rationale } => {
                        debug!("EXTERNAL non-conformant for {node}@{idx} via '{resolver}': {rationale}");
                        fail(ValidatorError::ExternalShapeRejected {
                            node: Box::new(node.clone()),
                            idx: *idx,
                            resolver,
                            rationale,
                        })
                    },
                    DispatchOutcome::Abstain => {
                        debug!("EXTERNAL unresolved for {node}@{idx}: no resolver answered");
                        fail(ValidatorError::ExternalShapeUnresolved {
                            node: Box::new(node.clone()),
                            idx: *idx,
                        })
                    },
                }
            },
            ShapeExpr::Ref { idx } => self.check_node_ref(node, idx, typing),
            // `check_node_connective` checks the triple terms
            ShapeExpr::TripleTerm(_) => unreachable!("check_node_shape_expr called on a triple term constraint"),
            ShapeExpr::Empty => pass(Reason::Empty { node: node.clone() }),
        }
    }

    fn check_node_ref(&self, node: &Node, idx: &ShapeLabelIdx, typing: &mut RefTyping) -> Result<ValidationResult> {
        /*debug!("Checking node {node} with shape ref {idx}"); */

        // If the node is already in the typing, we can return true
        if typing.contains(&(node.clone(), *idx)) {
            pass(Reason::ShapeRef {
                node: node.clone(),
                idx: *idx,
            })
        } else {
            let errors = without_nested_references(typing.errors_for(&(node.clone(), *idx)));
            fail(ValidatorError::ShapeRefFailed {
                node: Box::new(node.clone()),
                idx: *idx,
                errors: ValidatorErrors::new(errors),
            })
        }
    }

    pub(crate) fn check_node_shape<R>(
        &self,
        idx: &ShapeLabelIdx,
        node: &Node,
        shape: &Shape,
        schema: &SchemaIR,
        rdf: &R,
        typing: &mut RefTyping,
    ) -> Result<ValidationResult>
    where
        R: QueryRDF + NeighsRDF,
    {
        // trace!("check_node_shape: node = {node}, shape = {idx} [No extends]");
        // EXTRA adds no predicates: it only has an effect on those of the triple expression.
        let candidate_preds = shape.preds();
        let (values, reminder) = self.neighs(node, candidate_preds.clone(), rdf)?;
        let values_ctx = self
            .with_contexts(node, values, schema, rdf, typing)?
            .into_iter()
            .filter(|(pred, value, ctx)| {
                // Strict predicates (not in EXTRA) always go into M^∈.
                if !shape.is_extra(pred) {
                    return true;
                }
                // Lenient predicates (in EXTRA): only values that satisfy a leaf condition
                // participate in the RBE; non-matching values fall into M^∉ and are ignored.
                matches_any_leaf(shape.triple_expr(), pred, value, ctx, typing)
            })
            .collect::<Vec<_>>();
        if let Some(remainder) = self.closed_remainder(node, shape, &candidate_preds, reminder, rdf)? {
            return fail(ValidatorError::ClosedShapeWithRemainderPreds {
                idx: *idx,
                remainder: Preds::new(remainder),
                declared: Preds::new(candidate_preds),
            });
        }
        check_expr_neigh(shape.triple_expr(), &values_ctx, node, shape, idx, typing)
    }

    pub(crate) fn check_node_shape_extends<R>(
        &self,
        idx: &ShapeLabelIdx,
        node: &Node,
        shape: &Shape,
        schema: &SchemaIR,
        rdf: &R,
        typing: &mut RefTyping,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        // trace!("check_node_shape_extends: node={node}, shape={idx}");

        // When some extended parent resolves to several alternatives (it contains a
        // ShapeOr), validate by trying every selection of one alternative per parent.
        // Parents with a single alternative keep the historical code path below.
        // See dev-docs/shex/feasibility-model.md §3-§4.
        let parent_alternatives: Vec<Vec<ExtendAlternative>> =
            shape.extends().iter().map(|e| schema.extend_alternatives(e)).collect();
        // A triple term constraint in a parent is a constraint of the selection too.
        if parent_alternatives.iter().any(|alts| alts.len() > 1) || constrains_triple_terms(shape, schema) {
            return self.check_node_shape_extends_selections(
                idx,
                node,
                shape,
                schema,
                rdf,
                typing,
                &parent_alternatives,
            );
        }

        let candidate_preds = Vec::from_iter(schema.get_preds_extends(idx));
        /*trace!(
            "Predicates in this shape with extends: [{}]",
            candidate_preds.iter().map(|p| p.to_string()).join(", ")
        );*/
        let (values, reminder) = self.neighs(node, candidate_preds.clone(), rdf)?;

        if let Some(remainder) = self.closed_remainder(node, shape, &candidate_preds, reminder, rdf)? {
            /*debug!(
                "Closed shape {idx} with extends has remainder preds: [{}]",
                reminder.iter().map(|p| p.to_string()).join(", ")
            );*/
            return fail(ValidatorError::ClosedShapeWithRemainderPreds {
                idx: *idx,
                remainder: Preds::new(remainder),
                declared: Preds::new(candidate_preds),
            });
        }
        /*if !reminder.is_empty() {
            debug!(
                "Shape {idx} has extra preds: [{}] but is not closed",
                reminder.iter().map(|p| p.to_string()).join(", ")
            );
        }*/
        /*debug!(
            "Neighs of {node} [{}]",
            values.iter().map(|(p, v)| format!("{p} {v}")).join(", ")
        );*/
        // One bucket per distinct transitive ancestor, each holding only that ancestor's
        // MAIN triple expression.  The map is keyed by ancestor, so a diamond's shared
        // ancestor appears exactly once and its constraints are satisfied by a single
        // allocation of the same triples, never demanded once per inheritance path.
        // An ancestor's remaining conjuncts (RESTRICTS-style constraints) are not
        // partition buckets competing for triples: they are validated after a partition
        // succeeds, against the triples the partition allocated to that ancestor and to
        // the ancestor's own ancestors (its "split", following jena-shex).
        let mut triple_exprs: HashMap<Option<ShapeLabelIdx>, Vec<Expr>> = HashMap::new();
        triple_exprs.insert(None, vec![shape.triple_expr().clone()]);
        let mut ancestor_constraints: Vec<(ShapeLabelIdx, Vec<ShapeLabelIdx>, Vec<Restriction>)> = Vec::new();
        for a in extends_closure(schema, shape.extends()) {
            if let Some((ncs, main, rest)) = schema.get_main_shape_constraints(&a) {
                // The ancestors whose split parts this ancestor's constraints may see:
                // the transitive extends closure of its main shape.
                let split_ancestors: Vec<ShapeLabelIdx> = main
                    .as_ref()
                    .map(|m| extends_closure(schema, m.extends()))
                    .unwrap_or_default();
                if let Some(main_shape) = main {
                    triple_exprs.insert(Some(a), vec![main_shape.triple_expr().clone()]);
                }
                let mut constraint_tes: Vec<Restriction> = Vec::new();
                let mut conjuncts_ok = true;
                for se in &rest {
                    conjuncts_ok = conjuncts_ok
                        && collect_constraint_exprs(schema, se, node, &mut constraint_tes, &mut HashSet::new());
                }
                for nc in &ncs {
                    let ctx =
                        SemanticActionContext::subject(node).with_registry(schema.semantic_actions_registry_arc());
                    conjuncts_ok = conjuncts_ok && nc.cond().matches(node, &ctx).is_ok();
                }
                if !conjuncts_ok {
                    return Ok(Either::Left(vec![ValidatorError::ShapeExtendsError {
                        node: Box::new(node.clone()),
                        shape: Box::new(shape.clone()),
                        idx: *idx,
                        extends: a,
                        errors: ValidatorErrors::new(vec![ValidatorError::TripleExprRefuted {
                            node: Box::new(node.clone()),
                            idx: a,
                        }]),
                    }]));
                }
                if !constraint_tes.is_empty() {
                    ancestor_constraints.push((a, split_ancestors, constraint_tes));
                }
            }
        }
        /*debug!(
            "Candidate triple exprs of {node}:\n{}",
            triple_exprs
                .iter()
                .map(|(maybe_label, te)| format!(
                    "   {} -> [{}]",
                    maybe_label.map(|l| l.to_string()).unwrap_or("_?".to_string()),
                    te.iter().map(|p| p.show_rbe_simplified()).join("\n")
                ))
                .join("\n")
        );*/
        let values = resolve_wildcard(values, triple_exprs.values().flatten());
        let values_ctx_raw = self.with_contexts(node, values, schema, rdf, typing)?;

        // Collect every triple-expression reachable from the parent shapes through the full
        // extends / ShapeAnd / ShapeRef hierarchy.  This is needed to distinguish two cases:
        //   (a) A triple that matches no leaf-bucket condition but IS covered by some transitive
        //       ancestor's condition.  These are validated by check_node_extends_main_shape
        //       (exhaustive semantics) and must be excluded from the partition to avoid spurious
        //       partition failures.
        //   (b) A triple that matches no leaf-bucket condition and is NOT covered by any ancestor
        //       either.  These are truly invalid and must remain so the partition correctly fails.
        let all_ancestor_exprs: Vec<Expr> = {
            let mut exprs = Vec::new();
            let mut visited = HashSet::new();
            for pi in triple_exprs.keys().filter_map(|k| *k) {
                exprs.extend(collect_all_exprs_for_shape(&pi, schema, &mut visited));
            }
            // Include None (the shape's own) bucket exprs as well
            if let Some(none_exprs) = triple_exprs.get(&None) {
                exprs.extend(none_exprs.iter().cloned());
            }
            exprs
        };

        let values_ctx: Vec<_> = values_ctx_raw
            .into_iter()
            .filter(|(pred, value, ctx)| {
                // Keep if the triple satisfies at least one leaf-bucket condition
                // (conservatively: Ref conditions count as matching for M^∈ placement).
                if matches_any_bucket(triple_exprs.values().flatten(), shape, pred, value, ctx, typing) {
                    return true;
                }
                // EXTRA predicate with no satisfying leaf → goes into M^∉, exclude from partition.
                if shape.is_extra(pred) {
                    return false;
                }
                // Triple is not needed by any leaf bucket.
                // Keep it only if it is also NOT covered by any ancestor (case b: truly invalid).
                // If it IS covered by an ancestor (case a), exclude it — the exhaustive check
                // in check_node_extends_main_shape already handles it.
                let covered_by_ancestor = all_ancestor_exprs.iter().any(|rbe| {
                    rbe.components()
                        .any(|(_, key, cond)| &key == pred && cond.matches(value, ctx).is_ok())
                });
                !covered_by_ancestor
            })
            .collect();

        let mut reasons_parents = Vec::new();
        tracing::trace!("Checking extends of shape {idx} for node {node}");
        for e in shape.extends() {
            tracing::trace!("Checking extends of shape {idx} for node {node} with extends {e}");
            let result_parents = self.check_node_extends_main_shape(node, e, shape, schema, rdf, typing)?;
            match result_parents {
                Either::Left(errors) => {
                    /*debug!(
                        "Main shape {idx} or some of its ancestors failed for node {node}\nErrors: {}\nTyping: {}",
                        errors.iter().map(|err| format!("{err}")).join(", "),
                        typing.iter().map(|(n, l)| format!("{n}@{l}")).join(", ")
                    );*/
                    return Ok(Either::Left(vec![ValidatorError::ShapeExtendsError {
                        node: Box::new(node.clone()),
                        shape: Box::new(shape.clone()),
                        idx: *idx,
                        extends: *e,
                        errors: ValidatorErrors::new(errors),
                    }]));
                },
                Either::Right(reasons) => {
                    /*debug!(
                        "Main shape {idx} and its ancestors succeeded for node {node}\nReasons: {}\nTyping: {}",
                        reasons.iter().map(|r| format!("{r}")).join(", "),
                        typing.iter().map(|(n, l)| format!("{n}@{l}")).join(", ")
                    );*/
                    reasons_parents.push(Reason::ShapeExtends {
                        node: node.clone(),
                        shape: Box::new(shape.clone()),
                        reasons: Reasons::new(reasons),
                    });
                },
            }
        }

        // Feasibility guard: refute in time linear in the expressions when some bucket
        // cannot be satisfied by any assignment of its candidate triples, instead of
        // enumerating partitions. Sound: candidate counts over-approximate any share.
        for rbes in triple_exprs.values() {
            for rbe in rbes {
                if !rbe.feasible_neighs(&values_ctx) {
                    return fail(ValidatorError::TripleExprRefuted {
                        node: Box::new(node.clone()),
                        idx: *idx,
                    });
                }
            }
        }

        let parts_iter = crate::class_partitions_iter(&values_ctx, &triple_exprs);
        let mut parts_peekable = parts_iter.peekable();
        if let Some(_parts) = parts_peekable.peek() {
            // There are some partitions to check, we will check them one by one until we find one that works or we exhaust all of them. We use peekable to avoid computing the first partition twice (once for the debug message and once for the loop). We could also compute the first partition before the loop and then use a regular iterator, but this way we avoid computing any partition if there are no partitions at all.
            /*debug!(
                "Some partition found for node {node} and shape {idx}, showing the first one:\n{}",
                parts
                    .iter()
                    .enumerate()
                    .map(|(npart, partition)| format!(" Part {npart}: {}\n", show_partition(partition)))
                    .join("\n")
            );*/

            let mut errors_in_partitions = Vec::new();
            for (npart, partition) in parts_peekable.enumerate() {
                let partition_display = create_partitions_display(&partition);
                //debug!("Partition {npart}: {}", partition_display);
                let mut ok_partition = true;
                let mut errors_in_loop = Vec::new();
                let mut reasons_in_loop = Vec::new();
                let mut allocated: HashMap<Option<ShapeLabelIdx>, Vec<_>> = HashMap::new();
                for (maybe_label, rbes, neighs_subset) in partition.iter() {
                    allocated.insert(*maybe_label, neighs_subset.clone());
                    let result = check_exprs_neigh(rbes, neighs_subset, node, shape, idx, typing)?;
                    match result {
                        Either::Right(reasons) => {
                            /*debug!(
                                " Part {npart}| Success component {}: neighs {}",
                                maybe_label.map(|l| l.to_string()).unwrap_or("[]".to_string()),
                                neighs_subset.iter().map(|(p, v, _ctx)| format!("{p} {v}")).join(", ")
                            );*/
                            reasons_in_loop.push(Reason::PartitionComponent {
                                maybe_label: *maybe_label,
                                node: node.clone(),
                                shape: Box::new(shape.clone()),
                                idx: *idx,
                                partition_idx: npart,
                                partition: partition_display.clone(),
                                neighs: neighs_subset.iter().map(|(p, v, _ctx)| format!("{p} {v}")).join(", "),
                                reasons: Reasons::new(reasons),
                            });
                        },
                        Either::Left(errs) => {
                            errors_in_loop.push(ValidatorError::PartitionComponentFailed {
                                maybe_label: *maybe_label,
                                node: Box::new(node.clone()),
                                shape: Box::new(shape.clone()),
                                idx: *idx,
                                partition_idx: npart,
                                partition: partition_display.clone(),
                                neighs: neighs_subset.iter().map(|(p, v, _ctx)| format!("{p} {v}")).join(", "),
                                errors: ValidatorErrors::new(errs),
                            });
                            ok_partition = false;
                            /*debug!(
                                " Part {npart}| Failed component {}: neighs {}",
                                maybe_label.map(|l| l.to_string()).unwrap_or("[]".to_string()),
                                neighs_subset.iter().map(|(p, v, _ctx)| format!("{p} {v}")).join(", ")
                            );*/
                            // We could collect errors here to provide more information about why the partition failed, but for now we just
                            // indicate that the partition failed without going into details about the failure of each triple expr
                            break;
                        },
                    }
                }
                if ok_partition {
                    // The ancestors' constraint conjuncts must hold over each ancestor's
                    // split: the triples this partition allocated to the ancestor and to
                    // the ancestor's own transitive ancestors.
                    'constraints: for (a, split_ancestors, constraint_tes) in &ancestor_constraints {
                        let mut constraint_neighs = allocated.get(&Some(*a)).cloned().unwrap_or_default();
                        for b in split_ancestors {
                            if let Some(more) = allocated.get(&Some(*b)) {
                                constraint_neighs.extend(more.iter().cloned());
                            }
                        }
                        for te in constraint_tes {
                            match check_exprs_neigh(
                                std::slice::from_ref(&te.expr),
                                &restricted_neighs(&constraint_neighs, te),
                                node,
                                shape,
                                idx,
                                typing,
                            )? {
                                Either::Right(_) => {},
                                Either::Left(errs) => {
                                    errors_in_loop.push(ValidatorError::ShapeExtendsError {
                                        node: Box::new(node.clone()),
                                        shape: Box::new(shape.clone()),
                                        idx: *idx,
                                        extends: *a,
                                        errors: ValidatorErrors::new(errs),
                                    });
                                    ok_partition = false;
                                    break 'constraints;
                                },
                            }
                        }
                    }
                }
                if ok_partition {
                    // debug!(" Part {npart}| Partition succeeded",);
                    return pass(Reason::ShapeExtends {
                        node: node.clone(),
                        shape: Box::new(shape.clone()),
                        reasons: Reasons::new(reasons_in_loop),
                    });
                }
                // debug!(" Part {npart}| Partition failed",);
                errors_in_partitions.push(ValidatorError::PartitionFailed {
                    node: Box::new(node.clone()),
                    shape: Box::new(shape.clone()),
                    idx: *idx,
                    partition: partition_display.clone(),
                    errors: ValidatorErrors::new(errors_in_loop),
                });
            }
            // If we exhaust all partitions, the shape fails
            // debug!(" Failed shape {idx}. All partitions failed",);
            fail(ValidatorError::ShapeFailed {
                node: Box::new(node.clone()),
                shape: Box::new(shape.clone()),
                idx: *idx,
                errors: errors_in_partitions,
            })
        } else {
            debug!("No partitions to check for node {node} and shape {idx}");
            fail(ValidatorError::ShapeFailedNoPartitions {
                node: Box::new(node.clone()),
                shape: Box::new(shape.clone()),
                idx: *idx,
            })
        }
    }

    /// Validates a shape with extends when some extended parent resolves to several
    /// alternatives: tries every selection of one alternative per parent until one
    /// conforms. See dev-docs/shex/feasibility-model.md §3-§4.
    fn check_node_shape_extends_selections<R>(
        &self,
        idx: &ShapeLabelIdx,
        node: &Node,
        shape: &Shape,
        schema: &SchemaIR,
        rdf: &R,
        typing: &mut RefTyping,
        parent_alternatives: &[Vec<ExtendAlternative>],
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        let mut selector = vec![0_usize; parent_alternatives.len()];
        let mut errors_selections = Vec::new();
        loop {
            // The current selection: one alternative per parent, merged (buckets deduplicated,
            // so an ancestor reached through several parents becomes a single bucket).
            let mut sigma = ExtendAlternative::default();
            for (i, alts) in parent_alternatives.iter().enumerate() {
                sigma = sigma.merge(&alts[selector[i]]);
            }
            match self.check_node_selection(idx, node, shape, schema, rdf, typing, &sigma)? {
                Either::Right(reasons) => {
                    return pass(Reason::ShapeExtends {
                        node: node.clone(),
                        shape: Box::new(shape.clone()),
                        reasons: Reasons::new(reasons),
                    });
                },
                Either::Left(errors) => errors_selections.extend(errors),
            }
            // Advance to the next selection
            let mut level = 0;
            loop {
                if level == selector.len() {
                    // All selections failed
                    return fail(ValidatorError::ShapeFailed {
                        node: Box::new(node.clone()),
                        shape: Box::new(shape.clone()),
                        idx: *idx,
                        errors: errors_selections,
                    });
                }
                selector[level] += 1;
                if selector[level] < parent_alternatives[level].len() {
                    break;
                }
                selector[level] = 0;
                level += 1;
            }
        }
    }

    /// Validates the node against one selection: the shape's own triple expression and the
    /// selection's bucket shapes must be satisfied by a partition of the selection-local
    /// neighbourhood, and the selection's constraints must hold for the node.
    fn check_node_selection<R>(
        &self,
        idx: &ShapeLabelIdx,
        node: &Node,
        shape: &Shape,
        schema: &SchemaIR,
        rdf: &R,
        typing: &mut RefTyping,
        sigma: &ExtendAlternative,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        // Partition buckets and matchable predicates are selection-local: an unselected
        // ShapeOr branch contributes no candidates, and CLOSED is judged against the
        // selected alphabet only.
        let mut bucket_exprs: HashMap<Option<ShapeLabelIdx>, Vec<Expr>> = HashMap::new();
        bucket_exprs.insert(None, vec![shape.triple_expr().clone()]);
        let mut candidate_preds = shape.preds();
        for b in sigma.bucket_shapes() {
            if let Some(ShapeExpr::Shape(bucket_shape)) = schema.find_shape_idx(b).map(ShapeExprInfo::expr) {
                bucket_exprs.insert(Some(*b), vec![bucket_shape.triple_expr().clone()]);
                for p in bucket_shape.preds() {
                    if !candidate_preds.contains(&p) {
                        candidate_preds.push(p);
                    }
                }
            }
        }

        let (values, reminder) = self.neighs(node, candidate_preds.clone(), rdf)?;
        if let Some(remainder) = self.closed_remainder(node, shape, &candidate_preds, reminder, rdf)? {
            return fail(ValidatorError::ClosedShapeWithRemainderPreds {
                idx: *idx,
                remainder: Preds::new(remainder),
                declared: Preds::new(candidate_preds),
            });
        }

        let values_ctx: Vec<_> = self
            .with_contexts(node, values, schema, rdf, typing)?
            .into_iter()
            .filter(|(pred, value, ctx)| {
                if matches_any_bucket(bucket_exprs.values().flatten(), shape, pred, value, ctx, typing) {
                    return true;
                }
                // EXTRA predicate with no satisfying leaf goes into M^∉; other non-matching
                // triples stay so the partition correctly fails (forced assignment).
                !shape.is_extra(pred)
            })
            .collect();

        // Feasibility guard: refute the selection in time linear in the expressions when
        // some bucket cannot be satisfied by any assignment of its candidate triples.
        // Sound: the per-component candidate counts over-approximate any partition's share.
        for rbes in bucket_exprs.values() {
            for rbe in rbes {
                if !rbe.feasible_neighs(&values_ctx) {
                    return Ok(Either::Left(vec![ValidatorError::TripleExprRefuted {
                        node: Box::new(node.clone()),
                        idx: *idx,
                    }]));
                }
            }
        }

        // The selection's constraint conjuncts.  Those expressible as triple expressions
        // are validated by split-constraint logic once a partition succeeds (below),
        // against the union of the triples the partition allocated to the buckets in the
        // constraint's scope — mirroring check_node_shape_extends.  NodeConstraint
        // conjuncts involve no triples and are checked against the node right away;
        // anything else (e.g. a NOT conjunct) keeps the whole-neighbourhood check.
        let mut reasons = Vec::new();
        let mut split_constraints: Vec<(ShapeLabelIdx, &[ShapeLabelIdx], Vec<Restriction>)> = Vec::new();
        for c in sigma.constraints() {
            let mut tes = Vec::new();
            match try_split_constraint(schema, c.expr(), node, &mut tes) {
                Some(true) => {
                    if !tes.is_empty() {
                        split_constraints.push((*c.expr(), c.scope(), tes));
                    }
                },
                Some(false) => {
                    return Ok(Either::Left(vec![ValidatorError::ShapeExtendsError {
                        node: Box::new(node.clone()),
                        shape: Box::new(shape.clone()),
                        idx: *idx,
                        extends: *c.expr(),
                        errors: ValidatorErrors::new(vec![ValidatorError::TripleExprRefuted {
                            node: Box::new(node.clone()),
                            idx: *c.expr(),
                        }]),
                    }]));
                },
                None => match self.check_node_constraint_expr(c.expr(), node, schema, rdf, typing)? {
                    Either::Left(errors) => {
                        return Ok(Either::Left(vec![ValidatorError::ShapeExtendsError {
                            node: Box::new(node.clone()),
                            shape: Box::new(shape.clone()),
                            idx: *idx,
                            extends: *c.expr(),
                            errors: ValidatorErrors::new(errors),
                        }]));
                    },
                    Either::Right(rs) => reasons.extend(rs),
                },
            }
        }

        // Partition search over the selection's buckets
        let parts_iter = crate::class_partitions_iter(&values_ctx, &bucket_exprs);
        let mut parts_peekable = parts_iter.peekable();
        if parts_peekable.peek().is_none() {
            return fail(ValidatorError::ShapeFailedNoPartitions {
                node: Box::new(node.clone()),
                shape: Box::new(shape.clone()),
                idx: *idx,
            });
        }
        let mut errors_in_partitions = Vec::new();
        for (npart, partition) in parts_peekable.enumerate() {
            let partition_display = create_partitions_display(&partition);
            let mut ok_partition = true;
            let mut errors_in_loop = Vec::new();
            let mut reasons_in_loop = Vec::new();
            let mut allocated: HashMap<Option<ShapeLabelIdx>, Vec<_>> = HashMap::new();
            for (maybe_label, rbes, neighs_subset) in partition.iter() {
                allocated.insert(*maybe_label, neighs_subset.clone());
                let result = check_exprs_neigh(rbes, neighs_subset, node, shape, idx, typing)?;
                match result {
                    Either::Right(rs) => {
                        reasons_in_loop.push(Reason::PartitionComponent {
                            maybe_label: *maybe_label,
                            node: node.clone(),
                            shape: Box::new(shape.clone()),
                            idx: *idx,
                            partition_idx: npart,
                            partition: partition_display.clone(),
                            neighs: neighs_subset.iter().map(|(p, v, _ctx)| format!("{p} {v}")).join(", "),
                            reasons: Reasons::new(rs),
                        });
                    },
                    Either::Left(errs) => {
                        errors_in_loop.push(ValidatorError::PartitionComponentFailed {
                            maybe_label: *maybe_label,
                            node: Box::new(node.clone()),
                            shape: Box::new(shape.clone()),
                            idx: *idx,
                            partition_idx: npart,
                            partition: partition_display.clone(),
                            neighs: neighs_subset.iter().map(|(p, v, _ctx)| format!("{p} {v}")).join(", "),
                            errors: ValidatorErrors::new(errs),
                        });
                        ok_partition = false;
                        break;
                    },
                }
            }
            if ok_partition {
                // Split-constraint validation: each constraint sees the union of the
                // triples this partition allocated to the buckets in its scope.
                'constraints: for (cidx, scope, tes) in &split_constraints {
                    let mut constraint_neighs = Vec::new();
                    for b in *scope {
                        if let Some(more) = allocated.get(&Some(*b)) {
                            constraint_neighs.extend(more.iter().cloned());
                        }
                    }
                    for te in tes {
                        let neighs = restricted_neighs(&constraint_neighs, te);
                        match check_exprs_neigh(std::slice::from_ref(&te.expr), &neighs, node, shape, idx, typing)? {
                            Either::Right(_) => {},
                            Either::Left(errs) => {
                                errors_in_loop.push(ValidatorError::ShapeExtendsError {
                                    node: Box::new(node.clone()),
                                    shape: Box::new(shape.clone()),
                                    idx: *idx,
                                    extends: *cidx,
                                    errors: ValidatorErrors::new(errs),
                                });
                                ok_partition = false;
                                break 'constraints;
                            },
                        }
                    }
                }
            }
            if ok_partition {
                reasons.extend(reasons_in_loop);
                return Ok(Either::Right(reasons));
            }
            errors_in_partitions.push(ValidatorError::PartitionFailed {
                node: Box::new(node.clone()),
                shape: Box::new(shape.clone()),
                idx: *idx,
                partition: partition_display.clone(),
                errors: ValidatorErrors::new(errors_in_loop),
            });
        }
        Ok(Either::Left(errors_in_partitions))
    }

    /// Evaluates a conjunct constraint of a selection directly, without relying on
    /// precomputed typing for anonymous sub-expressions.
    fn check_node_constraint_expr<R>(
        &self,
        cidx: &ShapeLabelIdx,
        node: &Node,
        schema: &SchemaIR,
        rdf: &R,
        typing: &mut RefTyping,
    ) -> Result<ValidationResult>
    where
        R: NeighsRDF + QueryRDF,
    {
        let Some(se) = schema.find_shape_idx(cidx).map(|info| info.expr().clone()) else {
            return pass(Reason::Empty { node: node.clone() });
        };
        match &se {
            ShapeExpr::NodeConstraint(nc) => {
                let ctx = SemanticActionContext::subject(node).with_registry(schema.semantic_actions_registry_arc());
                match nc.cond().matches(node, &ctx) {
                    Ok(_pending) => pass(Reason::NodeConstraint {
                        node: node.clone(),
                        nc: (**nc).clone(),
                    }),
                    Err(err) => fail(ValidatorError::RbeError(err)),
                }
            },
            ShapeExpr::Shape(s) => {
                if s.extends().is_empty() {
                    self.check_node_shape(cidx, node, s, schema, rdf, typing)
                } else {
                    self.check_node_shape_extends(cidx, node, s, schema, rdf, typing)
                }
            },
            ShapeExpr::ShapeNot { expr } => match self.check_node_constraint_expr(expr, node, schema, rdf, typing)? {
                Either::Left(errors) => pass(Reason::ShapeNot {
                    node: node.clone(),
                    shape_expr: se.clone(),
                    errors_evidences: ValidatorErrors::new(errors),
                }),
                Either::Right(rs) => fail(ValidatorError::ShapeNotError {
                    node: Box::new(node.clone()),
                    shape_expr: Box::new(se.clone()),
                    reasons: Reasons::new(rs),
                }),
            },
            ShapeExpr::ShapeAnd { exprs } => {
                let mut reasons = Vec::new();
                for e in exprs {
                    match self.check_node_constraint_expr(e, node, schema, rdf, typing)? {
                        Either::Left(errors) => return Ok(Either::Left(errors)),
                        Either::Right(rs) => reasons.extend(rs),
                    }
                }
                Ok(Either::Right(reasons))
            },
            ShapeExpr::ShapeOr { exprs } => {
                let mut errors = Vec::new();
                for e in exprs {
                    match self.check_node_constraint_expr(e, node, schema, rdf, typing)? {
                        Either::Right(reasons) => return Ok(Either::Right(reasons)),
                        Either::Left(errs) => errors.extend(errs),
                    }
                }
                Ok(Either::Left(errors))
            },
            ShapeExpr::Ref { idx } => self.check_node_constraint_expr(idx, node, schema, rdf, typing),
            ShapeExpr::TripleTerm(tt) => {
                let mut engine = self;
                Self::check_node_triple_term(&mut engine, node, &se, tt, schema, rdf, |engine, part, idx| {
                    engine.check_node_ref(part, idx, typing)
                })
            },
            ShapeExpr::Empty => pass(Reason::Empty { node: node.clone() }),
            ShapeExpr::External {} => self.check_node_shape_expr(cidx, node, &se, schema, rdf, typing),
        }
    }

    fn check_node_extends_main_shape<R>(
        &self,
        node: &Node,
        idx: &ShapeLabelIdx,
        shape: &Shape,
        schema: &SchemaIR,
        rdf: &R,
        typing: &mut RefTyping,
    ) -> Result<ValidationResult>
    where
        R: QueryRDF + NeighsRDF,
    {
        tracing::debug!("Checking node {node} against main shape {idx}, shape: {shape}");
        if let Some((ncs, maybe_main_shape, rest_exprs)) = schema.get_main_shape_constraints(idx) {
            tracing::debug!(
                "Main shape {idx} has node constraints: [{}], main shape: {}, rest exprs: [{}]",
                ncs.iter().map(ToString::to_string).join(", "),
                maybe_main_shape
                    .clone()
                    .map(|ms| ms.to_string())
                    .unwrap_or("None".to_owned()),
                rest_exprs.iter().map(ToString::to_string).join(", ")
            );
            let mut errors = Vec::new();
            let mut reasons = Vec::new();

            if let Some(main_shape) = maybe_main_shape {
                // For shapes with their own triple expression alongside extends (e.g.,
                // EXTENDS @<Parent> { <p> [4] }), validate the triple expression using
                // exhaustive semantics: pre-filter triples to those matching any component's
                // value condition, then check cardinality. This handles open shapes correctly
                // since extra values that don't match any constraint are simply ignored.
                // Skip this check for shapes with shape-reference value conditions (MatchCond::Ref),
                // which require the partition algorithm to correctly distribute triples.
                let main_preds = main_shape.preds();
                let no_shape_refs = main_shape
                    .triple_expr()
                    .components()
                    .all(|(_, _, cond)| !cond_has_ref(&cond));
                // Skip this shortcut when the ancestor's predicates overlap with the child
                // shape's own declared predicates. In that case a single triple can satisfy
                // both the ancestor's condition (e.g. a datatype constraint) and the child's
                // own, more specific condition (e.g. a value set), and how many triples go to
                // each side is exactly the counting problem the partition algorithm in
                // check_node_shape_extends solves; this exhaustive pre-filter cannot (it can
                // only keep-or-exclude a triple wholesale, not split a run of them between
                // the two buckets in the right proportions).
                let overlaps_child_preds = shape.preds().iter().any(|p| main_preds.contains(p));
                // The wildcard of the ancestor skips the predicates that the child mentions, which
                // are not known here.
                let has_wildcard = main_preds.iter().any(Pred::is_wildcard);
                if !main_preds.is_empty() && no_shape_refs && !overlaps_child_preds && !has_wildcard {
                    let (all_values, _) = self.neighs(node, main_preds, rdf)?;
                    let all_values_ctx = self.with_contexts(node, all_values, schema, rdf, typing)?;
                    // Keep only triples where the value satisfies some component's condition
                    let filtered: Vec<_> = all_values_ctx
                        .iter()
                        .filter(|(pred, value, ctx)| {
                            main_shape
                                .triple_expr()
                                .components()
                                .any(|(_, key, cond)| &key == pred && cond.matches(value, ctx).is_ok())
                        })
                        .cloned()
                        .collect();
                    match check_expr_neigh(main_shape.triple_expr(), &filtered, node, shape, idx, typing)? {
                        Either::Left(errs) => {
                            errors.push(ValidatorError::ParentShapeMainShapeFailed {
                                node: Box::new(node.clone()),
                                shape: Box::new(main_shape.clone()),
                                idx: *idx,
                                errors: ValidatorErrors::new(errs),
                            });
                        },
                        Either::Right(rs) => {
                            reasons.push(Reason::ParentShapeMainShapePassed {
                                node: node.clone(),
                                shape: Box::new(main_shape.clone()),
                                idx: *idx,
                                reasons: Reasons::new(rs),
                            });
                        },
                    }
                }
                // Recursively check node constraints and triple expressions through the
                // ancestor extends chain.
                for e in main_shape.extends() {
                    match self.check_node_extends_main_shape(node, e, &main_shape, schema, rdf, typing)? {
                        Either::Left(errs) => {
                            errors.push(ValidatorError::ParentShapeMainShapeFailed {
                                node: Box::new(node.clone()),
                                shape: Box::new(main_shape.clone()),
                                idx: *idx,
                                errors: ValidatorErrors::new(errs),
                            });
                        },
                        Either::Right(rs) => {
                            reasons.push(Reason::ParentShapeMainShapePassed {
                                node: node.clone(),
                                shape: Box::new(main_shape.clone()),
                                idx: *idx,
                                reasons: Reasons::new(rs),
                            });
                        },
                    }
                }
            }
            // We also validate the node constraints of the main shape
            for nc in ncs {
                match nc.cond().matches(
                    node,
                    &SemanticActionContext::subject(node).with_registry(schema.semantic_actions_registry_arc()),
                ) {
                    Ok(_pending) => {
                        reasons.push(Reason::ParentShapeNodeConstraint {
                            node: node.clone(),
                            idx: *idx,
                            nc: nc.clone(),
                        });
                    },
                    Err(error) => {
                        errors.push(ValidatorError::ParentShapeNodeConstraintFailed {
                            node: Box::new(node.clone()),
                            idx: *idx,
                            nc: Box::new(nc.clone()),
                            error: error.to_string(),
                        });
                    },
                }
            }
            // Validate NodeConstraints from ShapeRef AND-components (e.g. @<C> in a ShapeAnd).
            // Triple constraints in the referenced shape are already included in the partition's
            // triple_exprs (via get_triple_exprs → Ref.get_triple_exprs), so only the
            // NodeConstraint parts need to be checked here.
            for rest_se in &rest_exprs {
                if let ShapeExpr::Ref { idx: ref_idx } = rest_se
                    && let Some((ref_ncs, _, _)) = schema.get_main_shape_constraints(ref_idx)
                {
                    for nc in ref_ncs {
                        match nc.cond().matches(
                            node,
                            &SemanticActionContext::subject(node).with_registry(schema.semantic_actions_registry_arc()),
                        ) {
                            Ok(_) => {},
                            Err(error) => {
                                errors.push(ValidatorError::ParentShapeNodeConstraintFailed {
                                    node: Box::new(node.clone()),
                                    idx: *ref_idx,
                                    nc: Box::new(nc.clone()),
                                    error: error.to_string(),
                                });
                            },
                        }
                    }
                }
            }
            if errors.is_empty() {
                pass(Reason::ParentShapePassed {
                    node: node.clone(),
                    idx: *idx,
                    reasons: Reasons::new(reasons),
                })
            } else {
                fail(ValidatorError::ParentShapeFailed {
                    node: Box::new(node.clone()),
                    idx: *idx,
                    errors: ValidatorErrors::new(errors),
                })
            }
        } else {
            tracing::error!("No info for shape {idx}. This is non-extendable");
            fail(ValidatorError::ShapeExtendsNoMainShape {
                idx: *idx,
                node: Box::new(node.clone()),
            })
        }
    }

    fn cnv_iri<S>(&self, iri: S::IRI) -> Pred
    where
        S: NeighsRDF,
    {
        let iri_string = iri.as_str();
        let iri_s = iri!(iri_string);
        Pred::from(iri_s)
    }

    fn cnv_inverse_iri<S>(&self, iri: S::IRI) -> Pred
    where
        S: NeighsRDF,
    {
        let iri_string = iri.as_str();
        let iri_s = iri!(iri_string);
        Pred::new(iri_s, false)
    }

    fn cnv_object<S>(&self, term: &S::Term) -> Result<Node>
    where
        S: NeighsRDF,
    {
        let obj = term
            .clone()
            .try_into()
            .map_err(|_| ValidatorError::TermToRDFNodeFailed {
                term: format!("{term}"),
            })?;
        Ok(Node::from(obj))
    }

    /// Get the neighbours of a node for a list of predicates
    /// Returns a tuple (values, remainder) where:
    /// - values is a list of pairs (pred, node) where pred.is_direct() determines direction:
    ///   if true, node is the outgoing object; if false, node is the incoming subject
    /// - remainder is the list of outgoing predicates on the node not present in preds as direct predicates
    pub(crate) fn neighs<S>(&self, node: &Node, preds: Vec<Pred>, rdf: &S) -> Result<Neighs>
    where
        S: NeighsRDF,
    {
        let node_term = self.get_rdf_node(node, rdf);

        let (non_asserted_preds, asserted_preds): (Vec<&Pred>, Vec<&Pred>) =
            preds.iter().partition(|pred| pred.is_non_asserted());
        let (outgoing_preds, incoming_preds): (Vec<_>, Vec<_>) =
            asserted_preds.into_iter().partition(|pred| pred.is_direct());
        let outgoing_iris: Vec<S::IRI> = outgoing_preds.iter().map(|p| p.iri().clone().into()).collect();
        let incoming_iris: Vec<S::IRI> = incoming_preds.iter().map(|p| p.iri().clone().into()).collect();

        let mut result = Vec::new();
        let mut reminder_preds = Vec::new();

        if let Ok(subject) = S::term_as_subject(&node_term) {
            let (outgoing_arcs, reminder) = rdf
                .outgoing_arcs_from_list(&subject, &outgoing_iris)
                .map_err(|e| self.cnv_err::<S>(e))?;
            for (pred, values) in outgoing_arcs.into_iter() {
                for obj in values.into_iter() {
                    let pred_s = self.cnv_iri::<S>(pred.clone());
                    let object = self.cnv_object::<S>(&obj)?;
                    result.push((pred_s, object))
                }
            }
            for r in reminder {
                let iri_r = self.cnv_iri::<S>(r.clone());
                reminder_preds.push(iri_r);
            }
        }

        if !incoming_iris.is_empty() {
            let incoming_arcs = rdf
                .incoming_arcs_from_list(&node_term, &incoming_iris)
                .map_err(|e| self.cnv_err::<S>(e))?;
            for (pred, subjects) in incoming_arcs.into_iter() {
                for subj in subjects.into_iter() {
                    let pred_s = self.cnv_inverse_iri::<S>(pred.clone());
                    let subject_term: S::Term = subj.into();
                    let subject_node = self.cnv_object::<S>(&subject_term)?;
                    result.push((pred_s, subject_node))
                }
            }
        }

        self.record_read(node, &result)?;
        if !non_asserted_preds.is_empty() {
            let has_wildcard = non_asserted_preds.iter().any(|pred| pred.is_wildcard());
            for (pred, value) in self.reified(rdf)?.non_asserted(node) {
                let selected = if non_asserted_preds.contains(&pred) {
                    pred.clone()
                } else if has_wildcard && pred.is_direct() {
                    pred.as_wildcard()
                } else {
                    continue;
                };
                // The graph doesn't have this triple: what was read is its reifiers
                self.reifiers_of(node, &selected, value, rdf)?;
                result.push((selected, value.clone()));
            }
        }
        Ok((result, reminder_preds))
    }

    /// The triples that make a closed shape fail: those of `reminder`, the asserted ones, with
    /// `CLOSED`, and the non-asserted ones that no triple constraint mentions with
    /// `CLOSED NONASSERTED`. `None` if the shape permits them.
    fn closed_remainder<S>(
        &self,
        node: &Node,
        shape: &Shape,
        preds: &[Pred],
        reminder: Vec<Pred>,
        rdf: &S,
    ) -> Result<Option<Vec<Pred>>>
    where
        S: NeighsRDF,
    {
        let mut remainder = if shape.is_closed() { reminder } else { Vec::new() };
        if shape.is_closed_non_asserted() && !preds.iter().any(Pred::is_wildcard) {
            for (pred, _) in self.reified(rdf)?.non_asserted(node) {
                if pred.is_direct() && !preds.contains(pred) && !remainder.contains(pred) {
                    remainder.push(pred.clone());
                }
            }
        }
        Ok((!remainder.is_empty()).then_some(remainder))
    }

    /// The reifiers of the graph, which are read only once.
    fn reified<S>(&self, rdf: &S) -> Result<Arc<ReifiedTriples>>
    where
        S: NeighsRDF,
    {
        if let Some(reified) = self.reified.get() {
            return Ok(reified.clone());
        }
        let reified = ReifiedTriples::read(rdf).map_err(|error| ValidatorError::SRDFError { error })?;
        Ok(self.reified.get_or_init(|| Arc::new(reified)).clone())
    }

    /// The reifiers of the arc `(pred, value)` of `node`.
    fn reifiers_of<S>(&self, node: &Node, pred: &Pred, value: &Node, rdf: &S) -> Result<Vec<Node>>
    where
        S: NeighsRDF,
    {
        let Some(term) = reified::triple_term(node, pred, value) else {
            return Ok(Vec::new());
        };
        let reifiers = self.reified(rdf)?.reifiers(&term).to_vec();
        self.record_read(&term, &reifier_arcs(&reifiers))?;
        Ok(reifiers)
    }

    /// The arcs of `node` with the context of each one: its triple and, when a triple constraint
    /// can ask for them, its reifiers with the shapes that they conform to.
    fn with_contexts<S>(
        &self,
        node: &Node,
        arcs: Vec<(Pred, Node)>,
        schema: &SchemaIR,
        rdf: &S,
        typing: &RefTyping,
    ) -> Result<Vec<(Pred, Node, SemanticActionContext)>>
    where
        S: NeighsRDF,
    {
        let registry = schema.semantic_actions_registry_arc();
        let reifier_shapes = schema.reifier_shapes();
        arcs.into_iter()
            .map(|(pred, value)| {
                let mut ctx = SemanticActionContext::triple(node, &pred, &value).with_registry(registry.clone());
                if reifier_shapes.is_some() || pred.is_non_asserted() {
                    let reifiers = self
                        .reifiers_of(node, &pred, &value, rdf)?
                        .into_iter()
                        .map(|reifier| {
                            let shapes = reifier_shapes
                                .unwrap_or_default()
                                .iter()
                                .copied()
                                .filter(|idx| typing.contains(&(reifier.clone(), *idx)))
                                .collect();
                            (reifier, shapes)
                        })
                        .collect();
                    ctx = ctx.with_reifiers(reifiers);
                }
                Ok((pred, value, ctx))
            })
            .collect()
    }

    /// Pushes the arcs `neighs` read into the read sink, if one is installed:
    /// an outgoing arc as `(node, pred, value)`, an incoming one as
    /// `(value, pred, node)`.
    /// Also logs them, distinct and in reading order, when an invalid sink is
    /// installed, to tell the invalid triples apart once the validation ends.
    fn record_read(&self, node: &Node, arcs: &[(Pred, Node)]) -> Result<()> {
        let read_sink = self.config.read_sink();
        let log = self.config.invalid_sink().is_some();
        if read_sink.is_none() && !log {
            return Ok(());
        }
        let triples = arcs_to_triples(node, arcs)?;
        if log {
            self.read_log
                .lock()
                .map_err(|e| sink_failed(e.to_string()))?
                .extend(triples.iter().cloned());
        }
        match read_sink {
            Some(sink) => push_triples(sink, triples),
            None => Ok(()),
        }
    }

    /// Pushes the valid subgraph into the valid sink and the invalid one into the
    /// invalid sink, for those installed. The valid subgraph has the arcs matched
    /// by the conformant pairs checked so far, and by the pairs they rely on,
    /// transitively: a pair that turned out not to conform contributes nothing.
    /// The invalid subgraph has the triples read that are not in the valid one.
    pub(crate) fn record_valid(&self) -> Result<()> {
        let valid_sink = self.config.valid_sink();
        let invalid_sink = self.config.invalid_sink();
        if valid_sink.is_none() && invalid_sink.is_none() {
            return Ok(());
        }
        let mut valid = IndexSet::new();
        for (node, arcs) in self.valid_arcs() {
            valid.extend(arcs_to_triples(&node, &arcs)?);
        }
        if let Some(sink) = invalid_sink {
            let read = self.read_log.lock().map_err(|e| sink_failed(e.to_string()))?;
            push_triples(sink, read.iter().filter(|t| !valid.contains(*t)).cloned())?;
        }
        if let Some(sink) = valid_sink {
            push_triples(sink, valid)?;
        }
        Ok(())
    }

    /// The arcs, grouped by focus node, that justify the conformant pairs checked
    /// so far (see [`Reason::collect_matched`]), following the pairs they rely on.
    pub fn valid_arcs(&self) -> Vec<(Node, Vec<(Pred, Node)>)> {
        let mut queue: Vec<PosAtom> = self
            .checked
            .iter()
            .filter_map(|atom| match atom {
                Atom::Pos(pa) => Some(pa.clone()),
                Atom::Neg(_) => None,
            })
            .collect();
        queue.reverse();
        let mut visited = HashSet::new();
        let mut arcs = Vec::new();
        while let Some(pa) = queue.pop() {
            if !visited.insert(pa.clone()) {
                continue;
            }
            let mut refs = Vec::new();
            match self.typing.get(&pa) {
                Some(Either::Right(reasons)) => reasons.iter().for_each(|r| r.collect_matched(&mut arcs, &mut refs)),
                Some(Either::Left(_)) => continue,
                None => self
                    .find_reasons(&pa)
                    .iter()
                    .for_each(|r| r.collect_matched(&mut arcs, &mut refs)),
            }
            refs.reverse();
            queue.extend(refs.into_iter().filter(|r| !visited.contains(r)));
        }
        arcs
    }
}

/// Pushes `arcs` of `node` into `sink`: an outgoing arc as `(node, pred, value)`,
/// an incoming one as `(value, pred, node)`.
fn sink_failed(error: String) -> ValidatorError {
    ValidatorError::ReadSinkFailed { error }
}

/// The triples of `arcs` of `node`: an outgoing arc as `(node, pred, value)`, an
/// incoming one as `(value, pred, node)`.
fn arcs_to_triples(node: &Node, arcs: &[(Pred, Node)]) -> Result<Vec<oxrdf::Triple>> {
    let mut triples = Vec::with_capacity(arcs.len());
    // The graph doesn't have the non-asserted triples
    for (pred, value) in arcs.iter().filter(|(pred, _)| !pred.is_non_asserted()) {
        let (subject, object) = if pred.is_direct() { (node, value) } else { (value, node) };
        let subject: oxrdf::NamedOrBlankNode = subject
            .as_object()
            .clone()
            .try_into()
            .map_err(|e| sink_failed(format!("{e}")))?;
        let predicate: oxrdf::NamedNode = pred.iri().clone().into();
        let object: oxrdf::Term = object.as_object().clone().into();
        triples.push(oxrdf::Triple::new(subject, predicate, object));
    }
    Ok(triples)
}

/// The triples `reifier rdf:reifies term`, as arcs of `term`.
fn reifier_arcs(reifiers: &[Node]) -> Vec<(Pred, Node)> {
    let reifies = Pred::new(reified::rdf_reifies(), false);
    reifiers.iter().map(|r| (reifies.clone(), r.clone())).collect()
}

fn push_triples(sink: &rudof_rdf_sink::TriplesSink, triples: impl IntoIterator<Item = oxrdf::Triple>) -> Result<()> {
    let mut sink = sink.0.lock().map_err(|e| sink_failed(e.to_string()))?;
    for triple in triples {
        sink.push(triple).map_err(|e| sink_failed(e.to_string()))?;
    }
    Ok(())
}

impl Engine {
    fn cnv_err<S>(&self, err: S::Err) -> ValidatorError
    where
        S: NeighsRDF,
    {
        tracing::trace!("cnv_err: {err}");
        ValidatorError::SRDFError { error: err.to_string() }
    }

    fn get_rdf_node<S>(&self, node: &Node, _rdf: &S) -> S::Term
    where
        S: NeighsRDF,
    {
        match node.as_object() {
            Object::Iri(iri_s) => {
                let iri: S::IRI = iri_s.clone().into();
                iri.into().into()
            },
            Object::BlankNode(id) => {
                let bnode: S::BNode = BlankNode::new(id);
                bnode.into()
            },
            Object::Literal(lit) => {
                let lit: S::Literal = lit.clone().into();
                let term: S::Term = lit.into();
                term
            },
            Object::Triple { .. } => node.as_object().clone().into(),
        }
    }

    pub fn insert_pending(&mut self, atom: &Atom) {
        self.pending.insert((*atom).clone());
    }
}

/// The shapes that `references` has for an arc with the predicate `pred`. Which of the
/// non-asserted triples the wildcard selects depends on the shape, so its shapes count for all of
/// them.
fn refs_of<'a>(
    references: &'a HashMap<Pred, Vec<ShapeLabelIdx>>,
    pred: &Pred,
) -> impl Iterator<Item = ShapeLabelIdx> + use<'a> {
    let wildcard = (pred.is_non_asserted() && !pred.is_wildcard())
        .then(|| references.get(&Pred::wildcard()))
        .flatten();
    let own = references.get(pred);
    own.into_iter().chain(wildcard).flatten().copied()
}

/// The subject and the object of a triple term, with the shapes that `tt` has for them.
fn triple_term_parts(
    tt: &TripleTermExpr,
    subject: &IriOrBlankNode,
    object: &Object,
) -> impl Iterator<Item = (&'static str, Node, ShapeLabelIdx)> {
    let subject = tt.subject.map(|idx| ("subject", reified::subject_node(subject), idx));
    let object = tt.object.map(|idx| ("object", Node::from(object.clone()), idx));
    subject.into_iter().chain(object)
}

/// Whether a base of `shape` has a constraint on a triple term, like in `{ } AND TRIPLE`.
fn constrains_triple_terms(shape: &Shape, schema: &SchemaIR) -> bool {
    shape
        .extends()
        .iter()
        .filter_map(|e| schema.find_shape_idx(e))
        .any(|info| !info.expr().triple_terms(schema).is_empty())
}

/// Gives to the wildcard the non-asserted triples that no expression of `exprs` mentions.
///
/// The predicates that a shape asks for include those of the `AND` parts of its bases. They only
/// restrict the triples of the base, so they don't take a triple from the wildcard.
fn resolve_wildcard<'a>(arcs: Vec<(Pred, Node)>, exprs: impl Iterator<Item = &'a Expr>) -> Vec<(Pred, Node)> {
    let keys: HashSet<&Pred> = exprs.flat_map(Expr::keys).collect();
    arcs.into_iter()
        .map(|(pred, value)| (wildcard_unless_mentioned(pred, &keys), value))
        .collect()
}

/// A shape in an `AND` part of a base, which only restricts the triples of the base.
struct Restriction {
    expr: Expr,
    closed: bool,
    closed_non_asserted: bool,
}

impl Restriction {
    fn new(shape: &Shape) -> Self {
        Restriction {
            expr: shape.triple_expr().clone(),
            closed: shape.is_closed(),
            closed_non_asserted: shape.is_closed_non_asserted(),
        }
    }

    /// Whether the restriction has no triple constraint for `pred` and ignores it.
    fn ignores(&self, pred: &Pred, keys: &HashSet<&Pred>) -> bool {
        let closed = if pred.is_non_asserted() {
            self.closed_non_asserted
        } else {
            self.closed
        };
        !keys.contains(pred) && !(closed && pred.is_direct())
    }
}

/// The triples of a base that `restriction` checks: those that it mentions, and those that make it
/// fail if it is closed. A triple that the wildcard of the base accepts can be one of
/// `NONASSERTED :p` here.
fn restricted_neighs(
    neighs: &[(Pred, Node, SemanticActionContext)],
    restriction: &Restriction,
) -> Vec<(Pred, Node, SemanticActionContext)> {
    let keys: HashSet<&Pred> = restriction.expr.keys().collect();
    neighs
        .iter()
        .map(|(pred, value, ctx)| {
            let pred = if pred.is_wildcard() {
                Pred::non_asserted(pred.iri().clone(), true)
            } else {
                pred.clone()
            };
            (wildcard_unless_mentioned(pred, &keys), value.clone(), ctx.clone())
        })
        .filter(|(pred, _, _)| !restriction.ignores(pred, &keys))
        .collect()
}

fn wildcard_unless_mentioned(pred: Pred, keys: &HashSet<&Pred>) -> Pred {
    let by_wildcard =
        pred.is_non_asserted() && pred.is_direct() && !keys.contains(&pred) && keys.contains(&Pred::wildcard());
    if by_wildcard { pred.as_wildcard() } else { pred }
}

/// Recursively collects every `Expr` (triple-expression RbeTable) reachable from `idx` by
/// traversing ShapeAnd components, ShapeRef references, and extends chains.  This gives the
/// complete set of conditions declared anywhere in the shape hierarchy rooted at `idx`, which
/// is used to decide whether a particular triple is "covered" by the extends chain (and thus
/// handled by check_node_extends_main_shape's exhaustive semantics) or truly undeclared.
fn collect_all_exprs_for_shape(
    idx: &ShapeLabelIdx,
    schema: &SchemaIR,
    visited: &mut HashSet<ShapeLabelIdx>,
) -> Vec<Expr> {
    if !visited.insert(*idx) {
        return vec![];
    }
    if let Some(info) = schema.find_shape_idx(idx) {
        match info.expr() {
            ShapeExpr::Shape(shape) => {
                let mut exprs = vec![shape.triple_expr().clone()];
                for e in shape.extends() {
                    exprs.extend(collect_all_exprs_for_shape(e, schema, visited));
                }
                exprs
            },
            ShapeExpr::ShapeAnd { exprs } => exprs
                .iter()
                .flat_map(|e| collect_all_exprs_for_shape(e, schema, visited))
                .collect(),
            ShapeExpr::Ref { idx: ref_idx } => collect_all_exprs_for_shape(ref_idx, schema, visited),
            _ => vec![],
        }
    } else {
        vec![]
    }
}

/// Classify a selection constraint for split-constraint validation.  Returns
/// `Some(true)` with the constraint's triple expressions pushed onto `out` when the
/// (dereferenced) expression is expressible as triple expressions over its split scope
/// — a Shape without extends, a NodeConstraint (checked against the node immediately),
/// or a conjunction of such.  `Some(false)` reports a NodeConstraint the node fails.
/// `None` means the constraint is not split-validatable (e.g. a negation or a shape
/// with its own extends) and must keep the whole-neighbourhood check.
fn try_split_constraint(
    schema: &SchemaIR,
    cidx: &ShapeLabelIdx,
    node: &Node,
    out: &mut Vec<Restriction>,
) -> Option<bool> {
    match schema.find_shape_idx(cidx).map(ShapeExprInfo::expr) {
        Some(ShapeExpr::Shape(s)) if s.extends().is_empty() => {
            out.push(Restriction::new(s));
            Some(true)
        },
        Some(ShapeExpr::NodeConstraint(nc)) => {
            let ctx = SemanticActionContext::subject(node).with_registry(schema.semantic_actions_registry_arc());
            Some(nc.cond().matches(node, &ctx).is_ok())
        },
        Some(ShapeExpr::Ref { idx }) => try_split_constraint(schema, idx, node, out),
        Some(ShapeExpr::ShapeAnd { exprs }) => {
            let mark = out.len();
            for e in exprs {
                match try_split_constraint(schema, e, node, out) {
                    Some(true) => {},
                    Some(false) => return Some(false),
                    None => {
                        out.truncate(mark);
                        return None;
                    },
                }
            }
            Some(true)
        },
        _ => None,
    }
}

/// Collect the triple expressions contributed by an ancestor's constraint conjunct:
/// Shapes contribute their triple expression, references are dereferenced (recursing
/// into conjunctions), and NodeConstraints are checked against the node immediately —
/// a failing one makes the whole collection report false.
///
/// `visited` holds the references already followed: a shape that refers to itself
/// (`:B @:B AND { :p . }`) is collected once, and the reference back to it is assumed
/// to hold, as in the greatest fixpoint used for recursive references in `prove`.
fn collect_constraint_exprs(
    schema: &SchemaIR,
    se: &ShapeExpr,
    node: &Node,
    out: &mut Vec<Restriction>,
    visited: &mut HashSet<ShapeLabelIdx>,
) -> bool {
    match se {
        ShapeExpr::Shape(s) => {
            out.push(Restriction::new(s));
            true
        },
        ShapeExpr::NodeConstraint(nc) => {
            let ctx = SemanticActionContext::subject(node).with_registry(schema.semantic_actions_registry_arc());
            nc.cond().matches(node, &ctx).is_ok()
        },
        ShapeExpr::Ref { idx } if !visited.insert(*idx) => true,
        ShapeExpr::Ref { idx } => match schema.get_main_shape_constraints(idx) {
            Some((ncs, main, rest)) => {
                for nc in &ncs {
                    let ctx =
                        SemanticActionContext::subject(node).with_registry(schema.semantic_actions_registry_arc());
                    if nc.cond().matches(node, &ctx).is_err() {
                        return false;
                    }
                }
                if let Some(m) = main {
                    out.push(Restriction::new(&m));
                }
                rest.iter()
                    .all(|r| collect_constraint_exprs(schema, r, node, out, visited))
            },
            None => true,
        },
        _ => true,
    }
}

/// The transitive EXTENDS closure of `roots`, deduplicated (a diamond's shared ancestor
/// appears once) and traversed through ShapeAnd declarations via their main conjunct —
/// the schema's inheritance graph records no edges for ShapeAnd declarations, so
/// SchemaIR::parents stops at them.
fn extends_closure(schema: &SchemaIR, roots: &[ShapeLabelIdx]) -> Vec<ShapeLabelIdx> {
    let mut result: Vec<ShapeLabelIdx> = Vec::new();
    let mut queue: Vec<ShapeLabelIdx> = roots.to_vec();
    while let Some(a) = queue.pop() {
        if result.contains(&a) {
            continue;
        }
        result.push(a);
        if let Some((_ncs, Some(main), _rest)) = schema.get_main_shape_constraints(&a) {
            for e in main.extends() {
                if !result.contains(e) {
                    queue.push(*e);
                }
            }
        }
    }
    result
}

/// Whether `se` only combines other shapes (AND/OR/NOT/reference), or is about the parts of a
/// triple term, so it can be checked without the neighbourhood of the node.
fn is_connective(se: &ShapeExpr) -> bool {
    matches!(
        se,
        ShapeExpr::ShapeAnd { .. }
            | ShapeExpr::ShapeOr { .. }
            | ShapeExpr::ShapeNot { .. }
            | ShapeExpr::Ref { .. }
            | ShapeExpr::TripleTerm(_)
    )
}

/// Runs a nested proof with enough stack. A proof recurses once per reference it
/// follows, so its depth grows with the length of the reference chains in the
/// data (thousands of nodes in a long `ex:knows` cycle), which overflows a fixed
/// thread stack (1 MiB for the main thread on Windows). The stack grows on the
/// heap instead, in 8 MiB segments, whenever less than 256 KiB are left.
#[cfg(not(target_family = "wasm"))]
fn prove_deeper<T>(proof: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(256 * 1024, 8 * 1024 * 1024, proof)
}

#[cfg(target_family = "wasm")]
fn prove_deeper<T>(proof: impl FnOnce() -> T) -> T {
    proof()
}

fn pass(reason: Reason) -> Result<ValidationResult> {
    Ok(Either::Right(vec![reason]))
}

fn fail(err: ValidatorError) -> Result<ValidationResult> {
    Ok(Either::Left(vec![err]))
}

fn check_exprs_neigh(
    exprs: &[Expr],
    neighs: &[(Pred, Node, SemanticActionContext)],
    node: &Node,
    shape: &Shape,
    idx: &ShapeLabelIdx,
    typing: &RefTyping,
) -> Result<ValidationResult> {
    let mut matched = Matched::default();
    for rbe in exprs.iter() {
        match check_expr_neigh(rbe, neighs, node, shape, idx, typing)? {
            Either::Left(errors) => {
                return fail(ValidatorError::ShapeFailed {
                    node: Box::new(node.clone()),
                    shape: Box::new(shape.clone()),
                    idx: *idx,
                    errors,
                });
            },
            Either::Right(reasons) => {
                for reason in reasons {
                    if let Reason::Shape { matched: m, .. } = reason {
                        matched.extend(m);
                    }
                }
            },
        }
    }
    pass(Reason::Shape {
        node: node.clone(),
        shape: Box::new(shape.clone()),
        idx: *idx,
        matched,
    })
}

/// What a successful match of a triple expression against `neighs` used: all the arcs, as the
/// expression is matched against the whole bag, the shapes `refs` of their values, and the
/// reifiers of the arcs that need them with the shapes of their blocks.
fn matched(
    expr: &Expr,
    neighs: &[(Pred, Node, SemanticActionContext)],
    node: &Node,
    refs: Vec<(Node, ShapeLabelIdx)>,
) -> Matched {
    let mut matched = Matched {
        arcs: neighs.iter().map(|(p, v, _)| (p.clone(), v.clone())).collect(),
        refs,
        reifiers: Vec::new(),
    };
    for (pred, value, ctx) in neighs.iter().filter(|(_, _, ctx)| !ctx.reifiers().is_empty()) {
        let mut uses_reifiers = pred.is_non_asserted();
        for (_, _, cond) in expr.components().filter(|(_, key, _)| key == pred) {
            if let Some(blocks) = cond_reifier_blocks(&cond)
                && cond.matches(value, ctx).is_ok()
                && let Some(assigned) = reifier_block::assign(blocks, ctx.reifiers())
            {
                uses_reifiers = true;
                for ((reifier, _), block) in ctx.reifiers().iter().zip(assigned) {
                    matched
                        .refs
                        .extend(blocks[block].shape().map(|shape| (reifier.clone(), shape)));
                }
                break;
            }
        }
        if uses_reifiers && let Some(term) = reified::triple_term(node, pred, value) {
            matched
                .reifiers
                .extend(ctx.reifiers().iter().map(|(r, _)| (term.clone(), r.clone())));
        }
    }
    matched
}

fn check_expr_neigh(
    expr: &Expr,
    neighs: &[(Pred, Node, SemanticActionContext)],
    node: &Node,
    shape: &Shape,
    idx: &ShapeLabelIdx,
    typing: &RefTyping,
) -> Result<ValidationResult> {
    /*trace!(
        "Checking expr {} with neighs: [{}]",
        expr,
        neighs.iter().map(|(p, o, _ctx)| format!("{p} {o}")).join(", ")
    );*/
    let mut result_iter = expr.matches(neighs.to_vec())?;
    let first_result = result_iter.next();
    if first_result.is_none() {
        /*debug!(
            "expr {expr} produced no candidates for neighs: [{}]",
            neighs.iter().map(|(p, o, _ctx)| format!("{p} {o}")).join(", ")
        );*/
        let mut reasons: Vec<NoMatchReason> = result_iter
            .failed_candidates()
            .iter()
            .map(
                |(candidate, predicate, value, component, error)| NoMatchReason::ConditionFailed {
                    candidate: candidate.clone(),
                    predicate: predicate.clone(),
                    value: value.clone(),
                    error: error.clone(),
                    constraint: constraint_ref(expr, component.as_ref()),
                },
            )
            .collect();
        for (candidate, err) in result_iter.failed_cardinality() {
            match expr.cardinality_violations(err) {
                Ok(violations) => {
                    for (component, predicate, expected, current) in violations {
                        reasons.push(NoMatchReason::CardinalityFailed {
                            candidate: candidate.clone(),
                            predicate,
                            expected,
                            current,
                            constraint: constraint_ref(expr, Some(&component)),
                        });
                    }
                },
                Err(detail) => reasons.push(NoMatchReason::Other {
                    candidate: candidate.clone(),
                    detail,
                }),
            }
        }
        return fail(ValidatorError::NoMatchesFound {
            node: Box::new(node.clone()),
            shape: Box::new(shape.clone()),
            idx: *idx,
            reasons,
        });
    }
    let mut errors = Vec::new();
    for result in first_result.into_iter().chain(result_iter.by_ref()) {
        /*trace!(
            "Result of {expr} with neighs: {}: {:?}",
            neighs.iter().map(|(p, o, _ctx)| format!("{p} {o}")).join(", "),
            result
        );*/
        match result {
            Ok(pending_values) => {
                if !pending_values.is_empty() {
                    /*tracing::trace!(
                        "Pending values for expr {expr} with neighs: [{}]:\n{pending_values}",
                        neighs.iter().map(|(p, o, _ctx)| format!("{p} {o}")).join(", "),
                    );*/
                    let mut failed_pending = Vec::new();
                    // Check if all pending values are in typing
                    for (n, idx, ks) in pending_values.iter_vr() {
                        let pair = (n.clone(), *idx);
                        if !typing.contains(&pair) {
                            /*tracing::trace!(
                                "Pending value ({},{}) is not in typing, keys: [{}]",
                                n.clone(),
                                *idx,
                                ks.iter().map(|k| k.to_string()).join(", ")
                            );*/
                            failed_pending.push((
                                n.clone(),
                                *idx,
                                ks.iter().cloned().collect::<Vec<_>>(),
                                without_nested_references(typing.errors_for(&pair)),
                            ))
                            // TODO: if (stop_at_first) break
                            // We don't need to compute all the failed pending values once we find the first pair
                        }
                    }
                    if failed_pending.is_empty() {
                        //tracing::trace!("All pending values were in typing {pending_values}");
                        return pass(Reason::Shape {
                            node: node.clone(),
                            shape: Box::new(shape.clone()),
                            idx: *idx,
                            matched: matched(
                                expr,
                                neighs,
                                node,
                                pending_values.iter_vr().map(|(n, idx, _)| (n.clone(), *idx)).collect(),
                            ),
                        });
                    }
                    /*tracing::trace!(
                        "Failed pending values: {}",
                        failed_pending
                            .iter()
                            .map(|(n, idx, _ks)| format!("{n}@{idx}"))
                            .join(", ")
                    );*/
                    errors.push(ValidatorError::FailedPending {
                        failed_pending: failed_pending.clone(),
                    })
                } else {
                    // No Pending values
                    return pass(Reason::Shape {
                        node: node.clone(),
                        shape: Box::new(shape.clone()),
                        idx: *idx,
                        matched: matched(expr, neighs, node, Vec::new()),
                    });
                }
            },
            Err(err) => {
                // debug!("Result with error: {err}");
                // The failing candidate's (predicate, value) pair is recorded in
                // `failed_candidates` as soon as its condition is checked (see
                // `IterCartesianProduct::next` in rbe_table.rs), even though we
                // bailed out here instead of exhausting the iterator. Recover it
                // so the reported error can name the node and property involved,
                // not just the bare condition failure.
                if let Some((candidate, predicate, value, component, error)) = result_iter.failed_candidates().last() {
                    return fail(ValidatorError::NoMatchesFound {
                        node: Box::new(node.clone()),
                        shape: Box::new(shape.clone()),
                        idx: *idx,
                        reasons: vec![NoMatchReason::ConditionFailed {
                            candidate: candidate.clone(),
                            predicate: predicate.clone(),
                            value: value.clone(),
                            error: error.clone(),
                            constraint: constraint_ref(expr, component.as_ref()),
                        }],
                    });
                }
                // No neighbour could be given to any triple constraint: report the triple
                // constraints that needed one, as cardinality failures, instead of the bare
                // "no candidates" of the matcher.
                if matches!(
                    err,
                    RbeError::EmptyCandidatesNoValues { .. } | RbeError::EmptyCandidates { .. }
                ) && let Ok(violations) = expr.violations_without_values()
                    && !violations.is_empty()
                {
                    let reasons = violations
                        .into_iter()
                        .map(
                            |(component, predicate, expected, current)| NoMatchReason::CardinalityFailed {
                                candidate: Vec::new(),
                                predicate,
                                expected,
                                current,
                                constraint: constraint_ref(expr, Some(&component)),
                            },
                        )
                        .collect();
                    return fail(ValidatorError::NoMatchesFound {
                        node: Box::new(node.clone()),
                        shape: Box::new(shape.clone()),
                        idx: *idx,
                        reasons,
                    });
                }
                return fail(ValidatorError::RbeError(err));
            },
        }
    }
    // If we reach this point, all results have been processed and all of them have pending values that are not in typing, so the shape failed
    // We can collect all the failed pending values from all the results and return them as errors
    /*debug!(
        "expr failed {expr} with neighs: [{}]. No matching found. Errors: [{}]",
        neighs.iter().map(|(p, o, _ctx)| format!("{p} {o}")).join(", "),
        errors.iter().map(|e| format!("{e}")).join(", ")
    );*/
    fail(ValidatorError::ShapeFailed {
        node: Box::new(node.clone()),
        shape: Box::new(shape.clone()),
        idx: *idx,
        errors,
    })
}

/// The triple constraint `component` of `expr` is, named by the shape `expr` belongs to.
fn constraint_ref(expr: &Expr, component: Option<&Component>) -> Option<ConstraintRef> {
    Some((*expr.owner()?, *component?))
}

type PartitionInfo = (
    Option<ShapeLabelIdx>,
    Vec<Expr>,
    Vec<(Pred, Node, SemanticActionContext)>,
);

/*
fn show_partition(partition: &PartitionInfo) -> String {
    let (maybe_label, _rbes, neighs_subset) = partition;
    let label_str = maybe_label.map(|l| l.to_string()).unwrap_or("[]".to_string());
    let neighs_str = neighs_subset.iter().map(|(p, o, _ctx)| format!("{p} {o}")).join(", ");
    format!("{} -> [{}]", label_str, neighs_str)
}

fn show_result(
    result: &Either<Vec<ValidatorError>, Vec<Reason>>,
    nodes_prefixmap: &PrefixMap,
    schema: &SchemaIR,
    width: usize,
) -> Result<String> {
    match result {
        Either::Left(errors) => {
            let es: Vec<Result<String>> = errors
                .iter()
                .map(|e| {
                    e.show_qualified(nodes_prefixmap, schema, width)
                        .map_err(ValidatorError::PrefixMapError)
                })
                .collect();
            let vs: Vec<String> = es.into_iter().collect::<Result<Vec<_>>>()?;
            Ok(vs.join(", "))
        },
        Either::Right(reasons) => {
            let rs: Vec<Result<String>> = reasons
                .iter()
                .map(|r| {
                    r.show_qualified(nodes_prefixmap, schema, width)
                        .map_err(ValidatorError::PrefixMapError)
                })
                .collect();
            let vs: Vec<String> = rs.into_iter().collect::<Result<Vec<_>>>()?;
            Ok(vs.join(", "))
        },
    }
}*/

fn create_partitions_display(ps: &[PartitionInfo]) -> PartitionsDisplay {
    let partitions_display: Vec<PartitionDisplay> = ps
        .iter()
        .map(|(maybe_label, rbes, neighs_subset)| PartitionDisplay::new(*maybe_label, rbes, neighs_subset))
        .collect();
    PartitionsDisplay::new(&partitions_display)
}

fn check_start_acts(start_acts: &[SemAct], _node: &Node, _idx: &ShapeLabelIdx, schema: &SchemaIR) -> Result<bool> {
    let registry = schema.semantic_actions_registry();
    let context = SemanticActionContext::new_start_act_context().with_registry(schema.semantic_actions_registry_arc());
    for act in start_acts {
        let parameter = act.code().map(String::as_str);
        let result = registry.run_action(act.name(), parameter, &context);
        if let Err(err) = result {
            tracing::error!("Start action {act} failed with error: {err}");
            return Ok(false);
        }
    }
    Ok(true)
}

/// Returns true if a MatchCond contains a shape reference (MatchCond::Ref),
/// which means the condition delegates to a shape's typing check rather than
/// directly verifying a value set.
fn cond_has_ref(cond: &MatchCond<Pred, Node, ShapeLabelIdx, SemanticActionContext, CondKind>) -> bool {
    match cond {
        MatchCond::Ref(_) => true,
        MatchCond::And(vs) => vs.iter().any(cond_has_ref),
        MatchCond::Single(_) => false,
    }
}

/// Returns true if `(pred, value)` satisfies at least one leaf condition in `expr`.
///
/// For `MatchCond::Ref` leaves (shape references, but also compound value
/// expressions such as `NOT [...]`, which compile to references) the value is
/// excluded only when `typing` says the referenced shape definitely failed for
/// it; otherwise it is kept in M^∈ conservatively and the RBE / pending-typing
/// path decides.
fn matches_any_leaf(expr: &Expr, pred: &Pred, value: &Node, ctx: &SemanticActionContext, typing: &RefTyping) -> bool {
    for (_, key, cond) in expr.components() {
        if &key != pred {
            continue;
        }
        if let Ok(pending) = cond.matches(value, ctx) {
            let refuted = pending
                .iter_vr()
                .any(|(n, idx, _)| typing.is_failed(&(n.clone(), *idx)));
            if !refuted {
                return true;
            }
        }
    }
    false
}

/// Whether a triple can go to one of the triple expressions `exprs` of a shape with `EXTENDS`.
///
/// A condition with a reference counts as a match, and the partition decides. But a triple of an
/// `EXTRA` predicate is permitted when it matches nothing, so there `typing` tells which
/// references fail.
fn matches_any_bucket<'a>(
    mut exprs: impl Iterator<Item = &'a Expr>,
    shape: &Shape,
    pred: &Pred,
    value: &Node,
    ctx: &SemanticActionContext,
    typing: &RefTyping,
) -> bool {
    if shape.is_extra(pred) {
        return exprs.any(|expr| matches_any_leaf(expr, pred, value, ctx, typing));
    }
    exprs.any(|expr| {
        expr.components()
            .any(|(_, key, cond)| &key == pred && (cond_has_ref(&cond) || cond.matches(value, ctx).is_ok()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ValidatorConfig;
    use rudof_iri::IriS;
    use rudof_rdf::rdf_core::RDFFormat;
    use rudof_rdf::rdf_impl::{OxigraphInMemory, ReaderMode};

    // :alice :knows :bob .
    // :carol :knows :alice .
    // :alice :age  30 .       (outgoing pred not requested in some tests)
    const TEST_GRAPH: &str = r#"
        prefix : <http://example.org/>
        :alice :knows :bob .
        :carol :knows :alice .
        :alice :age 30 .
    "#;

    fn make_graph() -> OxigraphInMemory {
        OxigraphInMemory::from_str(TEST_GRAPH, &RDFFormat::Turtle, None, &ReaderMode::Strict).unwrap()
    }

    fn engine() -> Engine {
        Engine::new(&ValidatorConfig::default())
    }

    fn alice() -> Node {
        Node::iri(IriS::new_unchecked("http://example.org/alice"))
    }

    fn bob() -> Node {
        Node::iri(IriS::new_unchecked("http://example.org/bob"))
    }

    fn carol() -> Node {
        Node::iri(IriS::new_unchecked("http://example.org/carol"))
    }

    fn pred_knows_direct() -> Pred {
        Pred::new(IriS::new_unchecked("http://example.org/knows"), true)
    }

    fn pred_knows_inverse() -> Pred {
        Pred::new(IriS::new_unchecked("http://example.org/knows"), false)
    }

    fn pred_age_direct() -> Pred {
        Pred::new(IriS::new_unchecked("http://example.org/age"), true)
    }

    // Requesting only a direct predicate returns matching outgoing arcs;
    // the remainder contains all other outgoing predicates on the node.
    #[test]
    fn test_neighs_direct_pred() {
        let (values, remainder) = engine()
            .neighs(&alice(), vec![pred_knows_direct()], &make_graph())
            .unwrap();

        assert_eq!(values.len(), 1);
        assert!(values.contains(&(pred_knows_direct(), bob())));
        // :age is an outgoing pred of alice that was not requested
        assert_eq!(remainder.len(), 1);
        assert!(remainder.contains(&pred_age_direct()));
    }

    // Requesting only an inverse predicate returns matching incoming arcs
    // with is_direct = false; all outgoing preds go to the remainder.
    #[test]
    fn test_neighs_inverse_pred() {
        let (values, remainder) = engine()
            .neighs(&alice(), vec![pred_knows_inverse()], &make_graph())
            .unwrap();

        assert_eq!(values.len(), 1);
        assert!(values.contains(&(pred_knows_inverse(), carol())));
        // Both :knows and :age are outgoing preds of alice and none were requested directly
        assert!(remainder.contains(&pred_knows_direct()));
        assert!(remainder.contains(&pred_age_direct()));
    }

    // Requesting both a direct and an inverse predicate returns both kinds of arcs;
    // only outgoing preds not explicitly requested as direct end up in remainder.
    #[test]
    fn test_neighs_mixed_direct_and_inverse() {
        let preds = vec![pred_knows_direct(), pred_knows_inverse()];
        let (values, remainder) = engine().neighs(&alice(), preds, &make_graph()).unwrap();

        // outgoing :knows → bob  +  incoming :knows ← carol
        assert_eq!(values.len(), 2);
        assert!(values.contains(&(pred_knows_direct(), bob())));
        assert!(values.contains(&(pred_knows_inverse(), carol())));
        // :age was not requested as a direct pred, so it goes to remainder
        assert_eq!(remainder.len(), 1);
        assert!(remainder.contains(&pred_age_direct()));
    }

    // When preds is empty the values list is empty and every outgoing pred is in the remainder.
    #[test]
    fn test_neighs_empty_preds() {
        let (values, remainder) = engine().neighs(&alice(), vec![], &make_graph()).unwrap();

        assert!(values.is_empty());
        assert!(remainder.contains(&pred_knows_direct()));
        assert!(remainder.contains(&pred_age_direct()));
    }
}
