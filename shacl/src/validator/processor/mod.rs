#[cfg(feature = "sparql")]
mod cached;
#[cfg(all(feature = "sparql", not(target_family = "wasm")))]
mod endpoint;
mod graph;
#[cfg(feature = "sparql")]
mod rdf_data;

use crate::error::ValidationError;
use crate::ir::{IRSchema, ShapeLabelIdx};
#[cfg(feature = "sparql")]
use crate::node_functions::register_query_functions;
use crate::types::Target;
use crate::validator::ShaclConfig;
use crate::validator::ShaclValidationMode;
use crate::validator::engine::{Engine, Retention, Validate};
use crate::validator::report::{Evidence, ValidationOutcome, ValidationReport};
use crate::validator::subgraph::SubgraphTracker;
#[cfg(feature = "sparql")]
pub use cached::CachedDataValidation;
#[cfg(all(feature = "sparql", not(target_family = "wasm")))]
pub use endpoint::EndpointValidation;
pub use graph::GraphValidation;
use rayon::prelude::*;
#[cfg(feature = "sparql")]
pub use rdf_data::DataValidation;
use rudof_rdf::rdf_core::NeighsRDF;
use rudof_rdf::rdf_core::term::{Object, Triple};
use rudof_rdf::rdf_core::vocabs::ShaclVocab;
#[cfg(feature = "sparql")]
use rudof_rdf::rdf_impl::OxigraphInMemory;
use rudof_rdf_sink::TriplesSink;
use std::collections::BTreeSet;
use std::fmt::Debug;

/// The basic operations of the SHACL Processor.
///
/// The ShaclProcessor trait is the one in charge of applying the SHACL
/// Validation algorithm. For this, first, the validation report is initiliazed
/// to empty, and, for each shape in the schema, the target nodes are
/// selected, and then, each validator for each constraint is applied.
pub trait ShaclProcessor<S: NeighsRDF + Debug + Send + Sync> {
    fn store(&self) -> &S;

    fn runner(mode: &ShaclValidationMode, config: &ShaclConfig) -> Box<dyn Engine<S>>;

    /// Called once before validation begins. Implementations that need lazy
    /// initialization (e.g. building an in-memory SPARQL store from a graph)
    /// should do so here.
    fn prepare_store(&mut self) -> Result<(), ValidationError> {
        Ok(())
    }

    /// The data in memory, whose SPARQL queries can call the functions of the
    /// shapes graph. `None` if another store, such as an endpoint, runs the
    /// queries.
    #[cfg(feature = "sparql")]
    fn graph_mut(&mut self) -> Option<&mut OxigraphInMemory> {
        None
    }

    /// Whether to index the store's classes before validation. Building the
    /// index reads every triple of the store: worth it in memory, but over a
    /// remote SPARQL endpoint it would ask for the whole endpoint.
    fn use_class_index(&self) -> bool {
        true
    }

    /// Installs the sink that receives every triple the validation reads, or
    /// removes it with `None`. Processors that cannot record their reads
    /// refuse a sink.
    fn set_read_sink(&mut self, sink: Option<TriplesSink>) -> Result<(), ValidationError> {
        match sink {
            Some(_) => Err(ValidationError::ReadSinkNotSupported),
            None => Ok(()),
        }
    }

    /// Installs the tracker handed every triple the validation reads, to tell
    /// the valid and invalid subgraphs apart, or removes it with `None`.
    /// Processors that cannot record their reads refuse a tracker.
    fn set_subgraph_tracker(&mut self, tracker: Option<SubgraphTracker>) -> Result<(), ValidationError> {
        match tracker {
            Some(_) => Err(ValidationError::ReadSinkNotSupported),
            None => Ok(()),
        }
    }

    /// Called once before validation begins, after [`Self::prepare_store`],
    /// with the shapes graph to validate against: e.g. to fetch in advance
    /// the data the validation will need.
    fn before_validation(
        &mut self,
        _shapes_graph: &IRSchema,
        _runner: &mut dyn Engine<S>,
        _config: &ShaclConfig,
    ) -> Result<(), ValidationError> {
        Ok(())
    }

