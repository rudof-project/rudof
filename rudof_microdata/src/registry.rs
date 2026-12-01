use std::collections::HashMap;

use serde_json::Value;

use crate::MicrodataError;

const DEFAULT_REGISTRY: &str = include_str!("default_registry.json");

/// The vocabulary registry of the Microdata to RDF specification.
///
/// It maps a vocabulary URI prefix to per-property rules. A rule can say that a property is a
/// `subPropertyOf` or an `equivalentProperty` of other properties. The conversion then emits
/// one extra triple for each of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    vocabularies: HashMap<String, Vocabulary>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Vocabulary {
    /// Property name -> the properties that it expands to.
    expansions: HashMap<String, Vec<String>>,
}

impl Registry {
    /// A registry with no vocabularies.
    pub fn empty() -> Self {
        Registry {
            vocabularies: HashMap::new(),
        }
    }

    /// Reads a registry in the JSON format of <http://www.w3.org/ns/md>.
    pub fn from_json(json: &str) -> Result<Self, MicrodataError> {
        let value: Value = serde_json::from_str(json).map_err(|e| MicrodataError::InvalidRegistry(e.to_string()))?;
        let Value::Object(entries) = value else {
            return Err(MicrodataError::InvalidRegistry(
                "the registry must be a JSON object".to_string(),
            ));
        };
        let mut vocabularies = HashMap::new();
        for (prefix, entry) in entries {
            // Keys such as "@comment" are annotations, not vocabularies.
            if prefix.starts_with('@') {
                continue;
            }
            let mut vocabulary = Vocabulary::default();
            if let Some(Value::Object(properties)) = entry.get("properties") {
                for (name, rules) in properties {
                    let mut targets = Vec::new();
                    for key in ["subPropertyOf", "equivalentProperty"] {
                        match rules.get(key) {
                            Some(Value::String(iri)) => targets.push(iri.clone()),
                            Some(Value::Array(iris)) => {
                                targets.extend(iris.iter().filter_map(|v| v.as_str().map(str::to_string)))
                            },
                            Some(other) => {
                                return Err(MicrodataError::InvalidRegistry(format!(
                                    "{key} of {prefix}{name} must be a string or an array, found {other}"
                                )));
                            },
                            None => {},
                        }
                    }
                    vocabulary.expansions.insert(name.clone(), targets);
                }
            }
            vocabularies.insert(prefix, vocabulary);
        }
        Ok(Registry { vocabularies })
    }

    /// The longest vocabulary URI prefix of the registry that `iri` starts with.
    pub fn matching_prefix(&self, iri: &str) -> Option<&str> {
        self.vocabularies
            .keys()
            .filter(|prefix| iri.starts_with(prefix.as_str()))
            .max_by_key(|prefix| prefix.len())
            .map(String::as_str)
    }

    /// The properties that `name` expands to in the vocabulary `prefix`.
    pub fn expansions(&self, prefix: &str, name: &str) -> &[String] {
        self.vocabularies
            .get(prefix)
            .and_then(|v| v.expansions.get(name))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

impl Default for Registry {
    /// The default registry of <http://www.w3.org/ns/md>.
    fn default() -> Self {
        Registry::from_json(DEFAULT_REGISTRY).expect("the default registry is valid JSON")
    }
}
