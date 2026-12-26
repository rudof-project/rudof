use crate::model::{is_timestamp, quote};
use crate::{Model, RdfConfigError};
use std::collections::HashSet;
use std::fmt::Display;
use std::io::Write;
use std::path::Path;
use std::{fs, io::Read};
use tracing::info;
use yaml_rust2::parser::{Event, EventReceiver, Parser};
use yaml_rust2::scanner::TScalarStyle;
use yaml_rust2::{Yaml, YamlLoader};

/// An rdf-config document: the YAML of `model.yaml`, and the prefixes of `prefix.yaml`.
#[derive(Clone, Debug)]
pub struct RdfConfigModel {
    yaml: Yaml,
    prefixes: Vec<(String, String)>,
    /// The YAML does not keep the quotes, and only these strings need them.
    quoted_dates: HashSet<String>,
}

impl RdfConfigModel {
    pub fn new(yaml: Yaml) -> Self {
        RdfConfigModel {
            yaml,
            prefixes: Vec::new(),
            quoted_dates: HashSet::new(),
        }
    }

    pub fn from_model(model: &Model, prefixes: Vec<(String, String)>) -> Result<Self, RdfConfigError> {
        let config = Self::from_reader(model.to_string().as_bytes(), "model".to_owned())?;
        Ok(RdfConfigModel { prefixes, ..config })
    }

    /// The structure of the document.
    pub fn model(&self) -> Result<Model, RdfConfigError> {
        let mut model = Model::from_yaml(&self.yaml)?;
        model.quote_dates(&self.quoted_dates);
        Ok(model)
    }

    /// The prefixes and their IRIs. They are empty if the document has only the model.
    pub fn prefixes(&self) -> &[(String, String)] {
        &self.prefixes
    }

    /// Replaces the prefixes with the content of a `prefix.yaml` file.
    pub fn with_prefixes(mut self, prefix_yaml: &str) -> Result<Self, RdfConfigError> {
        self.prefixes = match YamlLoader::load_from_str(prefix_yaml) {
            Ok(documents) => documents.first().map_or_else(|| Ok(Vec::new()), read_prefixes)?,
            Err(error) => read_repeated_prefixes(prefix_yaml).ok_or_else(|| RdfConfigError::InvalidPrefixes {
                error: error.to_string(),
            })?,
        };
        Ok(self)
    }

    /// The content of a `prefix.yaml` file.
    pub fn prefix_yaml(&self) -> String {
        let lines = self.prefixes.iter();
        lines
            .map(|(prefix, iri)| format!("{}: <{iri}>\n", quote(prefix)))
            .collect()
    }

    /// The model, and the prefixes in a second YAML document. [`Self::from_reader`] reads both, and
    /// the tools of rdf-config read only the model.
    pub fn to_documents(&self) -> Result<String, RdfConfigError> {
        let model = self.model()?.to_string();
        Ok(if self.prefixes.is_empty() {
            model
        } else {
            format!("{model}---\n{}", self.prefix_yaml())
        })
    }

    pub fn serialize<W: Write>(
        &self,
        rdf_config_format: &RdfConfigFormat,
        writer: &mut W,
    ) -> Result<(), RdfConfigError> {
        match rdf_config_format {
            RdfConfigFormat::Yaml => {
                let fmt_writer = &mut IoWriterAsFmtWriter(writer);
                let mut emitter = yaml_rust2::YamlEmitter::new(fmt_writer);
                emitter
                    .dump(&self.yaml)
                    .map_err(|e| RdfConfigError::WritingRdfConfig { error: e.to_string() })?;
            },
            RdfConfigFormat::Internal => {
                write!(writer, "{self}").map_err(|e| RdfConfigError::WritingRdfConfig { error: e.to_string() })?;
            },
        }
        Ok(())
    }

