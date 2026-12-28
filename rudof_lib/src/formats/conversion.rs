use std::fmt::{Display, Formatter};
use std::str::FromStr;

use crate::{
    errors::ConversionError,
    formats::{DCTapFormat, ResultDCTapFormat, ShExFormat, ShaclFormat, ShapeMapFormat},
};

/// Conversion input modes supported by Rudof.
///
/// Specifies which language is being converted from.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ConversionMode {
    /// Convert from SHACL schema
    Shacl,
    /// Convert from ShEx (Shape Expressions) schema
    ShEx,
    /// Convert from DC-TAP (Dublin Core Tabular Application Profiles)
    Dctap,
    /// Convert from CoShaMo (Common Shapes Model)
    CoShaMo,
    /// Convert from rdf-config, with the files `model.yaml` and `prefix.yaml`
    RdfConfig,
    /// Convert from a UML diagram that rudof wrote
    Uml,
}

/// Input formats for conversion supported by Rudof.
///
/// Represents the serialization formats accepted as input when converting.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ConversionFormat {
    /// CSV - Comma-Separated Values format (for DC-TAP)
    Csv,
    /// ShExC - Compact ShEx syntax
    ShExC,
    /// ShExJ - ShEx JSON format
    ShExJ,
    /// Turtle - Compact RDF format
    Turtle,
    /// XLSX - Excel 2007+ format (for DC-TAP)
    Xlsx,
    /// YAML - syntax of CoShaMo and rdf-config models
    Yaml,
    /// PlantUML - text of a UML diagram
    PlantUML,
}

/// Conversion output modes supported by Rudof.
///
/// Specifies which language is being converted to.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ResultConversionMode {
    /// Convert to SPARQL queries
    Sparql,
    /// Convert to ShEx schema
    ShEx,
    /// Convert to UML diagram
    Uml,
    /// Convert to HTML documentation
    Html,
    /// Convert to SHACL schema
    Shacl,
    /// Convert the targets of a SHACL schema to a ShEx shape map
    ShapeMap,
    /// Convert to CoShaMo (Common Shapes Model)
    CoShaMo,
    /// Convert to DC-TAP (Dublin Core Tabular Application Profiles)
    Dctap,
    /// Convert to rdf-config
    RdfConfig,
}

/// Output formats for conversion supported by Rudof.
///
/// Represents the serialization formats accepted as output when converting.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ResultConversionFormat {
    /// Default format for the target conversion mode
    Default,
    /// Internal format - internal representation
    Internal,
    /// JSON format - machine-readable JSON serialization
    Json,
    /// ShExC - Compact ShEx syntax
    ShExC,
    /// ShExJ - ShEx JSON format
    ShExJ,
    /// Turtle - Compact RDF format
    Turtle,
    /// PlantUML - text-based UML diagram format
    PlantUML,
    /// HTML - HTML documentation format
    Html,
    /// SVG - Scalable Vector Graphics image format
    Svg,
    /// PNG - Portable Network Graphics image format
    Png,
    /// YAML - syntax of CoShaMo and rdf-config models
    Yaml,
    /// CSV - Comma-Separated Values format (for DC-TAP)
    Csv,
}

// ============================================================================
// ConvertMode
// ============================================================================

impl ConversionMode {
    /// The input format of this language if the user does not select one.
    pub fn default_format(&self) -> ConversionFormat {
        match self {
            ConversionMode::ShEx => ConversionFormat::ShExC,
            ConversionMode::Shacl => ConversionFormat::Turtle,
            ConversionMode::Dctap => ConversionFormat::Csv,
            ConversionMode::CoShaMo | ConversionMode::RdfConfig => ConversionFormat::Yaml,
            ConversionMode::Uml => ConversionFormat::PlantUML,
        }
    }
}

impl Display for ConversionMode {
    fn fmt(&self, dest: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            ConversionMode::Shacl => write!(dest, "shacl"),
            ConversionMode::ShEx => write!(dest, "shex"),
            ConversionMode::Dctap => write!(dest, "dctap"),
            ConversionMode::CoShaMo => write!(dest, "coshamo"),
            ConversionMode::RdfConfig => write!(dest, "rdf-config"),
            ConversionMode::Uml => write!(dest, "uml"),
        }
    }
}

