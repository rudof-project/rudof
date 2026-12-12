use crate::errors::ShaclError;
use rudof_iri::MimeType;
use rudof_rdf::rdf_core::RDFFormat;
use shacl::types::ShaclFormat as InnerShaclFormat;
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// SHACL schema formats supported by Rudof.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum ShaclFormat {
    /// Internal format - internal representation for processing
    Internal,
    /// Turtle - compact, human-readable RDF format (default)
    #[default]
    Turtle,
    /// N-Triples - line-based RDF format with one triple per line
    NTriples,
    /// RDF/XML - XML-based RDF serialization format
    RdfXml,
    /// TriG - extends Turtle with support for named graphs
    TriG,
    /// Notation3 - superset of Turtle with additional features
    N3,
    /// N-Quads - extends N-Triples with support for named graphs
    NQuads,
    /// JSON-LD - JSON format for Linked Data
    JsonLd,
    /// JSON - alias for JSON-LD
    Json,
    /// PlantUML - text of a class diagram of the shapes (output only)
    PlantUML,
    /// SVG - image of a class diagram of the shapes (output only)
    Svg,
    /// PNG - image of a class diagram of the shapes (output only)
    Png,
    /// HTML - interactive page with a class diagram of the shapes (output only)
    Html,
}

impl ShaclFormat {
    /// The formats that draw the shapes. They can be written, but not read.
    pub fn is_visualization_format(&self) -> bool {
        matches!(
            self,
            ShaclFormat::PlantUML | ShaclFormat::Svg | ShaclFormat::Png | ShaclFormat::Html
        )
    }
}

impl From<ShaclFormat> for InnerShaclFormat {
    fn from(format: ShaclFormat) -> Self {
        match format {
            ShaclFormat::Turtle => InnerShaclFormat::Turtle,
            ShaclFormat::RdfXml => InnerShaclFormat::RdfXml,
            ShaclFormat::NTriples => InnerShaclFormat::NTriples,
            ShaclFormat::TriG => InnerShaclFormat::TriG,
            ShaclFormat::N3 => InnerShaclFormat::N3,
            ShaclFormat::NQuads => InnerShaclFormat::NQuads,
            // The visual formats are not RDF: like the internal format, they only describe the shapes.
            ShaclFormat::Internal | ShaclFormat::PlantUML | ShaclFormat::Svg | ShaclFormat::Png | ShaclFormat::Html => {
                InnerShaclFormat::Internal
            },
            ShaclFormat::JsonLd | ShaclFormat::Json => InnerShaclFormat::JsonLd,
        }
    }
}

impl From<&ShaclFormat> for InnerShaclFormat {
    fn from(format: &ShaclFormat) -> Self {
        (*format).into()
    }
}

impl TryFrom<ShaclFormat> for RDFFormat {
    type Error = ShaclError;

    fn try_from(format: ShaclFormat) -> Result<Self, Self::Error> {
        match format {
            ShaclFormat::Turtle => Ok(RDFFormat::Turtle),
            ShaclFormat::RdfXml => Ok(RDFFormat::Rdfxml),
            ShaclFormat::NTriples => Ok(RDFFormat::NTriples),
            ShaclFormat::TriG => Ok(RDFFormat::TriG),
            ShaclFormat::N3 => Ok(RDFFormat::N3),
            ShaclFormat::NQuads => Ok(RDFFormat::NQuads),
            ShaclFormat::JsonLd | ShaclFormat::Json => Ok(RDFFormat::JsonLd),
            ShaclFormat::Internal => Err(ShaclError::InternalSHACLFormatNonReadable),
            ShaclFormat::PlantUML | ShaclFormat::Svg | ShaclFormat::Png | ShaclFormat::Html => {
                Err(ShaclError::OutputOnlyShaclFormat {
                    format: format.to_string(),
                })
            },
        }
    }
}

impl Display for ShaclFormat {
    fn fmt(&self, dest: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            ShaclFormat::Internal => write!(dest, "internal"),
            ShaclFormat::Turtle => write!(dest, "turtle"),
            ShaclFormat::NTriples => write!(dest, "ntriples"),
            ShaclFormat::RdfXml => write!(dest, "rdfxml"),
            ShaclFormat::TriG => write!(dest, "trig"),
            ShaclFormat::N3 => write!(dest, "n3"),
            ShaclFormat::NQuads => write!(dest, "nquads"),
            ShaclFormat::JsonLd => write!(dest, "jsonld"),
            ShaclFormat::Json => write!(dest, "json"),
            ShaclFormat::PlantUML => write!(dest, "plantuml"),
            ShaclFormat::Svg => write!(dest, "svg"),
            ShaclFormat::Png => write!(dest, "png"),
            ShaclFormat::Html => write!(dest, "html"),
        }
    }
}

impl FromStr for ShaclFormat {
    type Err = ShaclError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "internal" => Ok(ShaclFormat::Internal),
            "turtle" => Ok(ShaclFormat::Turtle),
            "ntriples" => Ok(ShaclFormat::NTriples),
            "rdfxml" => Ok(ShaclFormat::RdfXml),
            "trig" => Ok(ShaclFormat::TriG),
            "n3" => Ok(ShaclFormat::N3),
            "nquads" => Ok(ShaclFormat::NQuads),
            "jsonld" => Ok(ShaclFormat::JsonLd),
            "json" => Ok(ShaclFormat::Json),
            "plantuml" => Ok(ShaclFormat::PlantUML),
            "svg" => Ok(ShaclFormat::Svg),
            "png" => Ok(ShaclFormat::Png),
            "html" => Ok(ShaclFormat::Html),
            other => Err(ShaclError::UnsupportedShaclSchemaFormat {
                format: other.to_owned(),
            }),
        }
    }
}

impl MimeType for ShaclFormat {
    fn mime_type(&self) -> &'static str {
        match self {
            ShaclFormat::NTriples => "application/n-triples",
            ShaclFormat::RdfXml => "application/rdf+xml",
            ShaclFormat::TriG => "application/trig",
            ShaclFormat::N3 => "text/n3",
            ShaclFormat::NQuads => "application/n-quads",
            ShaclFormat::Turtle | ShaclFormat::Internal => "text/turtle",
            ShaclFormat::JsonLd | ShaclFormat::Json => "application/ld+json",
            ShaclFormat::PlantUML => "text/plain",
            ShaclFormat::Svg => "image/svg+xml",
            ShaclFormat::Png => "image/png",
            ShaclFormat::Html => "text/html",
        }
    }
}
