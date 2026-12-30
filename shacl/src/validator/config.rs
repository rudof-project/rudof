use crate::validator::{FetchStrategy, RecursionSemantics};
use crate::visualizer::ShaclVisualizationConfig;
use rudof_config::TomlConfig;
use rudof_rdf::rdf_core::RdfDataConfig;
use rudof_rdf_sink::TriplesSink;
use serde::{Deserialize, Serialize};

/// This struct can be used to define the configuration of SHACL
#[derive(PartialEq, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShaclConfig {
    #[serde(rename = "rdf", skip_serializing)]
    pub(crate) data: RdfDataConfig,

    /// Whether the final `ValidationReport` retains violations (default: true,
    /// today's behavior). The cache always computes them internally regardless
    /// of this flag — it only controls what's exposed in the report.
    #[serde(rename = "store_errors")]
    pub(crate) store_errors: bool,

    /// Whether the final `ValidationReport` retains evidence for why
    /// `(node, shape)` pairs conform (default: false). When off, validation
    /// drops evidence as it is made.
    #[serde(rename = "store_evidences")]
    pub(crate) store_evidences: bool,

    /// When `store_evidences` is on, whether to keep only the per-shape
    /// summary evidence (one per conforming `(node, shape)` pair with its
    /// own targets) and drop the finer-grained per-constraint-component
    /// evidence (default: false — keep everything). Has no effect when
    /// `store_evidences` is off. See [`crate::validator::report::EvidenceKind`].
    #[serde(rename = "evidence_shapes_only")]
    pub(crate) evidence_shapes_only: bool,

    /// Whether a shapes graph with a cyclic shape reference is accepted
    /// and, if so, how the cycle is resolved during validation (default:
    /// `lfp`/LFP). See [`RecursionSemantics`].
    #[serde(rename = "recursion_semantics")]
    pub(crate) recursion_semantics: RecursionSemantics,

    /// Whether the SPARQL queries of the shapes graph can have `SERVICE`
    /// (default: true). If false, a shapes graph with `SERVICE` is an error
    /// before any query runs.
    #[serde(rename = "allow_service")]
    pub(crate) allow_service: bool,

    /// How data held by remote SPARQL endpoints is fetched (default:
    /// `on-demand`). See [`FetchStrategy`].
    #[serde(rename = "fetch_strategy")]
    pub(crate) fetch_strategy: FetchStrategy,

    /// With the `by-shape` fetch strategy, how many nodes one query asks
    /// about (default: 50).
    #[serde(rename = "prefetch_batch_size")]
    pub(crate) prefetch_batch_size: usize,

    /// With the `by-shape` fetch strategy, how many shape references deep
    /// the data is fetched in advance from the target shapes (default: 16).
    /// Deeper data is fetched on demand.
    #[serde(rename = "prefetch_max_rounds")]
    pub(crate) prefetch_max_rounds: usize,

    /// The most results and evidences that validating one shape may hold,
    /// counting those of the shapes nested in it (default: no limit).
    /// Validation fails with an error once a shape holds more. Evidences
    /// are held, and so counted, only with `store_evidences`.
    #[serde(rename = "max_results", skip_serializing_if = "Option::is_none")]
    pub(crate) max_results: Option<usize>,

    /// Appearance of shapes graph diagrams (the `[shacl.visualization]` table).
    #[serde(rename = "visualization")]
    pub(crate) visualization: ShaclVisualizationConfig,

    /// Sink that receives every triple the native engine reads from the
    /// data. Cannot be loaded from TOML — install it with
    /// [`Self::with_read_sink`].
    #[serde(skip)]
    pub(crate) read_sink: Option<TriplesSink>,

    /// Sink that receives the valid subgraph once the validation ends (see
    /// [`Self::with_valid_sink`]). Cannot be loaded from TOML.
    #[serde(skip)]
    pub(crate) valid_sink: Option<TriplesSink>,

    /// Sink that receives the invalid subgraph once the validation ends (see
    /// [`Self::with_invalid_sink`]). Cannot be loaded from TOML.
    #[serde(skip)]
    pub(crate) invalid_sink: Option<TriplesSink>,
}

impl ShaclConfig {
    pub fn new() -> Self {
        Self {
            data: Self::default_data_config(),
            store_errors: Self::default_store_errors(),
            store_evidences: Self::default_store_evidences(),
            evidence_shapes_only: Self::default_evidence_shapes_only(),
            recursion_semantics: Self::default_recursion_semantics(),
            allow_service: Self::default_allow_service(),
            fetch_strategy: Self::default_fetch_strategy(),
            prefetch_batch_size: Self::default_prefetch_batch_size(),
            prefetch_max_rounds: Self::default_prefetch_max_rounds(),
            max_results: Self::default_max_results(),
            visualization: ShaclVisualizationConfig::default(),
            read_sink: None,
            valid_sink: None,
            invalid_sink: None,
        }
    }

