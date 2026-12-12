use std::fmt;
use std::str::FromStr;

/// How the engine computes the inference graph. All strategies give the same triples.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum InferenceStrategy {
    /// Evaluates every rule of a stratum again until no rule gives new triples,
    /// as the specification describes.
    #[default]
    Naive,
}

impl InferenceStrategy {
    /// All the strategies, for messages and command line choices.
    pub const ALL: [InferenceStrategy; 1] = [InferenceStrategy::Naive];
}

impl fmt::Display for InferenceStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InferenceStrategy::Naive => write!(f, "naive"),
        }
    }
}

impl FromStr for InferenceStrategy {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        InferenceStrategy::ALL
            .into_iter()
            .find(|strategy| strategy.to_string().eq_ignore_ascii_case(s))
            .ok_or_else(|| {
                let names: Vec<String> = InferenceStrategy::ALL.iter().map(ToString::to_string).collect();
                format!(
                    "unknown inference strategy '{s}', expected one of: {}",
                    names.join(", ")
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strategies_round_trip_through_their_names() {
        for strategy in InferenceStrategy::ALL {
            assert_eq!(strategy.to_string().parse::<InferenceStrategy>(), Ok(strategy));
        }
        assert!("fast".parse::<InferenceStrategy>().is_err());
    }
}