impl FromStr for ConversionMode {
    type Err = ConversionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "shacl" => Ok(ConversionMode::Shacl),
            "shex" => Ok(ConversionMode::ShEx),
            "dctap" => Ok(ConversionMode::Dctap),
            "coshamo" => Ok(ConversionMode::CoShaMo),
            "rdf-config" | "rdfconfig" => Ok(ConversionMode::RdfConfig),
            "uml" => Ok(ConversionMode::Uml),
            other => Err(ConversionError::UnsupportedConversionMode { mode: other.to_owned() }),
        }
    }
}

// ============================================================================
// ConversionFormat
// ============================================================================

impl TryFrom<ConversionFormat> for ShExFormat {
    type Error = ConversionError;

    fn try_from(format: ConversionFormat) -> Result<Self, Self::Error> {
        match format {
            ConversionFormat::ShExC => Ok(ShExFormat::ShExC),
            ConversionFormat::ShExJ => Ok(ShExFormat::ShExJ),
            ConversionFormat::Turtle => Ok(ShExFormat::Turtle),
            other => Err(ConversionError::UnsupportedConversionToShEx {
                format: other.to_string(),
            }),
        }
    }
}

impl TryFrom<ConversionFormat> for ShaclFormat {
    type Error = ConversionError;

    fn try_from(format: ConversionFormat) -> Result<Self, Self::Error> {
        match format {
            ConversionFormat::Turtle => Ok(ShaclFormat::Turtle),
            other => Err(ConversionError::UnsupportedConversionToShacl {
                format: other.to_string(),
            }),
        }
    }
}

impl TryFrom<ConversionFormat> for DCTapFormat {
    type Error = ConversionError;

    fn try_from(format: ConversionFormat) -> Result<Self, Self::Error> {
        match format {
            ConversionFormat::Csv => Ok(DCTapFormat::Csv),
            ConversionFormat::Xlsx => Ok(DCTapFormat::Xlsx),
            other => Err(ConversionError::UnsupportedConversionToDCTap {
                format: other.to_string(),
            }),
        }
    }
}

impl FromStr for ConversionFormat {
    type Err = ConversionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "csv" => Ok(ConversionFormat::Csv),
            "xlsx" => Ok(ConversionFormat::Xlsx),
            "shexc" => Ok(ConversionFormat::ShExC),
            "shexj" => Ok(ConversionFormat::ShExJ),
            "turtle" => Ok(ConversionFormat::Turtle),
            "yaml" => Ok(ConversionFormat::Yaml),
            "plantuml" => Ok(ConversionFormat::PlantUML),
            other => Err(ConversionError::UnsupportedConversionFormat {
                format: other.to_owned(),
            }),
        }
    }
}

impl Display for ConversionFormat {
    fn fmt(&self, dest: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            ConversionFormat::Csv => write!(dest, "csv"),
            ConversionFormat::Xlsx => write!(dest, "xlsx"),
            ConversionFormat::ShExC => write!(dest, "shexc"),
            ConversionFormat::ShExJ => write!(dest, "shexj"),
            ConversionFormat::Turtle => write!(dest, "turtle"),
            ConversionFormat::Yaml => write!(dest, "yaml"),
            ConversionFormat::PlantUML => write!(dest, "plantuml"),
        }
    }
}

// ============================================================================
// ResultConversionMode
// ============================================================================

impl Display for ResultConversionMode {
    fn fmt(&self, dest: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            ResultConversionMode::Sparql => write!(dest, "sparql"),
            ResultConversionMode::ShEx => write!(dest, "shex"),
            ResultConversionMode::Uml => write!(dest, "uml"),
            ResultConversionMode::Html => write!(dest, "html"),
            ResultConversionMode::Shacl => write!(dest, "shacl"),
            ResultConversionMode::ShapeMap => write!(dest, "shapemap"),
            ResultConversionMode::CoShaMo => write!(dest, "coshamo"),
            ResultConversionMode::Dctap => write!(dest, "dctap"),
            ResultConversionMode::RdfConfig => write!(dest, "rdf-config"),
        }
    }
}

impl FromStr for ResultConversionMode {
    type Err = ConversionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "sparql" => Ok(ResultConversionMode::Sparql),
            "shex" => Ok(ResultConversionMode::ShEx),
            "uml" => Ok(ResultConversionMode::Uml),
            "html" => Ok(ResultConversionMode::Html),
            "shacl" => Ok(ResultConversionMode::Shacl),
            "shapemap" => Ok(ResultConversionMode::ShapeMap),
            "coshamo" => Ok(ResultConversionMode::CoShaMo),
            "dctap" => Ok(ResultConversionMode::Dctap),
            "rdf-config" | "rdfconfig" => Ok(ResultConversionMode::RdfConfig),
            other => Err(ConversionError::UnsupportedResultConversionMode { mode: other.to_owned() }),
        }
    }
}

