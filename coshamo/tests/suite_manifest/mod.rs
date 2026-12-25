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
    pub shacl: PathBuf,
}

/// The tests, with their files resolved against the folder of the manifest.
pub fn read_entries() -> Vec<Entry> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/suite");
    let document: Document =
        serde_json::from_str(&read_file(&folder.join("manifest.jsonld"))).expect("manifest.jsonld should be valid");
    let mut entries: Vec<Entry> = document.graph.into_iter().flat_map(|m| m.entries).collect();
    for entry in &mut entries {
        for file in [&mut entry.shex, &mut entry.coshamo, &mut entry.shacl] {
            *file = folder.join(&file);
        }
    }
    entries
}

pub fn read_file(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()))
}