    #[must_use]
    pub fn with_rdf_data(mut self, data: RdfDataConfig) -> Self {
        self.data = data;
        self
    }

    #[must_use]
    pub fn with_store_errors(mut self, flag: bool) -> Self {
        self.store_errors = flag;
        self
    }

    #[must_use]
    pub fn with_store_evidences(mut self, flag: bool) -> Self {
        self.store_evidences = flag;
        self
    }

    #[must_use]
    pub fn with_evidence_shapes_only(mut self, flag: bool) -> Self {
        self.evidence_shapes_only = flag;
        self
    }

    #[must_use]
    pub fn with_recursion_semantics(mut self, semantics: RecursionSemantics) -> Self {
        self.recursion_semantics = semantics;
        self
    }

    #[must_use]
    pub fn with_allow_service(mut self, flag: bool) -> Self {
        self.allow_service = flag;
        self
    }

    #[must_use]
    pub fn with_fetch_strategy(mut self, strategy: FetchStrategy) -> Self {
        self.fetch_strategy = strategy;
        self
    }

    #[must_use]
    pub fn with_prefetch_batch_size(mut self, size: usize) -> Self {
        self.prefetch_batch_size = size.max(1);
        self
    }

    #[must_use]
    pub fn with_prefetch_max_rounds(mut self, rounds: usize) -> Self {
        self.prefetch_max_rounds = rounds;
        self
    }

    #[must_use]
    pub fn with_max_results(mut self, max: Option<usize>) -> Self {
        self.max_results = max;
        self
    }

    #[must_use]
    pub fn with_visualization(mut self, visualization: ShaclVisualizationConfig) -> Self {
        self.visualization = visualization;
        self
    }

    /// Installs a sink that receives every triple the native engine reads.
    #[must_use]
    pub fn with_read_sink(mut self, sink: TriplesSink) -> Self {
        self.read_sink = Some(sink);
        self
    }

    /// Installs a sink that receives, once the validation ends, the valid
    /// subgraph: the triples read while validating the conformant
    /// `(focus node, shape)` pairs of the shapes with targets, following the
    /// conformant pairs they rely on (see [`crate::validator::subgraph`]).
    /// Needs the native engine, and validates the focus nodes one by one.
    #[must_use]
    pub fn with_valid_sink(mut self, sink: TriplesSink) -> Self {
        self.valid_sink = Some(sink);
        self
    }

    /// Installs a sink that receives, once the validation ends, the invalid
    /// subgraph: the triples read that are not in the valid subgraph (see
    /// [`Self::with_valid_sink`]).
    #[must_use]
    pub fn with_invalid_sink(mut self, sink: TriplesSink) -> Self {
        self.invalid_sink = Some(sink);
        self
    }
}

impl ShaclConfig {
    pub fn rdf_data(&self) -> &RdfDataConfig {
        &self.data
    }

    pub fn store_errors(&self) -> bool {
        self.store_errors
    }

    pub fn store_evidences(&self) -> bool {
        self.store_evidences
    }

    pub fn evidence_shapes_only(&self) -> bool {
        self.evidence_shapes_only
    }

    pub fn recursion_semantics(&self) -> RecursionSemantics {
        self.recursion_semantics
    }

    pub fn allow_service(&self) -> bool {
        self.allow_service
    }

    pub fn fetch_strategy(&self) -> FetchStrategy {
        self.fetch_strategy
    }

    pub fn prefetch_batch_size(&self) -> usize {
        self.prefetch_batch_size.max(1)
    }

    pub fn prefetch_max_rounds(&self) -> usize {
        self.prefetch_max_rounds
    }

    pub fn max_results(&self) -> Option<usize> {
        self.max_results
    }

    pub fn visualization(&self) -> &ShaclVisualizationConfig {
        &self.visualization
    }

    pub fn read_sink(&self) -> Option<&TriplesSink> {
        self.read_sink.as_ref()
    }

    pub fn valid_sink(&self) -> Option<&TriplesSink> {
        self.valid_sink.as_ref()
    }

    pub fn invalid_sink(&self) -> Option<&TriplesSink> {
        self.invalid_sink.as_ref()
    }

    /// Whether the validation has to tell the valid and invalid subgraphs apart.
    pub fn tracks_subgraphs(&self) -> bool {
        self.valid_sink.is_some() || self.invalid_sink.is_some()
    }
}

/// Serde stuff
#[rustfmt::skip]
impl ShaclConfig {
    #[inline] fn default_data_config() -> RdfDataConfig { RdfDataConfig::default() }
    #[inline] fn default_store_errors() -> bool { true }
    #[inline] fn default_store_evidences() -> bool { false }
    #[inline] fn default_evidence_shapes_only() -> bool { false }
    #[inline] fn default_recursion_semantics() -> RecursionSemantics { RecursionSemantics::default() }
    #[inline] fn default_allow_service() -> bool { true }
    #[inline] fn default_fetch_strategy() -> FetchStrategy { FetchStrategy::default() }
    #[inline] fn default_prefetch_batch_size() -> usize { 50 }
    #[inline] fn default_prefetch_max_rounds() -> usize { 16 }
    #[inline] fn default_max_results() -> Option<usize> { None }
}