// ============================================================================
// ResultConversionFormat
// ============================================================================

impl TryFrom<ResultConversionFormat> for ShExFormat {
    type Error = ConversionError;
    fn try_from(format: ResultConversionFormat) -> Result<Self, Self::Error> {
        match format {
            ResultConversionFormat::Default | ResultConversionFormat::ShExC => Ok(ShExFormat::ShExC),
            ResultConversionFormat::ShExJ => Ok(ShExFormat::ShExJ),
            ResultConversionFormat::Turtle => Ok(ShExFormat::Turtle),
            other => Err(ConversionError::UnsupportedResultConversionFormatToShEx {
                format: other.to_string(),
            }),
        }
    }
}

impl TryFrom<ResultConversionFormat> for ShaclFormat {
    type Error = ConversionError;

    fn try_from(format: ResultConversionFormat) -> Result<Self, Self::Error> {
        match format {
            ResultConversionFormat::Default => Ok(ShaclFormat::Internal),
            ResultConversionFormat::Turtle => Ok(ShaclFormat::Turtle),
            other => Err(ConversionError::UnsupportedResultConversionFormatToShacl {
                format: other.to_string(),
            }),
        }
    }
}

impl TryFrom<ResultConversionFormat> for ResultDCTapFormat {
    type Error = ConversionError;

    fn try_from(format: ResultConversionFormat) -> Result<Self, Self::Error> {
        match format {
            ResultConversionFormat::Default | ResultConversionFormat::Csv => Ok(ResultDCTapFormat::Csv),
            ResultConversionFormat::Internal => Ok(ResultDCTapFormat::Internal),
            ResultConversionFormat::Json => Ok(ResultDCTapFormat::Json),
            other => Err(ConversionError::UnsupportedResultConversionFormatToDCTap {
                format: other.to_string(),
            }),
        }
    }
}

impl TryFrom<ResultConversionFormat> for ShapeMapFormat {
    type Error = ConversionError;

    fn try_from(format: ResultConversionFormat) -> Result<Self, Self::Error> {
        match format {
            ResultConversionFormat::Default => Ok(ShapeMapFormat::Compact),
            ResultConversionFormat::Json => Ok(ShapeMapFormat::Json),
            other => Err(ConversionError::UnsupportedResultConversionFormatToShapeMap {
                format: other.to_string(),
            }),
        }
    }
}

impl Display for ResultConversionFormat {
    fn fmt(&self, dest: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            ResultConversionFormat::Internal => write!(dest, "internal"),
            ResultConversionFormat::Json => write!(dest, "json"),
            ResultConversionFormat::Default => write!(dest, "default"),
            ResultConversionFormat::ShExC => write!(dest, "shexc"),
            ResultConversionFormat::ShExJ => write!(dest, "shexj"),
            ResultConversionFormat::Turtle => write!(dest, "turtle"),
            ResultConversionFormat::PlantUML => write!(dest, "plantuml"),
            ResultConversionFormat::Html => write!(dest, "html"),
            ResultConversionFormat::Png => write!(dest, "png"),
            ResultConversionFormat::Svg => write!(dest, "svg"),
            ResultConversionFormat::Yaml => write!(dest, "yaml"),
            ResultConversionFormat::Csv => write!(dest, "csv"),
        }
    }
}

impl FromStr for ResultConversionFormat {
    type Err = ConversionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "default" => Ok(ResultConversionFormat::Default),
            "internal" => Ok(ResultConversionFormat::Internal),
            "json" => Ok(ResultConversionFormat::Json),
            "shexc" => Ok(ResultConversionFormat::ShExC),
            "shexj" => Ok(ResultConversionFormat::ShExJ),
            "turtle" => Ok(ResultConversionFormat::Turtle),
            "plantuml" | "uml" => Ok(ResultConversionFormat::PlantUML),
            "html" => Ok(ResultConversionFormat::Html),
            "svg" => Ok(ResultConversionFormat::Svg),
            "png" => Ok(ResultConversionFormat::Png),
            "yaml" => Ok(ResultConversionFormat::Yaml),
            "csv" => Ok(ResultConversionFormat::Csv),
            _ => Err(ConversionError::UnsupportedResultConversionFormat { format: s.to_owned() }),
        }
    }
}
