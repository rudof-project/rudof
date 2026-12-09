//! User settings of the visualization engines. `rudof_lib` reads them from the `[viz]` table of
//! `rudof.toml`.

use crate::model::Direction;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// How a diagram looks: the settings that every engine can use, and the settings of one engine.
/// For now, only [`VizEngine::D3`](crate::VizEngine::D3) reads them. An engine ignores a setting
/// that it cannot show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VizConfig {
    /// How to place the boxes.
    pub layout: Layout,
    /// The shape of the connectors. If unset, [`EdgeShape::Straight`] with the force layout and
    /// [`EdgeShape::Spline`] with a Graphviz layout. A diagram can also suggest a shape, see
    /// [`Diagram::with_line_type`](crate::Diagram::with_line_type).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edges: Option<EdgeShape>,
    /// The main direction of the connectors, for [`Layout::Force`] and [`Layout::Layered`]. If
    /// unset, the direction of the diagram, or top to bottom.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    /// The space between boxes, in pixels.
    pub spacing: u32,
    /// The settings that only the D3 pages use.
    pub d3: D3Config,
}

impl Default for VizConfig {
    fn default() -> Self {
        VizConfig {
            layout: Layout::default(),
            edges: None,
            direction: None,
            spacing: 40,
            d3: D3Config::default(),
        }
    }
}

/// The settings that only the D3 pages use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct D3Config {
    /// Whether the other boxes move away when the user drags a box. If unset, `true` with the
    /// force layout and `false` with a Graphviz layout.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physics: Option<bool>,
}

/// How an interactive page places the boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// Connected boxes attract each other and the other boxes push each other away. Needs no
    /// extra library.
    #[default]
    Force,
    /// Boxes in rows (or columns) that follow the connectors, with as few crossings as possible.
    /// Uses the Graphviz `dot` layout.
    Layered,
    /// Boxes on circles. Uses the Graphviz `circo` layout.
    Circular,
    /// Boxes on rings around a central box. Uses the Graphviz `twopi` layout.
    Radial,
}

impl Layout {
    /// The Graphviz layout program that computes this layout, or `None` if the page computes it.
    pub fn graphviz_engine(&self) -> Option<&'static str> {
        match self {
            Layout::Force => None,
            Layout::Layered => Some("dot"),
            Layout::Circular => Some("circo"),
            Layout::Radial => Some("twopi"),
        }
    }

    const ALL: [Layout; 4] = [Layout::Force, Layout::Layered, Layout::Circular, Layout::Radial];
}

impl Display for Layout {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Layout::Force => "force",
            Layout::Layered => "layered",
            Layout::Circular => "circular",
            Layout::Radial => "radial",
        })
    }
}

impl FromStr for Layout {
    type Err = UnknownValue;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_value(s, &Layout::ALL, "layout")
    }
}

/// The shape of the connectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeShape {
    /// Straight lines. Connectors between the same two boxes bend, so that they don't overlap.
    Straight,
    /// Every connector bends a little.
    Curved,
    /// Smooth curves that go around the boxes. The force layout draws curved lines instead.
    Spline,
    /// Straight segments that go around the boxes. The force layout draws straight lines instead.
    Polyline,
    /// Horizontal and vertical segments only.
    Orthogonal,
}

impl EdgeShape {
    const ALL: [EdgeShape; 5] = [
        EdgeShape::Straight,
        EdgeShape::Curved,
        EdgeShape::Spline,
        EdgeShape::Polyline,
        EdgeShape::Orthogonal,
    ];
}

impl Display for EdgeShape {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            EdgeShape::Straight => "straight",
            EdgeShape::Curved => "curved",
            EdgeShape::Spline => "spline",
            EdgeShape::Polyline => "polyline",
            EdgeShape::Orthogonal => "orthogonal",
        })
    }
}

impl FromStr for EdgeShape {
    type Err = UnknownValue;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_value(s, &EdgeShape::ALL, "edge shape")
    }
}

/// Error returned when parsing an unknown [`Layout`] or [`EdgeShape`] name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Unknown {kind}: '{value}'. Valid values are: {valid}")]
pub struct UnknownValue {
    pub kind: &'static str,
    pub value: String,
    pub valid: String,
}

fn parse_value<T: Display + Copy>(s: &str, all: &[T], kind: &'static str) -> Result<T, UnknownValue> {
    all.iter()
        .find(|v| v.to_string().eq_ignore_ascii_case(s))
        .copied()
        .ok_or_else(|| UnknownValue {
            kind,
            value: s.to_string(),
            valid: all.iter().map(|v| format!("'{v}'")).collect::<Vec<_>>().join(", "),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Direction;

    #[test]
    fn the_defaults_keep_the_force_layout() {
        let config = VizConfig::default();
        assert_eq!(config.layout, Layout::Force);
        assert_eq!(config.edges, None);
        assert_eq!(config.direction, None);
        assert_eq!(config.spacing, 40);
        assert_eq!(config.d3.physics, None);
    }

    #[test]
    fn reads_the_generic_settings_and_the_d3_settings() {
        let json = serde_json::json!({
            "layout": "layered",
            "edges": "orthogonal",
            "direction": "left_to_right",
            "spacing": 30,
            "d3": { "physics": true }
        });
        let config: VizConfig = serde_json::from_value(json).unwrap();
        assert_eq!(
            config,
            VizConfig {
                layout: Layout::Layered,
                edges: Some(EdgeShape::Orthogonal),
                direction: Some(Direction::LeftToRight),
                spacing: 30,
                d3: D3Config { physics: Some(true) },
            }
        );
    }

    #[test]
    fn missing_settings_take_their_default() {
        let config: VizConfig = serde_json::from_value(serde_json::json!({ "layout": "radial" })).unwrap();
        assert_eq!(config.layout, Layout::Radial);
        assert_eq!(config.spacing, 40);
        let config: VizConfig = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(config, VizConfig::default());
    }

    #[test]
    fn rejects_an_unknown_layout() {
        let result: Result<VizConfig, _> = serde_json::from_value(serde_json::json!({ "layout": "spiral" }));
        assert!(result.is_err());
    }

    #[test]
    fn only_the_force_layout_runs_without_graphviz() {
        assert_eq!(Layout::Force.graphviz_engine(), None);
        assert_eq!(Layout::Layered.graphviz_engine(), Some("dot"));
        assert_eq!(Layout::Circular.graphviz_engine(), Some("circo"));
        assert_eq!(Layout::Radial.graphviz_engine(), Some("twopi"));
    }

    #[test]
    fn parses_and_prints_the_names_of_the_values() {
        for layout in [Layout::Force, Layout::Layered, Layout::Circular, Layout::Radial] {
            assert_eq!(layout.to_string().parse::<Layout>().unwrap(), layout);
        }
        for edges in [
            EdgeShape::Straight,
            EdgeShape::Curved,
            EdgeShape::Spline,
            EdgeShape::Polyline,
            EdgeShape::Orthogonal,
        ] {
            assert_eq!(edges.to_string().parse::<EdgeShape>().unwrap(), edges);
        }
        assert!("Layered".parse::<Layout>().is_ok());
        assert!("zigzag".parse::<EdgeShape>().is_err());
    }
}