impl Default for ShaclConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl TomlConfig for ShaclConfig {}

#[cfg(test)]
mod tests {
    use super::ShaclConfig;
    use rudof_config::TomlConfig;
    use rudof_iri::IriS;

    #[test]
    fn defaults() {
        let c = ShaclConfig::default();
        assert_eq!(c.rdf_data(), &ShaclConfig::default_data_config());
        assert!(c.store_errors());
        assert!(!c.store_evidences());
        assert!(!c.evidence_shapes_only());
        assert_eq!(c.recursion_semantics(), crate::validator::RecursionSemantics::Lfp);
        assert_eq!(c.max_results(), None);
        assert!(c.read_sink().is_none());
    }

    #[test]
    fn toml_configures_the_visualization() {
        let c: ShaclConfig = toml::from_str(
            r#"
            [visualization.shape_style]
            background_color = "yellow"
        "#,
        )
        .unwrap();
        assert_eq!(
            c.visualization().shape_style().background_color(),
            rudof_viz::Color::Yellow
        );
    }

    #[test]
    fn builder_sets_recursion_semantics() {
        let c = ShaclConfig::default().with_recursion_semantics(crate::validator::RecursionSemantics::Gfp);
        assert_eq!(c.recursion_semantics(), crate::validator::RecursionSemantics::Gfp);
    }

    #[test]
    fn toml_configures_recursion_semantics() {
        let c: ShaclConfig = toml::from_str(r#"recursion_semantics = "gfp""#).unwrap();
        assert_eq!(c.recursion_semantics(), crate::validator::RecursionSemantics::Gfp);
    }

    #[test]
    fn toml_configures_allow_service() {
        assert!(ShaclConfig::default().allow_service());
        let c: ShaclConfig = toml::from_str("allow_service = false").unwrap();
        assert!(!c.allow_service());
        assert_eq!(ShaclConfig::default().with_allow_service(false), c);
    }

    #[test]
    fn toml_configures_fetch_strategy() {
        let c: ShaclConfig = toml::from_str(
            r#"
            fetch_strategy = "by-shape"
            prefetch_batch_size = 10
        "#,
        )
        .unwrap();
        assert_eq!(c.fetch_strategy(), crate::validator::FetchStrategy::ByShape);
        assert_eq!(c.prefetch_batch_size(), 10);
        assert_eq!(c.prefetch_max_rounds(), 16);
        assert_eq!(
            ShaclConfig::default().fetch_strategy(),
            crate::validator::FetchStrategy::OnDemand
        );
    }

    #[test]
    fn builders_toggle_store_flags() {
        let c = ShaclConfig::default()
            .with_store_errors(false)
            .with_store_evidences(true);
        assert!(!c.store_errors());
        assert!(c.store_evidences());
    }

    #[test]
    fn toml_configures_store_flags() {
        let c: ShaclConfig = toml::from_str(
            r#"
            store_errors = false
            store_evidences = true
        "#,
        )
        .unwrap();
        assert!(!c.store_errors());
        assert!(c.store_evidences());
    }

    #[test]
    fn builder_sets_evidence_shapes_only() {
        let c = ShaclConfig::default().with_evidence_shapes_only(true);
        assert!(c.evidence_shapes_only());
    }

    #[test]
    fn toml_configures_evidence_shapes_only() {
        let c: ShaclConfig = toml::from_str(r#"evidence_shapes_only = true"#).unwrap();
        assert!(c.evidence_shapes_only());
    }

    #[test]
    fn max_results_from_builder_and_toml() {
        assert_eq!(ShaclConfig::default().with_max_results(Some(7)).max_results(), Some(7));
        let c: ShaclConfig = toml::from_str("max_results = 7").unwrap();
        assert_eq!(c.max_results(), Some(7));
        assert_eq!(ShaclConfig::from_toml_str(&c.to_toml_string().unwrap()).unwrap(), c);
    }

    #[test]
    fn partial_toml_sets_rdf_base() {
        let c = ShaclConfig::from_toml_str(
            r#"
            [rdf]
            base_iri = "http://ex/"
        "#,
        )
        .unwrap();
        assert_eq!(c.rdf_data().base().map(IriS::as_str), Some("http://ex/"));
    }

    #[test]
    fn toml_round_trip() {
        let c = ShaclConfig::default();
        let s = c.to_toml_string().unwrap();
        let d = ShaclConfig::from_toml_str(&s).unwrap();
        assert_eq!(c, d);
    }
}
