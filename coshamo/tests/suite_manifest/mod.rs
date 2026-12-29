//! Reads `tests/suite/manifest.jsonld`.

use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Document {
    #[serde(rename = "@graph")]
    graph: Vec<Manifest>,
}

#[derive(Deserialize)]
struct Manifest {
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
pub struct Entry {
    pub name: String,
    pub shex: PathBuf,
    pub coshamo: PathBuf,
    /// `None` if SHACL cannot represent the schema.
    pub shacl: Option<PathBuf>,
    /// The model of the SHACL file, if it is not the same as `coshamo`. Both have the same meaning.
    #[serde(rename = "coshamoFromShacl")]
    pub coshamo_from_shacl: Option<PathBuf>,
    /// A part of the reason why SHACL cannot represent the schema.
    pub obstacle: Option<String>,
    /// A part of the error if the SHACL file has no conversion to the model.
    // Only `conversions.rs` uses it
    #[allow(dead_code)]
    #[serde(rename = "fromShaclObstacle")]
    pub from_shacl_obstacle: Option<String>,
}

/// The tests, with their files resolved against the folder of the manifest.
pub fn read_entries() -> Vec<Entry> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/suite");
    let document: Document =
        serde_json::from_str(&read_file(&folder.join("manifest.jsonld"))).expect("manifest.jsonld should be valid");
    let mut entries: Vec<Entry> = document.graph.into_iter().flat_map(|m| m.entries).collect();
    for entry in &mut entries {
        assert!(
            entry.shacl.is_some() != entry.obstacle.is_some(),
            "{} should have shacl or obstacle",
            entry.name
        );
        let optional = [&mut entry.shacl, &mut entry.coshamo_from_shacl];
        let files = [&mut entry.shex, &mut entry.coshamo];
        for file in files.into_iter().chain(optional.into_iter().flatten()) {
            *file = folder.join(&file);
        }
    }
    entries
}

pub fn read_file(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()))
}
