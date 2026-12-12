use pgschema::visualizer::PgVisualizationConfig;
use serde::{Deserialize, Serialize};

/// Configuration of property graphs (the `[pg]` table).
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Default)]
#[serde(default)]
pub struct PgConfig {
    /// Appearance of property graph diagrams (the `[pg.visualization]` table).
    #[serde(rename = "visualization")]
    visualization: PgVisualizationConfig,
}

impl PgConfig {
    pub fn visualization(&self) -> &PgVisualizationConfig {
        &self.visualization
    }

    #[must_use]
    pub fn with_visualization(mut self, visualization: PgVisualizationConfig) -> Self {
        self.visualization = visualization;
        self
    }
}
