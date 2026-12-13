use rudof_lib::formats::{InferenceStrategy, RulesFormat};

pyenum! {
    /// Formats of SPARQL 1.2 RL rule sets.
    "RulesFormat": PyRulesFormat => RulesFormat, default = Srl {
        /// The compact syntax of SPARQL 1.2 RL.
        Srl => Srl,
    }
}

pyenum! {
    /// How the inferred triples are computed. All strategies give the same triples.
    "InferenceStrategy": PyInferenceStrategy => InferenceStrategy, default = Naive {
        /// Evaluates the rules of each stratum again until they give no new triples.
        Naive => Naive,
    }
}
