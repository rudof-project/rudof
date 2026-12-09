use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// The kinds of RDF that rudof extracts from HTML data.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HtmlExtraction {
    /// Only the microdata of the page.
    Microdata,
    /// Only the RDFa of the page.
    Rdfa,
    /// Only the JSON-LD script elements of the page.
    JsonLd,
    /// The microdata, the RDFa and the JSON-LD of the page, merged in one graph.
    #[default]
    Any,
}

impl HtmlExtraction {
    pub fn microdata(&self) -> bool {
        matches!(self, HtmlExtraction::Microdata | HtmlExtraction::Any)
    }

    pub fn rdfa(&self) -> bool {
        matches!(self, HtmlExtraction::Rdfa | HtmlExtraction::Any)
    }

    pub fn json_ld(&self) -> bool {
        matches!(self, HtmlExtraction::JsonLd | HtmlExtraction::Any)
    }
}

impl FromStr for HtmlExtraction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "microdata" => Ok(HtmlExtraction::Microdata),
            "rdfa" => Ok(HtmlExtraction::Rdfa),
            "jsonld" => Ok(HtmlExtraction::JsonLd),
            "any" => Ok(HtmlExtraction::Any),
            other => Err(format!(
                "Unknown HTML extraction '{other}'. Use microdata, rdfa, jsonld or any"
            )),
        }
    }
}

impl Display for HtmlExtraction {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            HtmlExtraction::Microdata => "microdata",
            HtmlExtraction::Rdfa => "rdfa",
            HtmlExtraction::JsonLd => "jsonld",
            HtmlExtraction::Any => "any",
        })
    }
}
