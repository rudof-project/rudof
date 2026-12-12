use crate::errors::PgSchemaError;
use std::{
    fmt::{Display, Formatter},
    str::FromStr,
};

/// Property Graph schema formats supported by Rudof.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum PgSchemaFormat {
    /// PgSchemaC - Compact Property Graph schema syntax (default)
    #[default]
    PgSchemaC,
    /// PlantUML - text of a class diagram of the schema (output only)
    PlantUML,
    /// SVG - image of a class diagram of the schema (output only)
    Svg,
    /// PNG - image of a class diagram of the schema (output only)
    Png,
    /// HTML - interactive page with a class diagram of the schema (output only)
    Html,
}

impl PgSchemaFormat {
    /// The formats that draw the schema. They can be written, but not read.
    pub fn is_visualization_format(&self) -> bool {
        !matches!(self, PgSchemaFormat::PgSchemaC)
    }
}

impl Display for PgSchemaFormat {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            PgSchemaFormat::PgSchemaC => write!(f, "compact"),
            PgSchemaFormat::PlantUML => write!(f, "plantuml"),
            PgSchemaFormat::Svg => write!(f, "svg"),
            PgSchemaFormat::Png => write!(f, "png"),
            PgSchemaFormat::Html => write!(f, "html"),
        }
    }
}

impl FromStr for PgSchemaFormat {
    type Err = PgSchemaError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "compact" | "pgschemac" => Ok(PgSchemaFormat::PgSchemaC),
            "plantuml" => Ok(PgSchemaFormat::PlantUML),
            "svg" => Ok(PgSchemaFormat::Svg),
            "png" => Ok(PgSchemaFormat::Png),
            "html" => Ok(PgSchemaFormat::Html),
            other => Err(PgSchemaError::UnsupportedPgSchemaFormat {
                format: other.to_owned(),
            }),
        }
    }
}
