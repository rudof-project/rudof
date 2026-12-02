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
    /// The microdata and the RDFa of the page, merged in one graph.
    #[default]
    Both,
}

impl HtmlExtraction {
    pub fn microdata(&self) -> bool {
        matches!(self, HtmlExtraction::Microdata | HtmlExtraction::Both)
    }

    pub fn rdfa(&self) -> bool {
        matches!(self, HtmlExtraction::Rdfa | HtmlExtraction::Both)
    }
}

impl FromStr for HtmlExtraction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "microdata" => Ok(HtmlExtraction::Microdata),
            "rdfa" => Ok(HtmlExtraction::Rdfa),
            "both" => Ok(HtmlExtraction::Both),
            other => Err(format!(
                "Unknown HTML extraction '{other}'. Use microdata, rdfa or both"
            )),
        }
    }
}

impl Display for HtmlExtraction {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            HtmlExtraction::Microdata => "microdata",
            HtmlExtraction::Rdfa => "rdfa",
            HtmlExtraction::Both => "both",
        })
    }
}