    pub fn from_reader<R: Read>(reader: R, source_name: String) -> Result<RdfConfigModel, RdfConfigError> {
        let mut reader = std::io::BufReader::new(reader);
        let mut buf = String::new();
        reader
            .read_to_string(&mut buf)
            .map_err(|_| RdfConfigError::ErrorReadingFile {
                source_name: source_name.clone(),
            })?;
        let yamls = YamlLoader::load_from_str(buf.as_str()).map_err(|e| RdfConfigError::ErrorParsingYaml {
            error: e.to_string(),
            source_name: source_name.clone(),
        })?;
        let mut documents = yamls.into_iter();
        let yaml = documents
            .next()
            .ok_or(RdfConfigError::ErrorParsingYamlEmpty { source_name })?;
        let mut config = RdfConfigModel::new(yaml);
        // The loader already found the errors
        _ = Parser::new_from_str(&buf).load(&mut QuotedDates(&mut config.quoted_dates), true);
        match documents.next() {
            Some(prefixes @ Yaml::Hash(_)) => config.prefixes = read_prefixes(&prefixes)?,
            Some(_) => info!("Multiple config documents found, using the first one"),
            None => {},
        }
        Ok(config)
    }

    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<RdfConfigModel, RdfConfigError> {
        Self::from_reader(
            fs::File::open(&path).map_err(|_| RdfConfigError::ErrorReadingFile {
                source_name: path.as_ref().display().to_string(),
            })?,
            path.as_ref().display().to_string(),
        )
    }

    pub fn yaml(&self) -> &Yaml {
        &self.yaml
    }
}

struct QuotedDates<'a>(&'a mut HashSet<String>);

impl EventReceiver for QuotedDates<'_> {
    fn on_event(&mut self, event: Event) {
        if let Event::Scalar(text, style, ..) = event
            && style != TScalarStyle::Plain
            && is_timestamp(&text)
        {
            self.0.insert(text);
        }
    }
}

/// Reads the lines one by one, because YAML does not accept repeated keys. The last one wins, as in
/// the tools of rdf-config.
fn read_repeated_prefixes(source: &str) -> Option<Vec<(String, String)>> {
    let mut prefixes: Vec<(String, String)> = Vec::new();
    for line in source.lines() {
        let Some(line) = YamlLoader::load_from_str(line).ok()?.into_iter().next() else {
            continue;
        };
        for (prefix, iri) in read_prefixes(&line).ok()? {
            match prefixes.iter_mut().find(|(p, _)| *p == prefix) {
                Some(previous) => previous.1 = iri,
                None => prefixes.push((prefix, iri)),
            }
        }
    }
    Some(prefixes)
}

fn read_prefixes(yaml: &Yaml) -> Result<Vec<(String, String)>, RdfConfigError> {
    let error = |error: String| RdfConfigError::InvalidPrefixes { error };
    let Yaml::Hash(entries) = yaml else {
        return Err(error("expected prefixes with their IRIs".to_owned()));
    };
    let mut prefixes = Vec::new();
    for (prefix, iri) in entries {
        let (Yaml::String(prefix), Yaml::String(iri)) = (prefix, iri) else {
            return Err(error(format!(
                "expected a prefix and an IRI, found {prefix:?}: {iri:?}"
            )));
        };
        let iri = iri.trim();
        let iri = iri
            .strip_prefix('<')
            .and_then(|iri| iri.strip_suffix('>'))
            .unwrap_or(iri);
        prefixes.push((prefix.trim().to_owned(), iri.to_owned()));
    }
    Ok(prefixes)
}

/// Supported rdf-config format
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RdfConfigFormat {
    Yaml,
    Internal,
}

struct IoWriterAsFmtWriter<T: Write>(T);

impl<T: Write> std::fmt::Write for IoWriterAsFmtWriter<T> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write_all(s.as_bytes()).map_err(|_| std::fmt::Error)
    }
}

impl Display for RdfConfigModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.yaml)
    }
}