    /// Executes the Validation of the provided Graph, in any of the supported
    /// formats, against the shapes graph passed as an argument. As a result,
    /// the Validation Report generated from the validation process is returned.
    ///
    /// Shapes are validated in parallel using topological level ordering derived
    /// from the dependency graph. Shapes within the same level have no
    /// dependency relationships and are validated concurrently, while successive
    /// levels are processed sequentially to ensure that each shape's sub-shapes
    /// are already validated (and cached) before the shape itself runs.
    ///
    /// # Arguments
    ///
    /// * `shapes_graph` - A compiled SHACL shapes graph
    /// * `mode` - The validation mode to be applied during the validation process
    /// * `config` - Controls whether the returned report retains violations
    ///   and/or evidence (violations are always computed internally, since
    ///   conformance depends on them; evidence only when the report keeps it)
    fn validate(
        &mut self,
        shapes_graph: &IRSchema,
        mode: &ShaclValidationMode,
        config: &ShaclConfig,
    ) -> Result<ValidationReport, ValidationError> {
        let records_reads = config.read_sink().is_some() || config.tracks_subgraphs();
        if records_reads && *mode != ShaclValidationMode::Native {
            return Err(ValidationError::ReadSinkNeedsNativeEngine);
        }
        shapes_graph.check_service(config.allow_service())?;
        self.prepare_store()?;
        #[cfg(feature = "sparql")]
        register_query_functions(self.graph_mut(), shapes_graph)?;
        let explicit = with_explicit_targets(self.store(), shapes_graph)?;
        let shapes_graph = explicit.as_ref().unwrap_or(shapes_graph);
        let mut master_runner = Self::runner(mode, config);
        master_runner.set_retention(Retention {
            max_results: config.max_results(),
            store_evidences: config.store_evidences(),
        });
        self.before_validation(shapes_graph, master_runner.as_mut(), config)?;

        // Installed after `before_validation`, so data fetched in advance is
        // not counted as read.
        let read_sink = config.read_sink();
        if let Some(sink) = read_sink {
            self.set_read_sink(Some(sink.clone()))?;
        }
        let tracker = config.tracks_subgraphs().then(SubgraphTracker::new);
        if let Some(tracker) = &tracker {
            self.set_subgraph_tracker(Some(tracker.clone()))?;
            master_runner.set_subgraph_tracker(Some(tracker.clone()));
        }
        let outcome = validate_levels(
            self.store(),
            master_runner.as_mut(),
            shapes_graph,
            self.use_class_index(),
        );
        if read_sink.is_some() {
            self.set_read_sink(None)?;
        }
        if tracker.is_some() {
            self.set_subgraph_tracker(None)?;
            master_runner.set_subgraph_tracker(None);
        }
        let all_outcome = outcome?;
        if let Some(tracker) = &tracker {
            tracker.push_subgraphs(config.valid_sink(), config.invalid_sink())?;
        }
        let store = self.store();

        let mut pm = shapes_graph.prefix_map().clone();
        if let Some(store_pm) = store.prefixmap() {
            pm.merge(store_pm);
        }

        let conforms = all_outcome.conforms();
        let (violations, evidences) = all_outcome.into_parts();

        let mut report = ValidationReport::new().with_conforms(conforms).with_prefixmap(pm);
        if config.store_errors() {
            report = report.with_results(violations);
        }
        if config.store_evidences() {
            let evidences = if config.evidence_shapes_only() {
                evidences.into_iter().filter(Evidence::is_shape_level).collect()
            } else {
                evidences
            };
            report = report.with_evidences(evidences);
        }

        Ok(report)
    }
}

/// The shapes graph with the targets that the `sh:shape` triples of the data declare, or `None` if
/// there are none.
///
/// <https://www.w3.org/TR/shacl12-core/#explicit-shape-target>
fn with_explicit_targets<S: NeighsRDF>(
    store: &S,
    shapes_graph: &IRSchema,
) -> Result<Option<IRSchema>, ValidationError> {
    let predicate: S::IRI = ShaclVocab::sh_explicit_shape().into();
    let mut shapes = BTreeSet::new();
    for triple in store
        .triples_with_predicate(&predicate)
        .map_err(ValidationError::new_graph_error::<S>)?
    {
        // The other values are not shapes of this shapes graph
        if let Object::Iri(shape) = S::term_as_object(triple.obj())?
            && shapes_graph.get_idx(&Object::iri(shape.clone())).is_some()
        {
            shapes.insert(shape);
        }
    }
    if shapes.is_empty() {
        return Ok(None);
    }
    let mut extended = shapes_graph.clone();
    for shape in shapes {
        let target = Target::Shape(shape.clone());
        extended.add_targets(&Object::iri(shape), vec![target])?;
    }
    Ok(Some(extended))
}

/// Validates the shapes with targets level by level: see
/// [`ShaclProcessor::validate`].
fn validate_levels<S: NeighsRDF + Debug + Send + Sync>(
    store: &S,
    master_runner: &mut dyn Engine<S>,
    shapes_graph: &IRSchema,
    use_class_index: bool,
) -> Result<ValidationOutcome, ValidationError> {
    // Build shared indexes once. Forked engines share
    // the data, avoiding redundant scans.
    if use_class_index {
        master_runner.build_indexes(store)?;
    }

    // Group shapes-with-targets by topological level so that dependencies
    // are always validated before the shapes that reference them.
    let levels = shapes_graph.shapes_with_targets_by_level();

    let mut all_outcome = ValidationOutcome::new();

    for level in levels {
        // Fork one engine per shape in this level. Each fork shares the
        // pre-built class index and cache.
        let mut forked_runners: Vec<Box<dyn Engine<S>>> = level.iter().map(|_| master_runner.fork()).collect();

        let validate = |(runner, idx): (&mut Box<dyn Engine<S>>, &ShapeLabelIdx)| {
            let shape = shapes_graph.get_shape_from_idx_e(idx)?;
            shape.validate(store, runner.as_mut(), None, Some(shape), shapes_graph)
        };
        // Validate all shapes in the level in parallel, unless the reads have
        // to be attributed to the pair being validated, one at a time.
        let level_results: Vec<Result<ValidationOutcome, ValidationError>> =
            if master_runner.subgraph_tracker().is_some() {
                forked_runners.iter_mut().zip(level.iter()).map(validate).collect()
            } else {
                forked_runners
                    .par_iter_mut()
                    .zip(level.par_iter())
                    .map(validate)
                    .collect()
            };

        for result in level_results {
            all_outcome.extend(result?);
        }
    }

    Ok(all_outcome)
}
